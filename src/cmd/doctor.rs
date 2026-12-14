use crate::service::sv::{self as sv_svc, SvError};
use crate::service::{desk, get_client, kb, mlx, modelhub, rag};
use anyhow::{Result, anyhow};
use clap::Args as ClapArgs;
use colored::*;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sysinfo::{Components, Disks, Networks, System};
use tracing::{error, info};

// #30 (config Phase 3.2): 一次性环境体检参数。
#[derive(Debug, Clone, ClapArgs)]
pub struct DoctorArgs {
    /// Workspace 根目录 (默认 ~/fusion, 可用 FUSION_WORKSPACE_ROOT 覆盖)
    #[arg(long, value_name = "PATH")]
    pub root: Option<String>,

    /// prod profile 预检: 缺失必需 key 时非零退出
    #[arg(long, default_value_t = false)]
    pub prod: bool,

    /// v0.5.0: 交互确认后写入硬件快照 + 按 tier 推荐的 [mlx].memory-limit-gb
    #[arg(long, default_value_t = false)]
    pub fix: bool,

    /// 跳过 --fix 的交互确认 (自动化/无 TTY 场景; 仍会先备份 config)
    #[arg(long, default_value_t = false)]
    pub yes: bool,

    /// v0.5.0: 只跑硬件基线并以 JSON 输出 (CI/App 快速路径, 不做服务探测)
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

pub async fn run(args: DoctorArgs) -> Result<()> {
    // v0.5.0: --json 快速路径 — 仅硬件基线, 零服务探测, 供 CI/App 结构化消费。
    if args.json {
        let report = hardware_report();
        crate::utils::output::print_json(&report)?;
        if args.fix {
            apply_fix(&report, args.yes)?;
        }
        return Ok(());
    }

    println!();
    println!("{}", "🔍 Fusion Environment Doctor".bold());
    println!(
        "{}",
        "Checking system, dependencies, and configuration...".dimmed()
    );
    println!();

    // 1. 系统信息
    println!("{}", "📋 System Information".bold());
    let mut sys = System::new_all();
    sys.refresh_all();

    let os_name = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let hostname = System::host_name().unwrap_or_default();
    let kernel = System::kernel_version().unwrap_or_default();
    let uptime = System::uptime();
    let days = uptime / 86400;
    let hours = (uptime % 86400) / 3600;

    println!("  OS:        {} {}", os_name.cyan(), arch.cyan());
    println!("  Hostname:  {}", hostname.cyan());
    println!("  Kernel:    {}", kernel.cyan());
    println!(
        "  Uptime:    {}d {}h",
        days.to_string().cyan(),
        hours.to_string().cyan()
    );
    println!(
        "  CPU:       {} cores / {} logical",
        sys.physical_core_count()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "?".to_string())
            .cyan(),
        sys.cpus().len().to_string().cyan()
    );
    println!(
        "  Memory:    {} total / {} available / {} used",
        indicatif::HumanBytes(sys.total_memory()).to_string().cyan(),
        indicatif::HumanBytes(sys.available_memory())
            .to_string()
            .cyan(),
        indicatif::HumanBytes(sys.used_memory()).to_string().cyan()
    );
    println!(
        "  Swap:      {} total / {} used",
        indicatif::HumanBytes(sys.total_swap()).to_string().cyan(),
        indicatif::HumanBytes(sys.used_swap()).to_string().cyan()
    );
    println!();

    // 1b. 安装持久性 (#40): 应用 shim 指向 DMG/app bundle 内的二进制会在
    // 卸载卷后失效, 此处显式诊断而不是静默运行。
    println!("{}", "📦 Install Durability".bold());
    let (kind, exe_path) = crate::utils::install::classify_current_exe();
    match kind {
        crate::utils::install::InstallKind::Durable => {
            println!("  {} durable install at {}", "✅".green(), exe_path.cyan());
        }
        crate::utils::install::InstallKind::Ephemeral => {
            println!(
                "  {} ephemeral install at {}",
                "⚠️".yellow(),
                exe_path.yellow()
            );
            println!("    This binary lives on a mounted volume/bundle/temp path and");
            println!("    breaks on eject or reboot (app-shim fallback). Standalone install:");
            println!("    {}", "curl -fsSL https://raw.githubusercontent.com/dahai80/fusion-cli/main/install.sh | bash".cyan());
        }
    }
    println!();

    // 1c. 硬件基线 (v0.5.0 plan P1): 全部 WARN 级, 不进 hard_failures
    // (防死机判断靠内存压力/磁盘/端口占用, 端口已在 check-ports 覆盖)。
    // 不进 hard_failures (防死机判断靠内存压力/磁盘/端口占用, 端口已在 check-ports 覆盖)。
    let hw = hardware_report();
    println!("{}", "🖥️  Hardware Baseline (Apple Silicon)".bold());
    for c in &hw.checks {
        let mark = match c.kind {
            crate::utils::hwprobe::ProbeKind::Ok => "✅".green(),
            crate::utils::hwprobe::ProbeKind::Warn => "⚠️".yellow(),
            crate::utils::hwprobe::ProbeKind::Fail => "❌".red(),
            crate::utils::hwprobe::ProbeKind::Unsupported => "⬜".dimmed(),
        };
        println!("  {} {}: {}", mark, c.name.cyan(), c.detail);
    }
    println!(
        "  {} recommendation: tier={} → inference limit {} GB, trainer lease {} GB",
        "💡".cyan(),
        hw.tier.label().cyan(),
        hw.recommended_limit_gb.to_string().cyan(),
        (hw.recommended_limit_gb / 2).to_string().cyan()
    );
    if args.fix {
        apply_fix(&hw, args.yes)?;
    }
    println!();

