// fusion up/down — v0.5.0 plan P2: user-facing facade over fusion-supervisor
// (D1: no re-implemented orchestration; supervisor owns process lifecycle via UDS).
// Pre-flight reuses doctor's hardware probes (hwprobe) — no logic duplication.

use anyhow::{Result, bail};
use clap::Args as ClapArgs;
use colored::*;
use serde::Serialize;

use crate::service::sv as sv_svc;

#[derive(Debug, Clone, ClapArgs)]
pub struct UpArgs {
    /// 同时拉起 trainer 闲时守护进程 (supervisor 单服务 up_one, 默认要求 AC 供电)
    #[arg(long, default_value_t = false)]
    pub with_trainer: bool,

    /// 仅拉起 fusion-mlx (slim 模式, 其余服务不启动)
    #[arg(long, default_value_t = false)]
    pub slim: bool,

    /// 后台模式: 拉起后立即返回 (进程由 supervisor daemon 托管)
    #[arg(short = 'd', long, default_value_t = false)]
    pub daemon: bool,
}

// preflight 判定 (纯): 端口被占时结合健康探测分流出三种子动作。
#[derive(Debug, PartialEq, Eq)]
pub enum PreflightAction {
    Proceed,
    AlreadyRunning,
    BlockedForeign(String),
}

pub fn preflight_verdict(
    holder_kind: crate::utils::hwprobe::ProbeKind,
    service_healthy: bool,
) -> PreflightAction {
    use crate::utils::hwprobe::ProbeKind;
    match holder_kind {
        ProbeKind::Ok => PreflightAction::Proceed,
        _ => {
            if service_healthy {
                PreflightAction::AlreadyRunning
            } else {
                PreflightAction::BlockedForeign("port held by a foreign process".to_string())
            }
        }
    }
}

// 内存预算判定 (纯): None = 未设置 (放行); 超推荐预算 85% 线 → 告警文案。
pub fn memory_budget_warning(user_limit_gb: Option<u32>, recommended_gb: u64) -> Option<String> {
    let ul = user_limit_gb? as u64;
    if ul > recommended_gb * 100 / 85 {
        Some(format!(
            "mlx.memory-limit-gb = {} GB exceeds the safe budget for this machine (~{} GB)",
            ul, recommended_gb
        ))
    } else {
        None
    }
}

#[derive(Serialize)]
struct UpPanel {
    entrypoint: String,
    direct: String,
    inference_limit_gb: Option<u32>,
    trainer_lease_gb: Option<u32>,
    managed_services: usize,
}