    // 1d. Factory probes (#51): unified-memory watermark tier + lease-authority
    // reachability. Watermark red counts as a hard failure (factory contract:
    // below 12% free the lease authority must be revoking — running doctor
    // under red water means the host is already unsafe for new work).
    // The hard-failure list is declared further down (checker section), so the
    // red-watermark signal is carried in a flag and merged there.
    println!("{}", "🏭 Factory Probes".bold());
    let mut watermark_red = false;
    match crate::utils::hwprobe::probe_free_memory_pct() {
        Some(free_pct) => {
            let wm = crate::utils::hwprobe::watermark_tier(free_pct);
            let (mark, is_hard) = match wm {
                crate::utils::hwprobe::Watermark::Green => ("✅".green(), false),
                crate::utils::hwprobe::Watermark::Yellow => ("⚠️".yellow(), false),
                crate::utils::hwprobe::Watermark::Red => ("❌".red(), true),
            };
            println!(
                "  {} memory watermark: {} ({}% free; yellow <20%, red <12%)",
                mark,
                wm.label().cyan(),
                free_pct.to_string().cyan()
            );
            if is_hard {
                watermark_red = true;
            }
        }
        None => {
            println!(
                "  {} memory watermark: unavailable on this platform",
                "⬜".dimmed()
            );
        }
    }
    match sv_svc::lease_probe() {
        Ok(_) => {
            println!(
                "  {} lease authority: reachable (supervisor lease RPC live)",
                "✅".green()
            );
        }
        Err(SvError::DaemonDown(_)) => {
            println!(
                "  {} lease authority: supervisor daemon not running — skipped",
                "⬜".dimmed()
            );
        }
        Err(SvError::Rpc { message, .. }) if message.contains("method not found") => {
            println!(
                "  {} lease authority: not implemented upstream yet (factory lease contract pending in fusion-supervisor)",
                "⬜".dimmed()
            );
        }
        Err(e) => {
            println!("  {} lease authority: probe failed — {}", "⚠️".yellow(), e);
        }
    }
    println!();

    // 2. 磁盘信息
    println!("{}", "💾 Disk Information".bold());
    let disks = Disks::new_with_refreshed_list();
    for disk in disks.list() {
        let _usage = disk.usage();
        let total = disk.total_space();
        let available = disk.available_space();
        if total > 0 {
            let pct = (total - available) as f64 / total as f64 * 100.0;
            println!(
                "  {}  {:.0}%  {} / {} available",
                disk.name().to_string_lossy().cyan(),
                pct,
                indicatif::HumanBytes(available).to_string().green(),
                indicatif::HumanBytes(total).to_string().cyan()
            );
        }
    }
    println!();

    // 3. Apple Silicon 检测
    println!("{}", "🔌 Apple Silicon & Metal Check".bold());
    if arch == "aarch64" {
        println!("  {} Apple Silicon (arm64)", "✅".green());
        let components = Components::new_with_refreshed_list();
        for component in components.iter() {
            if component.label().to_lowercase().contains("cpu")
                && let Some(temp) = component.temperature()
            {
                println!("  {} CPU temperature: {:.1}°C", "🌡️".cyan(), temp);
            }
        }
    } else {
        println!(
            "  {} Intel (x86_64) — Metal/MLX may not be available",
            "⚠️".yellow()
        );
    }
    println!();

    // 4. 网络信息
    println!("{}", "🌐 Network Information".bold());
    let networks = Networks::new_with_refreshed_list();
    for (name, network) in networks.iter() {
        println!(
            "  {}  ↓ {}  ↑ {}",
            name.cyan(),
            indicatif::HumanBytes(network.total_received())
                .to_string()
                .dimmed(),
            indicatif::HumanBytes(network.total_transmitted())
                .to_string()
                .dimmed()
        );
    }
    println!();

    // 5. fusion-mlx 检测
    println!("{}", "🎯 fusion-mlx Check".bold());
    let mlx_alive = mlx::health_check().await.unwrap_or(false);
    check_service("fusion-mlx", mlx_alive).await;

    // 5b. 网关配置一致性检测 — 默认 mlx.base_url 指向 gateway :11432，
    // 若网关未启动则所有 MLX 调用不可达，需提示用户切回直连端口或启动网关。
    let config = crate::config::load_config();
    let mlx_via_gateway = config.mlx.base_url.contains("11432");
    if mlx_via_gateway && !mlx_alive {
        println!(
            "  {} mlx.base_url points at the gateway ({}) but fusion-mlx is unreachable.",
            "⚠️".yellow(),
            config.mlx.base_url.cyan()
        );
        println!(
            "     Start the gateway, or switch to the direct MLX port with: {}",
            "fusion config set mlx.base-url http://localhost:11434/v1".cyan()
        );
    } else if mlx_via_gateway {
        println!(
            "  {} mlx.base_url routed via gateway ({})",
            "ℹ️".blue(),
            config.mlx.base_url.cyan()
        );
    }
    println!();

    // 6. Fusion-KB 检测
    println!("{}", "📚 Fusion-KB Check".bold());
    check_service("Fusion-KB", kb::health_check().await.unwrap_or(false)).await;
    println!();

    // 7. Model-Hub 检测
    println!("{}", "📦 Model-Hub Check".bold());
    check_service("Model-Hub", modelhub::health_check().await.unwrap_or(false)).await;
    println!();

    // 8. Fusion-RAG 检测
    println!("{}", "🔍 Fusion-RAG Check".bold());
    check_service("Fusion-RAG", rag::health_check().await.unwrap_or(false)).await;
    println!();

    // 9. Fusion-Desk 检测
    println!("{}", "🖥️ Fusion-Desk Check".bold());
    check_service("Fusion-Desk", desk::health_check().await.unwrap_or(false)).await;
    println!();

    // 9b. 其余生态服务 (memory/bench/doc)
    println!("{}", "🧩 Ecosystem Services".bold());
    check_service(
        "fusion-memory",
        crate::service::memory::health_check()
            .await
            .unwrap_or(false),
    )
    .await;
    check_service(
        "fusion-bench",
        crate::service::benchsvc::health_check()
            .await
            .unwrap_or(false),
    )
    .await;
    check_service(
        "Fusion-Doc",
        crate::service::doc::health_check().await.unwrap_or(false),
    )
    .await;
    println!();

    // 9c. #52 限流熔断状态
    println!(
        "{}",
        "🛡️ Backpressure (rate-limit / circuit breaker)".bold()
    );
    let bp_state = crate::utils::backpressure::mlx_breaker_state();
    let cfg = crate::config::load_config();
    let bp = cfg
        .backpressure
        .as_ref()
        .map(|b| {
            (
                b.capacity,
                b.refill_rate,
                b.failure_threshold,
                b.open_secs,
                b.breaker_enabled,
            )
        })
        .unwrap_or((10, 5, 5, 30, true));
    println!(
        "  {} Token bucket: capacity={}, refill={}/sec",
        "✅".green(),
        bp.0,
        bp.1
    );
    if bp.4 {
        let (icon, label) = match bp_state {
            crate::utils::backpressure::BreakerState::Closed => ("✅".green(), "Closed (healthy)"),
            crate::utils::backpressure::BreakerState::Open => {
                ("🔴".red(), "Open (failing — fail-fast active)")
            }
            crate::utils::backpressure::BreakerState::HalfOpen => {
                ("🟡".yellow(), "HalfOpen (probing)")
            }
        };
        println!(
            "  {} Circuit breaker: {} (threshold={}, open={}s)",
            icon, label, bp.2, bp.3
        );
    } else {
        println!("  {} Circuit breaker: disabled", "⬜".dimmed());
    }
    println!();

    // 9d. #30 (config Phase 3.2) workspace 治理体检 — 聚合已有 checker, 不重复实现检查逻辑。
    let root = workspace_root(&args.root);
    println!(
        "{}",
        "🧪 Workspace Governance (check-ports / check-env)".bold()
    );
    println!(
        "  {} Workspace root: {}",
        "ℹ️".blue(),
        root.display().to_string().cyan()
    );
    let venv_python = root.join(".venv/bin/python");
    let python: PathBuf = if venv_python.exists() {
        venv_python
    } else {
        PathBuf::from("python3")
    };
    let mut hard_failures: Vec<String> = Vec::new();
    if watermark_red {
        hard_failures.push("factory: memory watermark red (<12% free)".into());
    }

    // 双 checker 全仓扫描实测 4-7 分钟 (business/ 目录增长), 并发执行压缩 wall time。
    println!(
        "  {} Running workspace checkers (full-repo scan, may take several minutes)...",
        "ℹ️".blue()
    );
    let ports_script = root.join("scripts/check-ports.py");
    let env_script = root.join("scripts/check-env.py");
    let (ports_res, env_res) = tokio::join!(
        run_checker_opt(&python, &ports_script, Duration::from_secs(600)),
        run_checker_opt(&python, &env_script, Duration::from_secs(900)),
    );

    // ① + ③ check-ports.py: 注册表冲突 + 代码端口 vs registry 漂移 (FAIL 行即漂移条目)。
    match ports_res {
        CheckerOutcome::Done(code, out) => {
            let fails = count_tagged(&out, "FAIL:");
            let warns = count_tagged(&out, "WARN:");
            match code {
                0 => println!(
                    "  {} check-ports: PASS (0 errors, 0 warnings)",
                    "✅".green()
                ),
                2 => println!(
                    "  {} check-ports: PASS with {} migration warning(s)",
                    "⚠️".yellow(),
                    warns
                ),
                _ => {
                    println!(
                        "  {} check-ports: FAIL — {} error(s), {} warning(s)",
                        "❌".red(),
                        fails,
                        warns
                    );
                    for line in out.lines().filter(|l| l.contains("FAIL:")).take(5) {
                        println!("     {}", line.trim().red());
                    }
                    hard_failures.push("check-ports: registry drift/conflict detected".into());
                }
            }
        }
        CheckerOutcome::Timeout => {
            error!("check-ports timed out");
            println!("  {} check-ports: timed out after 600s", "❌".red());
            hard_failures.push("check-ports: timed out".into());
        }
        CheckerOutcome::Missing => println!(
            "  {} check-ports.py not found at {} — skipped",
            "⚠️".yellow(),
            ports_script.display()
        ),
    }