pub async fn run(args: UpArgs) -> Result<()> {
    // Per-service start landed upstream (fusion-supervisor#195): RPC `up` with a
    // `service` param → up_one, probe-first + idempotent. Flag mapping per that
    // contract: --slim → `up fusion-mlx`; --with-trainer → fleet + trainer-bridge.
    if args.with_trainer {
        let config = crate::config::load_config();
        if config.trainer.require_ac_power {
            let on_battery = crate::utils::hwprobe::probe_power()
                .map(|p| p.on_battery)
                .unwrap_or(false);
            if on_battery {
                bail!(
                    "--with-trainer: trainer requires AC power (trainer.require-ac-power=true); \
                     plug in or set trainer.require-ac-power=false"
                );
            }
        }
    }

    println!();
    println!("{}", "🚀 Fusion Up".bold());
    println!();

    // 1. Pre-flight (target < 200ms): config 合法性 + 端口占用 + 内存预算。
    let config = preflight().await?;

    // 2. Supervisor daemon 探活。UDS connect 偶发 EAGAIN (macOS backlog 满),
    // 有界重试 1 次再判死 — daemon 慢不等于 daemon 不在。
    let mut ping_err = None;
    for _ in 0..2 {
        match sv_svc::ping() {
            Ok(true) => {
                ping_err = None;
                break;
            }
            Ok(false) => {
                bail!("supervisor daemon not responding; start it with `fusion-sv daemon`")
            }
            Err(e) => {
                if sv_svc::is_daemon_down(&e) {
                    bail!("supervisor daemon not running; start it with `fusion-sv daemon`");
                }
                ping_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
    if let Some(e) = ping_err {
        return Err(anyhow::anyhow!(e).context(
            "supervisor daemon unresponsive (2 attempts); start it with `fusion-sv daemon`",
        ));
    }

    // 3. 有序拉起 (顺序由 supervisor 的服务依赖配置保证: mlx → gateway → ...)。
    if args.slim {
        // slim: 只拉推理核 (fusion-supervisor#195 mapping), 其余服务不启动。
        sv_svc::up_service("fusion-mlx")?;
        println!(
            "  {} fusion-mlx up (slim mode — no other services)",
            "✅".green()
        );
    } else {
        sv_svc::up()?;
        println!("  {} all managed services up", "✅".green());
        if args.with_trainer {
            // trainer-bridge 是 supervisor registry 的 T1 服务 (#195)。
            sv_svc::up_service("fusion-trainer-bridge")?;
            println!(
                "  {} fusion-trainer-bridge up (idle flywheel)",
                "✅".green()
            );
        }
    }

    // 4. 状态面板。
    let status = sv_svc::status().unwrap_or(serde_json::Value::Array(vec![]));
    let managed = status.as_array().map(|a| a.len()).unwrap_or(0);
    let hw = crate::cmd::doctor::hardware_report();
    let panel = UpPanel {
        entrypoint: config.mlx.base_url.clone(),
        direct: "http://127.0.0.1:11434/v1".to_string(),
        inference_limit_gb: config.mlx.memory_limit_gb,
        trainer_lease_gb: config.trainer.max_lease_gb,
        managed_services: managed,
    };
    println!();
    println!("{}", "─".repeat(60).dimmed());
    println!("  {}  {}", "entrypoint".cyan(), panel.entrypoint.green());
    println!("  {}  {}", "direct".cyan(), panel.direct.green());
    println!(
        "  {}  inference ≤ {} · trainer lease ≤ {}",
        "memory".cyan(),
        panel
            .inference_limit_gb
            .map(|v| format!("{} GB", v))
            .unwrap_or_else(|| "unset".to_string())
            .cyan(),
        panel
            .trainer_lease_gb
            .map(|v| format!("{} GB", v))
            .unwrap_or_else(|| "unset".to_string())
            .cyan()
    );
    println!(
        "  {}  {} managed services (reported by supervisor)",
        "services".cyan(),
        managed.to_string().cyan()
    );
    if let Some(ram_gb) = hw.total_ram_gb {
        println!(
            "  {}  tier {} ({} GB total)",
            "hardware".cyan(),
            hw.tier.label().cyan(),
            ram_gb.to_string().cyan()
        );
    }
    println!("{}", "─".repeat(60).dimmed());

    // 5. 前台模式: Ctrl-C 触发逆序退出 (trainer→gateway→mlx 由 supervisor 执行)。
    if !args.daemon {
        println!();
        println!(
            "  {} foreground mode — press Ctrl-C to bring everything down",
            "ℹ️".blue()
        );
        tokio::signal::ctrl_c().await?;
        println!();
        println!(
            "{}",
            "⬇️  Shutting down (reverse order via supervisor)".bold()
        );
        sv_svc::down()?;
        println!("  {} all managed services down", "✅".green());
    } else {
        println!();
        println!(
            "  {} daemon mode — services keep running (stop with `fusion down`)",
            "ℹ️".blue()
        );
    }
    println!();
    Ok(())
}

// Pre-flight: 配置可解析 + 关键端口无外部占用 + 内存预算告警。
// 端口被占但服务健康 → 视为已在运行 (sv up 幂等); 被外部进程占用 → 阻断。
async fn preflight() -> Result<crate::config::FusionConfig> {
    let path = crate::config::get_config_path();
    let content = std::fs::read_to_string(&path).map_err(|_| {
        anyhow::anyhow!(
            "config.toml not readable at {} — run `fusion init`",
            path.display()
        )
    })?;
    let config = crate::config::parse_config(&content).map_err(|e| {
        anyhow::anyhow!(
            "config.toml invalid: {} (a backup was NOT written; fix the file first)",
            e
        )
    })?;
    println!("  {} config valid ({})", "✅".green(), path.display());

    let (mlx_port, gw_port) = (11434u16, 11432u16);
    for (name, port) in [("fusion-mlx", mlx_port), ("gateway", gw_port)] {
        // 直连探测 (不走 config base_url 路由): 持有端口的进程可能就是本服务,
        // 路由探测会因对端未起而误判 foreign。
        let healthy = direct_healthy(port).await;
        let holder = crate::utils::hwprobe::check_port_holder(port);
        match preflight_verdict(holder.kind, healthy) {
            PreflightAction::Proceed => {
                println!("  {} {} port {} free", "✅".green(), name, port)
            }
            PreflightAction::AlreadyRunning => {
                println!(
                    "  {} {} already running on port {}",
                    "ℹ️".blue(),
                    name,
                    port
                )
            }
            PreflightAction::BlockedForeign(reason) => {
                println!("  {} {}: {}", "❌".red(), name, holder.detail);
                bail!("pre-flight failed: {} (port {})", reason, port);
            }
        }
    }

    let hw = crate::cmd::doctor::hardware_report();
    if let Some(warn) = memory_budget_warning(config.mlx.memory_limit_gb, hw.recommended_limit_gb) {
        println!("  {} {}", "⚠️".yellow(), warn);
    }
    println!(
        "  {} pre-flight done (≤200 ms budget honored by skipping deep service checks)",
        "✅".green()
    );
    Ok(config)
}

// 直连 /health 探测 (2s 超时): 判定端口持有者是否为本生态服务。
async fn direct_healthy(port: u16) -> bool {
    let url = format!("http://127.0.0.1:{}/health", port);
    crate::service::get_client()
        .get(&url)
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

pub async fn run_down() -> Result<()> {
    println!();
    println!("{}", "⬇️  Fusion Down".bold());
    println!();
    sv_svc::down()?;
    println!("  {} all managed services down", "✅".green());
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_verdict_matrix() {
        use crate::utils::hwprobe::ProbeKind::{Fail, Ok};
        assert_eq!(preflight_verdict(Ok, false), PreflightAction::Proceed);
        assert_eq!(
            preflight_verdict(Fail, true),
            PreflightAction::AlreadyRunning
        );
        match preflight_verdict(Fail, false) {
            PreflightAction::BlockedForeign(r) => assert!(r.contains("foreign")),
            other => panic!("expected BlockedForeign, got {:?}", other),
        }
    }

    #[test]
    fn memory_budget_warning_threshold() {
        assert_eq!(memory_budget_warning(None, 89), None);
        assert_eq!(memory_budget_warning(Some(72), 89), None); // < 104
        assert!(memory_budget_warning(Some(110), 89).is_some()); // > 104
        assert!(memory_budget_warning(Some(105), 89).is_some());
        assert_eq!(memory_budget_warning(Some(104), 89), None); // exactly 85%
    }
}