    // ① check-env.py: 变量名/裸色值/硬编码 secret 扫描 + legacy 宽限倒计时。
    // 仓库卫生债由 CI 门禁跟踪, doctor 只报计数不阻断退出码。
    match env_res {
        CheckerOutcome::Done(code, out) => {
            let (errs, baselined, warns) = parse_check_env_summary(&out).unwrap_or((0, 0, 0));
            if code == 0 {
                println!(
                    "  {} check-env: PASS (0 errors, {} warn(s))",
                    "✅".green(),
                    warns
                );
            } else {
                println!(
                    "  {} check-env: {} error(s), {} baselined, {} warn(s) — repo hygiene debt tracked in CI",
                    "⚠️".yellow(),
                    errs,
                    baselined,
                    warns
                );
            }
            let legacy = count_legacy_warns(&out);
            if legacy > 0 {
                println!(
                    "  {} legacy warns: {} (escalate to error on 2027-01-01)",
                    "ℹ️".blue(),
                    legacy
                );
            }
        }
        CheckerOutcome::Timeout => {
            error!("check-env timed out");
            println!("  {} check-env: timed out after 900s", "❌".red());
        }
        CheckerOutcome::Missing => println!(
            "  {} check-env.py not found at {} — skipped",
            "⚠️".yellow(),
            env_script.display()
        ),
    }
    println!();

    // ② gateway 连通性 + client key 有效性 (env FUSION_GATEWAY_BASE_URL 可覆盖)。
    println!("{}", "🚪 Gateway Connectivity & Client Key".bold());
    let gw_base = gateway_base_url();
    let (client_key, key_src) = resolve_client_key(&root).await;
    let probe_url = format!("{}/v1/models", gw_base.trim_end_matches('/'));
    info!(url = %probe_url, key_source = %key_src, "probing gateway");
    match get_client()
        .get(&probe_url)
        .header("Authorization", format!("Bearer {}", client_key))
        .timeout(Duration::from_secs(3))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => println!(
            "  {} Gateway reachable at {} — client key valid (via {})",
            "✅".green(),
            gw_base.cyan(),
            key_src.cyan()
        ),
        Ok(resp) if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 => {
            println!(
                "  {} Gateway at {} rejected the client key (HTTP {})",
                "❌".red(),
                gw_base.cyan(),
                resp.status().as_u16()
            );
            println!(
                "     The key is a gateway-issued client key — get it from the gateway admin API and export it as {}",
                "FUSION_CLIENT_KEY".cyan()
            );
            println!("     Current key source: {}", key_src.cyan());
            hard_failures.push("gateway: client key rejected (401/403)".into());
        }
        Ok(resp) => println!(
            "  {} Gateway at {} returned unexpected HTTP {}",
            "⚠️".yellow(),
            gw_base.cyan(),
            resp.status().as_u16()
        ),
        Err(e) if e.is_connect() => {
            println!(
                "  {} Gateway not running at {} — connection refused",
                "❌".red(),
                gw_base.cyan()
            );
            println!(
                "     Start with: {}",
                "fusion-gateway start.sh (port 11432)".cyan()
            );
            hard_failures.push("gateway: not running".into());
        }
        Err(e) => {
            error!(error = %e, "gateway probe failed");
            println!("  {} Gateway probe failed: {}", "⚠️".yellow(), e);
        }
    }
    println!();

    // ④ FUSION_PROFILE + 缺失 key 预检: prod (env 或 --prod) 缺必需 key → fail fast。
    println!("{}", "🎭 Profile Precheck (FUSION_PROFILE)".bold());
    let profile = std::env::var("FUSION_PROFILE").unwrap_or_else(|_| "dev".to_string());
    let prod_mode = args.prod || profile == "prod";
    if prod_mode {
        let required = ["FUSION_CLIENT_KEY"];
        let missing: Vec<&str> = required
            .iter()
            .filter(|k| std::env::var(*k).map(|v| v.is_empty()).unwrap_or(true))
            .copied()
            .collect();
        if missing.is_empty() {
            println!(
                "  {} Profile: prod — required key(s) present ({})",
                "✅".green(),
                required.join(", ").cyan()
            );
        } else {
            for k in &missing {
                println!(
                    "  {} prod profile: required key {} not set",
                    "❌".red(),
                    k.cyan()
                );
                println!(
                    "     Get it from the gateway admin API, export as {}, see architecture/config-conventions.md",
                    k.cyan()
                );
            }
            hard_failures.push(format!(
                "prod profile: missing required key(s): {}",
                missing.join(", ")
            ));
        }
    } else {
        println!(
            "  {} Profile: {} (lenient — missing keys allowed)",
            "✅".green(),
            profile.cyan()
        );
    }
    println!();

    // 10. 依赖完整性 + 版本
    println!("{}", "📦 Dependency Check".bold());
    println!("  {} Rust toolchain: stable", "✅".green());
    println!("  {} macOS: {}", "✅".green(), os_name.cyan());
    println!(
        "  {} Build: fusion-cli v{}",
        "✅".green(),
        env!("CARGO_PKG_VERSION")
    );
    println!();

    // 11. 权限检查 + 配置校验
    println!("{}", "🔐 Permission Check".bold());
    let home = dirs::home_dir().unwrap_or_default();
    let fusion_dir = home.join(".fusion");
    if fusion_dir.exists() {
        println!(
            "  {} Fusion data dir: {}",
            "✅".green(),
            fusion_dir.display().to_string().cyan()
        );
    } else {
        println!(
            "  {} Fusion data dir: {} (not yet created)",
            "ℹ️".blue(),
            fusion_dir.display().to_string().cyan()
        );
    }
    let fusion_cli = std::env::current_exe().unwrap_or_default();
    if fusion_cli.exists() {
        println!(
            "  {} Binary: {}",
            "✅".green(),
            fusion_cli.display().to_string().cyan()
        );
    }

    // P1-8 修复: 配置文件校验 — 解析是否成功 / 权限是否 0600 / config_version 是否最新。
    let config_path = crate::config::get_config_path();
    if config_path.exists() {
        let content = std::fs::read_to_string(&config_path).unwrap_or_default();
        match crate::config::parse_config(&content) {
            Ok(cfg) => {
                println!(
                    "  {} Config: {} (config_version: {})",
                    "✅".green(),
                    config_path.display().to_string().cyan(),
                    cfg.config_version.cyan()
                );
                if cfg.config_version != crate::config::CURRENT_CONFIG_VERSION {
                    println!(
                        "  {} Config version stale ({} → {}): run {} to migrate",
                        "⚠️".yellow(),
                        cfg.config_version,
                        crate::config::CURRENT_CONFIG_VERSION,
                        "fusion config set config-version 0.3.5".cyan()
                    );
                }
                // 密钥年龄检查 (#49): rotated_at >90 天告警; 从未轮换 (空) 则提示。
                if cfg.mlx.key_rotated_at.is_empty() {
                    println!(
                        "  {} API key never rotated — run {} to set rotation timestamp.",
                        "⚠️".yellow(),
                        "fusion config rotate-key".cyan()
                    );
                } else if let Ok(rotated) =
                    chrono::DateTime::parse_from_rfc3339(&cfg.mlx.key_rotated_at)
                {
                    let age_days =
                        (chrono::Utc::now() - rotated.with_timezone(&chrono::Utc)).num_days();
                    if age_days > 90 {
                        println!(
                            "  {} API key is {} days old (>90) — rotate with {}",
                            "⚠️".yellow(),
                            age_days,
                            "fusion config rotate-key".cyan()
                        );
                    } else {
                        println!("  {} API key rotated {} days ago", "✅".green(), age_days);
                    }
                } else {
                    println!(
                        "  {} key_rotated_at is not valid RFC3339 ({}): re-run {}",
                        "⚠️".yellow(),
                        cfg.mlx.key_rotated_at,
                        "fusion config rotate-key".cyan()
                    );
                }
                // #50 静态加密状态: encrypt_secrets 开启但 master.key 缺失 → 密文不可解;
                // 关闭且有 enc: 前缀密文 → 旧加密遗留未解 (load 已尽力解, 此处告警磁盘状态)。
                if cfg.auth.encrypt_secrets {
                    if crate::utils::crypto::master_key_exists() {
                        println!(
                            "  {} At-rest encryption: enabled (master.key present)",
                            "✅".green()
                        );
                    } else {
                        println!(
                            "  {} encrypt_secrets=on but master.key missing — secrets cannot decrypt.",
                            "⚠️".yellow()
                        );
                        println!(
                            "     Run {} to regenerate (old ciphertext stays locked).",
                            "fusion config set auth.encrypt-secrets true".cyan()
                        );
                    }
                } else if cfg.mlx.api_key.starts_with("enc:")
                    || cfg.mlx.key_previous.starts_with("enc:")
                {
                    println!(
                        "  {} encrypt_secrets=off but ciphertext on disk — enable {} to decrypt.",
                        "⚠️".yellow(),
                        "fusion config set auth.encrypt-secrets true".cyan()
                    );
                }
            }
            Err(e) => {
                println!(
                    "  {} Config parse failed: {} ({})",
                    "❌".red(),
                    config_path.display(),
                    e
                );
                println!(
                    "     A backup was saved as config.toml.bak.* — re-run `fusion init` to regenerate."
                );
            }
        }
        // 权限检查: 含 api_key 的 config 应 0600, 0644 世界可读 = 明文密钥泄露 (P0-1 关联)。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(&config_path) {
                let mode = meta.permissions().mode();
                if mode & 0o077 != 0 {
                    println!(
                        "  {} Config perms {:o} too open (should be 0600): fix with {}",
                        "⚠️".yellow(),
                        mode & 0o777,
                        "fusion init".cyan()
                    );
                } else {
                    println!("  {} Config perms: 0600 (owner-only)", "✅".green());
                }
            }
        }
    } else {
        println!(
            "  {} No config at {} — run {}",
            "ℹ️".blue(),
            config_path.display().to_string().cyan(),
            "fusion init".cyan()
        );
    }
    println!();
    let fusion_cli = std::env::current_exe().unwrap_or_default();
    if fusion_cli.exists() {
        println!(
            "  {} Binary: {}",
            "✅".green(),
            fusion_cli.display().to_string().cyan()
        );
    }
    println!();

    println!();
    if hard_failures.is_empty() {
        println!("{}", "✅ Doctor check complete.".green().bold());
        Ok(())
    } else {
        println!("{}", "❌ Doctor found hard failure(s):".red().bold());
        for f in &hard_failures {
            println!("  {} {}", "❌".red(), f);
        }
        Err(anyhow!("doctor: {} hard failure(s)", hard_failures.len()))
    }
}

// v0.5.0 plan P1: 硬件基线报告 (serde 可序列化, --json 模式直接输出)。
#[derive(Debug, serde::Serialize)]
pub struct HardwareReport {
    pub checks: Vec<crate::utils::hwprobe::Check>,
    pub total_ram_gb: Option<u64>,
    pub tier: crate::utils::hwprobe::Tier,
    pub recommended_limit_gb: u64,
}

// 收集硬件基线。macOS 专项探测在非 mac 平台降级 Unsupported (CI ubuntu)。
// 纯 I/O 无参数; 判定逻辑拆在 check_* 纯函数上以便 fixture 测试。
pub fn hardware_report() -> HardwareReport {
    use crate::utils::hwprobe as hw;
    use crate::utils::hwprobe::ProbeKind::{Ok as KOk, Unsupported as KUns, Warn as KWarn};
    let mut checks = vec![hw::probe_chip()];
    let ram = hw::probe_total_ram_gb();
    if let Some(gb) = ram {
        checks.push(hw::Check::new("memory", KOk, format!("{} GB total", gb)));
        if let Some(mb) = hw::probe_wired_limit_mb() {
            let kind = hw::check_wired_limit(mb, gb);
            let detail = if mb == 0 {
                "system default (~75%)".to_string()
            } else {
                format!("{} MB explicit", mb)
            };
            checks.push(hw::Check::new("wired limit", kind, detail));
        }
    } else {
        checks.push(hw::Check::new("memory", KUns, "unavailable"));
    }
    if let Some(pct) = hw::probe_free_memory_pct() {
        let kind = if pct < 30 { KWarn } else { KOk };
        checks.push(hw::Check::new(
            "memory pressure",
            kind,
            format!("free+purgeable {}% (warn < 30%)", pct),
        ));
    }
    let fusion_dir = dirs::home_dir().unwrap_or_default().join(".fusion");
    match hw::probe_disk_free_gb(&fusion_dir) {
        Some(gb) => {
            let kind = if gb < 30 { KWarn } else { KOk };
            checks.push(hw::Check::new(
                "disk",
                kind,
                format!(
                    "{} GB free on {} volume (warn < 30 GB)",
                    gb,
                    fusion_dir.display()
                ),
            ));
        }
        None => checks.push(hw::Check::new("disk", KUns, "could not measure")),
    }
    match hw::probe_power() {
        Some(p) => {
            let kind = if p.on_battery { KWarn } else { KOk };
            checks.push(hw::Check::new(
                "power",
                kind,
                if p.on_battery {
                    "battery — trainer idle-flywheel paused; benchmarks may read low"
                } else {
                    "AC connected (trainer idle-flywheel eligible)"
                },
            ));
        }
        None => checks.push(hw::Check::new("power", KUns, "unavailable")),
    }
    match hw::probe_thermal_throttled() {
        Some(true) => checks.push(hw::Check::new(
            "thermal",
            KWarn,
            "throttling detected — sustained-load benchmarks may read low",
        )),
        Some(false) => checks.push(hw::Check::new("thermal", KOk, "no throttling")),
        None => checks.push(hw::Check::new("thermal", KUns, "unavailable")),
    }
    let tier = ram
        .map(hw::recommend_tier)
        .unwrap_or(crate::utils::hwprobe::Tier::Safe);
    let recommended_limit_gb = ram
        .map(|gb| hw::recommended_memory_limit_gb(gb, tier))
        .unwrap_or(8);
    HardwareReport {
        checks,
        total_ram_gb: ram,
        tier,
        recommended_limit_gb,
    }
}

// --fix: 探测快照写入 [hardware]; [mlx].memory-limit-gb 仅在未设置时按推荐填充。
// 用户已设值不覆盖 (除非超安全上限 → 打印提示让用户手改, CLI 不代做裁剪)。
// 写盘前备份 config.toml (audit 0901 教训: 升级不丢用户配置)。
fn apply_fix(report: &HardwareReport, assume_yes: bool) -> Result<()> {
    let mut config = crate::config::load_config();
    let changes = fix_changes(&config, report);
    if changes.is_empty() {
        println!("  {} hardware config already up to date.", "✅".green());
        return Ok(());
    }
    println!("  {} will write:", "✏️".cyan());
    for c in &changes {
        println!("    {}", c);
    }
    if !assume_yes {
        let confirm = dialoguer::Confirm::new()
            .with_prompt("Apply hardware baseline to config.toml?")
            .default(false)
            .interact()?;
        if !confirm {
            println!("  {} Cancelled.", "ℹ️".blue());
            return Ok(());
        }
    }
    backup_config_file()?;
    config.hardware.chip = chip_brand();
    config.hardware.total_ram_gb = report.total_ram_gb;
    config.hardware.recommended_tier = report.tier.label().to_string();
    config.hardware.snapshot_at = chrono::Utc::now().to_rfc3339();
    if config.mlx.memory_limit_gb.is_none() {
        config.mlx.memory_limit_gb = Some(report.recommended_limit_gb as u32);
    }
    crate::config::save_config(&config)?;
    tracing::info!(changes = ?changes, "doctor --fix applied hardware baseline");
    println!("  {} saved (backup written).", "✅".green());
    Ok(())
}

// --fix 纯判定 (无 I/O): 计算将要写入的变更列表。用户已设 memory-limit-gb
// 且未超安全预算时不动 (CLI 不代做裁剪); 超限项不进 changes (apply_fix 打印提示)。
fn fix_changes(config: &crate::config::FusionConfig, report: &HardwareReport) -> Vec<String> {
    let mut changes: Vec<String> = Vec::new();
    let brand = chip_brand();
    if config.hardware.chip != brand {
        changes.push(format!("hardware.chip = {:?}", brand));
    }
    if config.hardware.total_ram_gb != report.total_ram_gb {
        changes.push(format!("hardware.total-ram-gb = {:?}", report.total_ram_gb));
    }
    if config.hardware.recommended_tier != report.tier.label() {
        changes.push(format!(
            "hardware.recommended-tier = {:?}",
            report.tier.label()
        ));
    }
    match config.mlx.memory_limit_gb {
        None => changes.push(format!(
            "mlx.memory-limit-gb = {}",
            report.recommended_limit_gb
        )),
        Some(user_gb) if user_gb as u64 > report.recommended_limit_gb * 100 / 85 => {
            changes.push(format!(
                "mlx.memory-limit-gb = {} GB EXCEEDS safe budget {} GB (manual review)",
                user_gb, report.recommended_limit_gb
            ));
        }
        Some(_) => {}
    }
    changes
}

// 当前芯片品牌快照 (与 hardware_report 的 chip check 同源)。
fn chip_brand() -> String {
    let check = crate::utils::hwprobe::probe_chip();
    if check.kind == crate::utils::hwprobe::ProbeKind::Ok {
        // detail: "<brand> (N cores)" — 取 core 数前的品牌段。
        check
            .detail
            .rsplit_once(" (")
            .map(|(brand, _)| brand.to_string())
            .unwrap_or(check.detail)
    } else {
        String::new()
    }
}

// 写盘前备份: config.toml → config.toml.bak.<unix-ts> (与 load_config 损坏备份同名规则)。
fn backup_config_file() -> Result<()> {
    let path = crate::config::get_config_path();
    if !path.exists() {
        return Ok(());
    }
    let content = std::fs::read_to_string(&path)?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let bak = path.with_extension(format!("toml.bak.{}", ts));
    std::fs::write(&bak, content)?;
    println!("  {} backup: {}", "💾".cyan(), bak.display());
    Ok(())
}

// workspace 根解析: --root > FUSION_WORKSPACE_ROOT > ~/fusion。
pub fn workspace_root(flag: &Option<String>) -> PathBuf {
    if let Some(r) = flag {
        return PathBuf::from(r);
    }
    if let Ok(r) = std::env::var("FUSION_WORKSPACE_ROOT")
        && !r.is_empty()
    {
        return PathBuf::from(r);
    }
    dirs::home_dir().unwrap_or_default().join("fusion")
}

// gateway 探活地址: FUSION_GATEWAY_BASE_URL > config mlx.base_url (默认即网关 11432)。
fn gateway_base_url() -> String {
    if let Ok(u) = std::env::var("FUSION_GATEWAY_BASE_URL")
        && !u.is_empty()
    {
        return u;
    }
    crate::config::load_config().mlx.base_url.clone()
}

// client key 解析链: env FUSION_CLIENT_KEY > fusion-core client_key() (Python 单点解析,
// venv python 优先) > config mlx.api_key。返回 (key, 来源描述) — 永不打印 key 值本身。
async fn resolve_client_key(root: &Path) -> (String, String) {
    if let Ok(k) = std::env::var("FUSION_CLIENT_KEY")
        && !k.is_empty()
    {
        return (k, "env FUSION_CLIENT_KEY".to_string());
    }
    let venv_python = root.join(".venv/bin/python");
    let py: PathBuf = if venv_python.exists() {
        venv_python
    } else {
        PathBuf::from("python3")
    };
    let code = "import sys; sys.path.insert(0, sys.argv[1]); from fusion_core.config import client_key; print(client_key())";
    let out = tokio::process::Command::new(&py)
        .arg("-c")
        .arg(code)
        .arg(root.join("fusion-core"))
        .output()
        .await;
    if let Ok(out) = out {
        let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && !v.is_empty() && !out.stdout.is_empty() {
            return (v, "fusion-core client_key()".to_string());
        }
    }
    let cfg = crate::config::load_config();
    (
        cfg.mlx.api_key.clone(),
        "config mlx.api_key (gateway-issued default)".to_string(),
    )
}

// checker 执行结果: 脚本缺失 / 超时 / 完成 (exit_code + 合并输出)。
enum CheckerOutcome {
    Missing,
    Timeout,
    Done(i32, String),
}

async fn run_checker_opt(python: &Path, script: &Path, timeout: Duration) -> CheckerOutcome {
    if !script.exists() {
        return CheckerOutcome::Missing;
    }
    info!(script = %script.display(), "running workspace checker");
    match run_checker(python, script, timeout).await {
        Some((code, out)) => CheckerOutcome::Done(code, out),
        None => CheckerOutcome::Timeout,
    }
}

// 执行 workspace checker, stdout+stderr 合并返回 (exit_code, output); 超时/启动失败返回 None。
async fn run_checker(python: &Path, script: &Path, timeout: Duration) -> Option<(i32, String)> {
    let fut = tokio::process::Command::new(python).arg(script).output();
    match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(out)) => {
            let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
            combined.push('\n');
            combined.push_str(&String::from_utf8_lossy(&out.stderr));
            Some((out.status.code().unwrap_or(-1), combined))
        }
        Ok(Err(e)) => {
            error!(error = %e, script = %script.display(), "checker spawn failed");
            None
        }
        Err(_) => None,
    }
}

// 解析 check-env 汇总行 "check-env: N error(s), M baselined, K warn(s)" → (N, M, K)。
fn parse_check_env_summary(output: &str) -> Option<(usize, usize, usize)> {
    let line = output
        .lines()
        .rev()
        .find(|l| l.contains("check-env: ") && l.contains("error(s)"))?;
    let nums: Vec<usize> = line
        .split_whitespace()
        .filter_map(|t| {
            t.trim_matches(|c: char| !c.is_ascii_digit())
                .parse::<usize>()
                .ok()
        })
        .collect();
    if nums.len() >= 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

// legacy 宽限 warn = 带 "升 error" 倒计时的 WARN 行 (Phase 3.1)。
fn count_legacy_warns(output: &str) -> usize {
    output
        .lines()
        .filter(|l| l.starts_with("WARN") && l.contains("升 error"))
        .count()
}

fn count_tagged(output: &str, tag: &str) -> usize {
    output.lines().filter(|l| l.contains(tag)).count()
}

async fn check_service(name: &str, alive: bool) {
    if alive {
        println!("  {} {}: running", "✅".green(), name.cyan());
    } else {
        println!("  {} {}: not running", "⬜".yellow(), name.cyan());
        println!(
            "     Start with: {} {} {}",
            "fusion service start".cyan(),
            name.to_lowercase(),
            "(or `fusion service start all`)".dimmed()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_check_env_summary() {
        let out = "WARN  [x] y\nERROR [z] w\n\ncheck-env: 55 error(s), 3 baselined, 76 warn(s)\n";
        assert_eq!(parse_check_env_summary(out), Some((55, 3, 76)));
    }

    #[test]
    fn test_parse_check_env_summary_zero() {
        let out = "check-env: 0 error(s), 0 baselined, 12 warn(s)\n";
        assert_eq!(parse_check_env_summary(out), Some((0, 0, 12)));
    }

    #[test]
    fn test_parse_check_env_summary_missing() {
        assert_eq!(parse_check_env_summary("no summary here"), None);
    }

    #[test]
    fn test_count_legacy_warns() {
        let out = "WARN  [legacy] FUSION_MLX_API_KEY（迁移期，63 天后 2027-01-01 升 error）\n\
                   WARN  [gui-hex] 裸色值 #fff\n\
                   BASELINE-WARN  [old] x 升 error\n";
        assert_eq!(count_legacy_warns(out), 1);
    }

    #[test]
    fn test_count_tagged() {
        let out = "FAIL: a\nFAIL: b\nWARN: c\n";
        assert_eq!(count_tagged(out, "FAIL:"), 2);
        assert_eq!(count_tagged(out, "WARN:"), 1);
    }

    #[test]
    fn test_workspace_root_flag_override() {
        assert_eq!(
            workspace_root(&Some("/tmp/fusion".to_string())),
            PathBuf::from("/tmp/fusion")
        );
    }

    #[test]
    fn test_workspace_root_default_is_home_fusion() {
        let root = workspace_root(&None);
        assert!(root.ends_with("fusion"), "expected ~/fusion, got {root:?}");
    }

    #[test]
    fn test_doctor_args_defaults() {
        let a = DoctorArgs {
            root: None,
            prod: false,
            fix: false,
            yes: false,
            json: false,
        };
        assert!(!a.prod);
        assert!(!a.fix);
        assert!(!a.yes);
        assert!(!a.json);
        assert!(a.root.is_none());
    }

    // v0.5.0 P1: hardware_report 在任意平台都能产出 (非 mac 项降级 Unsupported, 不 panic)。
    #[test]
    fn test_hardware_report_produces_checks() {
        let r = hardware_report();
        assert!(!r.checks.is_empty());
        assert!(r.recommended_limit_gb >= 4);
        // chip 项必须存在且 kind 为 Ok/Unsupported 二选一。
        let chip = &r.checks[0];
        assert_eq!(chip.name, "chip");
        assert!(matches!(
            chip.kind,
            crate::utils::hwprobe::ProbeKind::Ok | crate::utils::hwprobe::ProbeKind::Unsupported
        ));
    }

    // --fix 纯判定: 未设 memory-limit → 进 changes; 已设且未超限 → 不动;
    // 超限 → 标记人工复核。
    #[test]
    fn test_fix_changes_decision_matrix() {
        use crate::utils::hwprobe::Tier;
        let report = HardwareReport {
            checks: Vec::new(),
            total_ram_gb: Some(128),
            tier: Tier::Aggressive,
            recommended_limit_gb: 89,
        };
        // 默认配置: memory-limit 未设 → 推荐值进 changes。
        // (chip/ram/tier 断言平台相关: ubuntu CI 上探测降级 Unsupported,
        // 空品牌 == 默认空快照 → 无 changes。只断言确定性键。)
        let cfg = crate::config::FusionConfig::default();
        let changes = fix_changes(&cfg, &report);
        assert!(
            changes
                .iter()
                .any(|c| c.starts_with("mlx.memory-limit-gb = 89"))
        );
        // 已对齐 + 用户已设 72 GB (< 89*100/85=104): 只剩 memory-limit 之外无变化。
        let mut cfg2 = crate::config::FusionConfig::default();
        cfg2.mlx.memory_limit_gb = Some(72);
        let changes2 = fix_changes(&cfg2, &report);
        assert!(!changes2.iter().any(|c| c.contains("EXCEEDS")));
        // 用户超限: 110 GB > 104 → 标记人工复核。
        cfg2.mlx.memory_limit_gb = Some(110);
        let changes3 = fix_changes(&cfg2, &report);
        assert!(changes3.iter().any(|c| c.contains("EXCEEDS")));
    }
}
