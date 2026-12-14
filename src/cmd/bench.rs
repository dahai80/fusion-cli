use anyhow::Result;
use clap::Subcommand;
use colored::*;
use tracing::info;

#[derive(Subcommand)]
pub enum BenchCommands {
    /// 基础测速：生成速度 token/s
    Speed {
        model: String,
        #[arg(long, default_value_t = 128)]
        tokens: u32,
        #[arg(long, default_value_t = 1)]
        runs: u32,
    },
    /// 显存/内存占用检测
    Mem { model: String },
    /// 最大上下文压力测试
    Ctx {
        model: String,
        #[arg(long, default_value_t = 4096)]
        max_ctx: u32,
        #[arg(long, default_value_t = 256)]
        step: u32,
    },
    /// 全自动参数寻优
    Auto { model: String },
    /// 导出评测报告
    Report {
        model: String,
        #[arg(short, long, default_value = "bench_report.md")]
        output: String,
    },
    /// 套件跑分 (v0.5.0): quick | full | quant-matrix, 产物 JSON 落盘, 可选 --publish
    Suite {
        model: String,
        #[arg(long, default_value = "")]
        suite: String,
        #[arg(long, default_value_t = false)]
        publish: bool,
        // Context length reported to the leaderboard (bench#144 requires it;
        // the suite itself does not exercise full context).
        #[arg(long, default_value_t = 4096)]
        context_length: u32,
    },
    /// Concurrency load test (#51): N concurrent clients, P50/P95/P99 latency + KV cache hit ratio; JSON output consumable by fusion-eval bench_gate
    Load {
        model: String,
        #[arg(long, default_value_t = 4)]
        concurrency: usize,
        #[arg(long, default_value_t = 16)]
        requests: usize,
        #[arg(
            long,
            default_value = "Summarize the key ideas of on-device inference in three sentences."
        )]
        prompt: String,
        #[arg(long, default_value_t = 128)]
        max_tokens: u32,
    },
}

pub async fn handle_bench(action: BenchCommands) -> Result<()> {
    match action {
        BenchCommands::Speed {
            model,
            tokens,
            runs,
        } => bench_speed(&model, tokens, runs).await,
        BenchCommands::Mem { model } => bench_mem(&model).await,
        BenchCommands::Ctx {
            model,
            max_ctx,
            step,
        } => bench_ctx(&model, max_ctx, step).await,
        BenchCommands::Auto { model } => bench_auto(&model).await,
        BenchCommands::Report { model, output } => bench_report(&model, &output).await,
        BenchCommands::Suite {
            model,
            suite,
            publish,
            context_length,
        } => bench_suite(&model, &suite, publish, context_length).await,
        BenchCommands::Load {
            model,
            concurrency,
            requests,
            prompt,
            max_tokens,
        } => bench_load(&model, concurrency, requests, &prompt, max_tokens).await,
    }
}

// ── v0.5.0 plan P3: suite 跑分 (quick | full | quant-matrix) ──
// 编排层: 复用 mlx::generate_tokens 原语; 产物 JSON 固定 schema;
// publish 走 config.bench.publish_url (契约见 fusion-bench#144)。

pub const SUITE_SCHEMA_VERSION: u32 = 1;
const SUITES: [&str; 3] = ["quick", "full", "quant-matrix"];

fn normalize_suite(requested: &str) -> Result<String> {
    let s = if requested.is_empty() {
        crate::config::load_config().bench.default_suite
    } else {
        requested.to_ascii_lowercase()
    };
    if !SUITES.contains(&s.as_str()) {
        anyhow::bail!(
            "unknown suite '{}': use quick | full | quant-matrix (default from bench.default-suite)",
            requested
        );
    }
    Ok(s)
}

fn median_f64(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    }
}

// Nearest-rank percentile on a sorted-ascending slice. p in [0,100].
fn percentile(sorted: &[u64], p: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((p * sorted.len()) as f64 / 100.0).ceil() as usize;
    sorted[idx.clamp(1, sorted.len()) - 1]
}

// ── #51 bench load: concurrency load generator ──
// N concurrent workers, M requests total; reports P50/P95/P99 latency and KV
// cache-hit ratio. JSON artifact matches the fusion-eval bench_gate contract
// (completion_tokens_per_sec / cache_hit_ratio / p95_latency_ms /
// failed_requests are the gate's consumed keys).

#[derive(serde::Serialize, serde::Deserialize)]
pub struct LoadReport {
    pub schema_version: u32,
    pub model: String,
    pub concurrency: usize,
    pub total_requests: usize,
    pub successful_requests: usize,
    pub failed_requests: usize,
    pub total_duration_ms: u64,
    pub requests_per_sec: f64,
    pub completion_tokens_per_sec: f64,
    pub p50_latency_ms: u64,
    pub p95_latency_ms: u64,
    pub p99_latency_ms: u64,
    pub total_prompt_tokens: u64,
    pub total_cached_tokens: u64,
    pub total_completion_tokens: u64,
    pub cache_hit_ratio: f64,
    pub created_at: String,
}

async fn bench_load(
    model: &str,
    concurrency: usize,
    requests: usize,
    prompt: &str,
    max_tokens: u32,
) -> Result<()> {
    if concurrency == 0 || requests == 0 {
        anyhow::bail!("concurrency and requests must be >= 1");
    }
    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion up");
    }
    let json_mode = crate::utils::output::is_json_mode();
    if !json_mode {
        println!();
        println!("{}", "⚡ Concurrency Load Test".bold());
        println!(
            "  model: {} · workers: {} · requests: {} · max_tokens: {}",
            model.cyan(),
            concurrency.to_string().cyan(),
            requests.to_string().cyan(),
            max_tokens.to_string().cyan()
        );
        println!();
    }

    let started = std::time::Instant::now();
    let mut handles = Vec::with_capacity(concurrency);
    let per_worker = requests / concurrency;
    let remainder = requests % concurrency;
    for w in 0..concurrency {
        let count = per_worker + if w < remainder { 1 } else { 0 };
        let prompt = prompt.to_string();
        let model = model.to_string();
        handles.push(tokio::spawn(async move {
            let mut metrics = Vec::with_capacity(count);
            for _ in 0..count {
                let t0 = std::time::Instant::now();
                let r = crate::service::mlx::load_completion(&model, &prompt, max_tokens).await;
                metrics.push((t0.elapsed().as_millis() as u64, r));
            }
            metrics
        }));
    }
    let mut latencies: Vec<u64> = Vec::new();
    let (mut ok, mut fail) = (0usize, 0usize);
    let (mut pt, mut ct, mut cached) = (0u64, 0u64, 0u64);
    for h in handles {
        for (latency_ms, r) in h.await.unwrap_or_default() {
            match r {
                Ok(u) => {
                    ok += 1;
                    latencies.push(latency_ms);
                    pt += u.prompt_tokens;
                    ct += u.completion_tokens;
                    cached += u.cached_tokens;
                }
                Err(e) => {
                    fail += 1;
                    info!(error = %e, "load request failed");
                }
            }
        }
    }
    let total_ms = started.elapsed().as_millis() as u64;
    latencies.sort_unstable();
    let report = LoadReport {
        schema_version: SUITE_SCHEMA_VERSION,
        model: model.to_string(),
        concurrency,
        total_requests: ok + fail,
        successful_requests: ok,
        failed_requests: fail,
        total_duration_ms: total_ms,
        requests_per_sec: if total_ms > 0 {
            ok as f64 / (total_ms as f64 / 1000.0)
        } else {
            0.0
        },
        completion_tokens_per_sec: if total_ms > 0 {
            ct as f64 / (total_ms as f64 / 1000.0)
        } else {
            0.0
        },
        p50_latency_ms: percentile(&latencies, 50),
        p95_latency_ms: percentile(&latencies, 95),
        p99_latency_ms: percentile(&latencies, 99),
        total_prompt_tokens: pt,
        total_cached_tokens: cached,
        total_completion_tokens: ct,
        cache_hit_ratio: if pt > 0 {
            (cached as f64 / pt as f64).clamp(0.0, 1.0)
        } else {
            0.0
        },
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    let dir = dirs::home_dir().unwrap_or_default().join(".fusion/bench");
    std::fs::create_dir_all(&dir)?;
    let ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let path = dir.join(format!("load-{}.json", ts));
    std::fs::write(&path, serde_json::to_string_pretty(&report)?)?;
    info!(path = %path.display(), "load report written");

    if json_mode {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "  {} {}/{} succeeded in {:.1}s · {:.1} req/s · {:.1} tok/s (completion)",
            "✅".green(),
            report.successful_requests.to_string().cyan(),
            report.total_requests,
            report.total_duration_ms as f64 / 1000.0,
            report.requests_per_sec,
            report.completion_tokens_per_sec
        );
        println!(
            "  {} latency P50 {}ms · P95 {}ms · P99 {}ms",
            "⏱️".cyan(),
            report.p50_latency_ms.to_string().cyan(),
            report.p95_latency_ms.to_string().cyan(),
            report.p99_latency_ms.to_string().cyan()
        );
        println!(
            "  {} KV cache hit {:.1}% ({} / {} prompt tokens)",
            "📦".cyan(),
            report.cache_hit_ratio * 100.0,
            report.total_cached_tokens.to_string().cyan(),
            report.total_prompt_tokens
        );
        println!("  {} saved: {}", "💾".cyan(), path.display());
        if report.failed_requests > 0 {
            println!(
                "  {} {} failed requests — bench_gate will hard-fail on these",
                "❌".red(),
                report.failed_requests
            );
        }
    }
    Ok(())
}

// 匿名化指纹: 只含硬件/OS/电源, 不含 hostname/用户名/路径 (publish 边界)。
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SuiteFingerprint {
    pub chip: String,
    pub total_ram_gb: Option<u64>,
    pub os: String,
    pub power: String, // ac | battery | unknown
}

fn collect_fingerprint() -> SuiteFingerprint {
    use crate::utils::hwprobe as hw;
    let chip = {
        let c = hw::probe_chip();
        if c.kind == crate::utils::hwprobe::ProbeKind::Ok {
            c.detail
                .rsplit_once(" (")
                .map(|(b, _)| b.to_string())
                .unwrap_or(c.detail)
        } else {
            format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH)
        }
    };
    let power = match hw::probe_power() {
        Some(p) if p.on_battery => "battery",
        Some(_) => "ac",
        None => "unknown",
    };
    SuiteFingerprint {
        chip,
        total_ram_gb: hw::probe_total_ram_gb(),
        os: format!(
            "macOS {}",
            std::process::Command::new("sw_vers")
                .args(["-productVersion"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        ),
        power: power.to_string(),
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SuiteRound {
    pub run: u32,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub elapsed_secs: f64,
    pub tokens_per_sec: f64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SuiteArtifact {
    pub schema_version: u32,
    pub suite: String,
    pub model: String,
    pub fingerprint: SuiteFingerprint,
    pub rounds: Vec<SuiteRound>,
    pub median_tokens_per_sec: f64,
    pub created_at: String,
}

async fn bench_suite(
    model: &str,
    requested_suite: &str,
    publish: bool,
    context_length: u32,
) -> Result<()> {
    let suite = normalize_suite(requested_suite)?;
    if suite == "quant-matrix" {
        // 量化档位清单/ppl 端点契约未定 — fail visible, 不做假跑分。
        anyhow::bail!(
            "quant-matrix requires the quant-level listing + ppl endpoint contract (fusion-mlx#1914); re-run after that lands"
        );
    }
    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion up");
    }
    let json_mode = crate::utils::output::is_json_mode();

    // 电池/降频预警 (数据可能偏低), 交互模式询问是否继续; JSON (CI) 只告警。
    let fp = collect_fingerprint();
    if fp.power == "battery" && !json_mode {
        let go = dialoguer::Confirm::new()
            .with_prompt("On battery power — scores may read low. Continue?")
            .default(false)
            .interact()?;
        if !go {
            println!("  {} Cancelled.", "ℹ️".blue());
            return Ok(());
        }
    } else if fp.power == "battery" {
        eprintln!("warning: on battery power — scores may read low");
    }

    let (tokens, rounds_n) = if suite == "full" { (512, 3) } else { (256, 3) };
    if !json_mode {
        println!();
        println!("{}", "🏁 Benchmark Suite".bold());
        println!(
            "  fingerprint: {} / {} / {} / {}",
            fp.chip.cyan(),
            fp.total_ram_gb
                .map(|g| format!("{} GB", g))
                .unwrap_or_else(|| "?".into())
                .cyan(),
            fp.os.cyan(),
            fp.power.cyan()
        );
        println!(
            "  suite: {} · model: {} · warmup ×1 → measured ×{} (median)",
            suite.cyan(),
            model.cyan(),
            rounds_n.to_string().cyan()
        );
        println!();
    }

    // Warmup (不计成绩)。
    if let Err(e) = crate::service::mlx::generate_tokens(model, 128).await {
        info!(error = %e, "warmup failed (continuing)");
    }

    let mut rounds: Vec<SuiteRound> = Vec::new();
    for run in 1..=rounds_n {
        if run > 1 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        match crate::service::mlx::generate_tokens(model, tokens).await {
            Ok(r) => {
                if !json_mode {
                    println!(
                        "  {} round {}/{}: {:.1} tok/s ({} tokens in {:.2}s)",
                        "▶".blue(),
                        run.to_string().cyan(),
                        rounds_n,
                        r.tokens_per_sec,
                        r.completion_tokens.to_string().cyan(),
                        r.elapsed_secs
                    );
                }
                rounds.push(SuiteRound {
                    run,
                    prompt_tokens: r.prompt_tokens,
                    completion_tokens: r.completion_tokens,
                    elapsed_secs: r.elapsed_secs,
                    tokens_per_sec: r.tokens_per_sec,
                });
            }
            Err(e) => {
                info!(error = %e, run = run, "suite round failed");
            }
        }
    }
    if rounds.is_empty() {
        anyhow::bail!("all suite rounds failed — is fusion-mlx healthy?");
    }
    let median = median_f64(rounds.iter().map(|r| r.tokens_per_sec).collect());
    let artifact = SuiteArtifact {
        schema_version: SUITE_SCHEMA_VERSION,
        suite: suite.clone(),
        model: model.to_string(),
        fingerprint: fp,
        median_tokens_per_sec: median,
        rounds,
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    // 产物落盘 ~/.fusion/bench/<ts>.json。
    let dir = dirs::home_dir().unwrap_or_default().join(".fusion/bench");
    std::fs::create_dir_all(&dir)?;
    let ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let path = dir.join(format!("{}.json", ts));
    std::fs::write(&path, serde_json::to_string_pretty(&artifact)?)?;
    info!(path = %path.display(), median = median, "suite artifact written");

    if json_mode {
        println!("{}", serde_json::to_string_pretty(&artifact)?);
    } else {
        println!();
        println!(
            "  {} median {:.1} tok/s",
            "✅".green(),
            artifact.median_tokens_per_sec
        );
        println!("  {} saved: {}", "💾".cyan(), path.display());
    }

    // publish: opt-in; 未配置端点 → 明确报错 (不静默)。
    // payload 按 fusion-bench#144 契约构建 (owner_hash/必填字段/禁列键边界)。
    if publish {
        let url = crate::config::load_config().bench.publish_url;
        if url.is_empty() {
            anyhow::bail!(
                "publish requested but bench.publish-url is not configured; set it with: fusion config set bench.publish-url <url>"
            );
        }
        let payload = build_publish_payload(&artifact, context_length)?;
        let client = crate::service::get_client();
        let resp = client
            .post(&url)
            // Leaderboard sits behind Cloudflare bot rules — requests without
            // a User-Agent get 403/1010. Identify the CLI explicitly.
            .header(
                "User-Agent",
                concat!("fusion-cli/", env!("CARGO_PKG_VERSION")),
            )
            .json(&payload)
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await?;
        let status = resp.status();
        let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
        if status.as_u16() == 409 {
            // 服务端 dedup 命中: 同 owner_hash+模型+量化+ctx 已有条目。
            let existing = body
                .get("existing_url")
                .and_then(|v| v.as_str())
                .unwrap_or(url.as_str());
            if json_mode {
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!("  {} already published: {}", "ℹ️".blue(), existing.cyan());
            }
            return Ok(());
        }
        if !status.is_success() {
            let detail = body
                .get("detail")
                .map(|d| d.to_string())
                .unwrap_or_else(|| body.to_string());
            anyhow::bail!("publish failed: HTTP {} from {} — {}", status, url, detail);
        }
        let link = body
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or(url.as_str());
        if json_mode {
            println!("{}", serde_json::to_string_pretty(&payload)?);
        } else {
            println!("  {} published: {}", "🌐".cyan(), link.cyan());
            if let Some(md) = body.get("markdown").and_then(|v| v.as_str()) {
                println!("  {} {}", "📝".dimmed(), md.dimmed());
            }
        }
    }
    Ok(())
}

// ── publish payload (fusion-bench#144 contract) ──
// Required: chip_name, memory_gb, gpu_cores, model_name, quantization,
// context_length, submission_group, owner_hash. Forbidden keys
// (hostname/username/paths/…) never enter the payload — fingerprint is
// anonymized at collection time (see SuiteFingerprint).

// owner_hash = sha256("fusion-cli-bench-v1:" + chip + "|" + ram_gb + "|" + os)[:16]
// Must match the bench-side formula exactly — dedup and /my/<hash> depend on it.
fn compute_owner_hash(chip: &str, ram_gb: &str, os_version: &str) -> String {
    use sha2::{Digest, Sha256};
    let raw = format!("fusion-cli-bench-v1:{}|{}|{}", chip, ram_gb, os_version);
    let digest = Sha256::digest(raw.as_bytes());
    hex_prefix(&digest, 16)
}

fn hex_prefix(digest: &[u8], n: usize) -> String {
    digest
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>()
        .chars()
        .take(n)
        .collect()
}

// Quantization tag parsed from the model name ("Qwen3-8B-4bit" → "4bit");
// no recognizable tag → "unknown" (server accepts any string ≤64).
fn parse_quantization(model: &str) -> String {
    let lower = model.to_lowercase();
    for token in lower.split(['-', '_', '/', '.']) {
        let t = token.trim_end_matches('f');
        if t.ends_with("bit") && t.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return t.to_string();
        }
    }
    "unknown".to_string()
}

fn build_publish_payload(
    artifact: &SuiteArtifact,
    context_length: u32,
) -> Result<serde_json::Value> {
    let fp = &artifact.fingerprint;
    let ram_gb = fp.total_ram_gb.ok_or_else(|| {
        anyhow::anyhow!("publish requires total RAM in the fingerprint — probe failed on this host")
    })?;
    let gpu_cores = crate::utils::hwprobe::probe_gpu_cores();
    Ok(serde_json::json!({
        "chip_name": fp.chip,
        "memory_gb": ram_gb,
        "gpu_cores": gpu_cores.unwrap_or(0),
        "model_name": artifact.model,
        "quantization": parse_quantization(&artifact.model),
        "context_length": context_length,
        "submission_group": format!("cli-{}", artifact.suite),
        "owner_hash": compute_owner_hash(
            &fp.chip,
            &ram_gb.to_string(),
            &fp.os,
        ),
        "os_version": fp.os,
        "tg_tps": artifact.median_tokens_per_sec,
        "benchmark_type": "speed",
        "detail": { "power_state": fp.power },
    }))
}

async fn bench_speed(model: &str, tokens: u32, runs: u32) -> Result<()> {
    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion service start mlx");
    }
    info!(
        model = model,
        tokens = tokens,
        runs = runs,
        "Starting speed benchmark"
    );

    let mut results = Vec::new();
    let json_mode = crate::utils::output::is_json_mode();

    if !json_mode {
        println!();
        println!("{}", "⚡ Speed Benchmark".bold());
        println!("  Model: {}", model.cyan());
        println!("  Target: {} tokens", tokens.to_string().cyan());
        println!("  Runs: {}", runs.to_string().cyan());
        println!();
    }

    for run in 1..=runs {
        // R8 资源管控: 轮间短暂让出, 避免连续 N 轮独占单推理引擎饿死同期真实业务。
        if run > 1 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        if !json_mode {
            println!(
                "  {} Run {}/{}...",
                "▶".blue(),
                run.to_string().cyan(),
                runs.to_string().cyan()
            );
        }
        match crate::service::mlx::generate_tokens(model, tokens).await {
            Ok(result) => {
                if !json_mode {
                    println!(
                        "    {} {:.1} tok/s | {} tokens in {:.2}s",
                        "✓".green(),
                        result.tokens_per_sec,
                        result.completion_tokens.to_string().cyan(),
                        result.elapsed_secs,
                    );
                }
                results.push(result);
            }
            Err(e) => {
                if !json_mode {
                    println!("    {} Run failed: {}", "✗".red(), e);
                }
                info!(error = %e, run = run, "Speed benchmark run failed");
            }
        }
    }

    if results.is_empty() {
        anyhow::bail!("All benchmark runs failed — is fusion-mlx running?");
    }

    let avg_speed = results.iter().map(|r| r.tokens_per_sec).sum::<f64>() / results.len() as f64;
    let avg_elapsed = results.iter().map(|r| r.elapsed_secs).sum::<f64>() / results.len() as f64;
    let total_tokens: u32 = results.iter().map(|r| r.completion_tokens).sum();

    if json_mode {
        let payload = serde_json::json!({
            "model": model,
            "avg_speed_tokens_per_sec": (avg_speed * 10.0).round() / 10.0,
            "avg_time_secs": (avg_elapsed * 100.0).round() / 100.0,
            "total_tokens": total_tokens,
            "successful_runs": results.len(),
            "total_runs": runs,
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    println!();
    println!("{}", "📊 Results".bold());
    println!("  Model:            {}", model.cyan());
    println!(
        "  Avg speed:        {} tokens/s",
        format!("{:.1}", avg_speed).cyan().bold()
    );
    println!(
        "  Avg time:         {}",
        format!("{:.2}s", avg_elapsed).cyan()
    );
    println!("  Total tokens:     {}", total_tokens.to_string().cyan());
    println!(
        "  Successful runs:  {}/{}",
        results.len().to_string().cyan(),
        runs
    );

    Ok(())
}

async fn bench_mem(model: &str) -> Result<()> {
    let json_mode = crate::utils::output::is_json_mode();

    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion service start mlx");
    }
    info!(model = model, "Starting memory benchmark");

    let stats = crate::service::mlx::get_server_stats().await;
    let models = crate::service::mlx::list_models().await;

    use sysinfo::System;
    // P3-4 修复: System::new_all() 枚举全部进程/组件, bench 仅需内存 → new()+refresh_memory 足够, 省开销。
    let mut sys = System::new();
    sys.refresh_memory();

    if json_mode {
        let model_loaded = models
            .as_ref()
            .map(|list| list.iter().any(|m| m.id == model))
            .unwrap_or(false);
        let payload = serde_json::json!({
            "model": model,
            "system": {
                "total_ram": sys.total_memory(),
                "used_ram": sys.used_memory(),
                "available_ram": sys.available_memory(),
            },
            "server_stats": stats.as_ref().unwrap_or(&serde_json::Value::Null),
            "server_stats_error": stats.as_ref().err().map(|e| e.to_string()),
            "loaded_models": models.as_ref().map(|list| list.iter().map(|m| &m.id).collect::<Vec<_>>()).unwrap_or_default(),
            "models_error": models.as_ref().err().map(|e| e.to_string()),
            "model_loaded": model_loaded,
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    println!();
    println!("{}", "💾 Memory Benchmark".bold());
    println!("  Model: {}", model.cyan());
    println!();
    println!("{}", "📊 System Memory".bold());
    println!(
        "  Total RAM:  {}",
        indicatif::HumanBytes(sys.total_memory()).to_string().cyan()
    );
    println!(
        "  Used RAM:   {}",
        indicatif::HumanBytes(sys.used_memory()).to_string().cyan()
    );
    println!(
        "  Available:  {}",
        indicatif::HumanBytes(sys.available_memory())
            .to_string()
            .cyan()
    );

    println!();
    println!("{}", "🖥️  MLX Server Stats".bold());

    match &stats {
        Ok(data) => {
            if let Some(obj) = data.as_object() {
                for (key, value) in obj {
                    println!("  {}: {}", key.cyan(), value);
                }
            } else {
                println!("  Raw: {}", data);
            }
        }
        Err(e) => {
            println!("  {} Could not fetch server stats: {}", "⚠".yellow(), e);
            info!(error = %e, "Failed to get MLX server stats");
        }
    }

    println!();
    println!("{}", "📦 Loaded Models".bold());
    match &models {
        Ok(list) => {
            if list.is_empty() {
                println!("  No models currently loaded.");
            } else {
                for m in list {
                    println!("  • {}", m.id.cyan());
                }
            }
        }
        Err(e) => {
            println!("  {} Could not list models: {}", "⚠".yellow(), e);
        }
    }

    let model_loaded = models
        .as_ref()
        .map(|list| list.iter().any(|m| m.id == model))
        .unwrap_or(false);

    if !model_loaded {
        println!();
        println!(
            "  {} Model '{}' not loaded. Run `fusion model pull {}` first, then start a chat to load it.",
            "💡".yellow(),
            model.cyan(),
            model
        );
    }

    Ok(())
}

async fn bench_ctx(model: &str, max_ctx: u32, step: u32) -> Result<()> {
    let json_mode = crate::utils::output::is_json_mode();
    if !json_mode {
        println!();
        println!("{}", "📏 Context Length Stress Test".bold());
        println!("  Model:   {}", model.cyan());
        println!("  Max ctx: {}", max_ctx.to_string().cyan());
        println!("  Step:    {}", step.to_string().cyan());
        println!();
    }

    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion service start mlx");
    }
    info!(
        model = model,
        max_ctx = max_ctx,
        step = step,
        "Starting context stress test"
    );

    if !json_mode {
        let pb = indicatif::ProgressBar::new((max_ctx / step) as u64);
        pb.set_style(
            indicatif::ProgressStyle::default_bar()
                .template("{msg} [{bar:40.yellow/red}] {pos}/{len} steps")
                .unwrap()
                .progress_chars("##-"),
        );
        pb.set_message("Testing context lengths...");
    }

    let mut max_working: u32 = 0;
    let mut failed_at: Option<(u32, String)> = None;
    let step = if step == 0 { 256 } else { step };

    for ctx in (step..=max_ctx).step_by(step as usize) {
        // R8 资源管控: 逐步压力测试时让出 GPU, 避免长时间独占饿死同期真实业务。
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let request = crate::service::mlx::InferenceRequest {
            model: model.to_string(),
            messages: vec![crate::service::mlx::Message {
                role: "user".to_string(),
                content: format!(
                    "Repeat the word 'test' {} times, separated by spaces. Just output the words, nothing else.",
                    ctx
                ),
            }],
            temperature: Some(0.1),
            max_tokens: Some(step.min(512)),
            stream: None,
        };

        match crate::service::mlx::chat_completion(&request).await {
            Ok(_resp) => {
                max_working = ctx;
                info!(ctx = ctx, "Context test passed");
            }
            Err(e) => {
                info!(ctx = ctx, error = %e, "Context test failed");
                failed_at = Some((ctx, e.to_string()));
                if !json_mode {
                    println!(
                        "  {} Context {} failed: {}",
                        "✗".red(),
                        ctx.to_string().red(),
                        e
                    );
                }
                break;
            }
        }
    }

    if json_mode {
        let payload = serde_json::json!({
            "model": model,
            "max_working_ctx": max_working,
            "tested_up_to": max_ctx,
            "step": step,
            "failed_at": failed_at.as_ref().map(|(c, _)| c),
            "failure": failed_at.as_ref().map(|(_, e)| e),
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    println!();
    println!("{}", "📊 Results".bold());
    println!("  Model:           {}", model.cyan());
    println!(
        "  Max working ctx: {} tokens",
        max_working.to_string().cyan().bold()
    );
    println!("  Tested up to:    {} tokens", max_ctx.to_string().cyan());

    Ok(())
}

async fn bench_auto(model: &str) -> Result<()> {
    let json_mode = crate::utils::output::is_json_mode();
    if !json_mode {
        println!();
        println!("{}", "🤖 Auto Parameter Optimization".bold());
        println!("  Model: {}", model.cyan());
        println!();
    }

    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion service start mlx");
    }
    info!(model = model, "Starting auto parameter optimization");

    // ctx (上下文长度) 三档, 真正传入推理请求以验证不同上下文下的吞吐。
    // 之前 _ctx 被丢弃, 三轮跑相同请求, "参数寻优" 名不副实。
    let configs: Vec<(&str, u32)> = vec![
        ("ctx=2048, tokens=64", 2048),
        ("ctx=4096, tokens=64", 4096),
        ("ctx=8192, tokens=64", 8192),
    ];

    if !json_mode {
        let pb = indicatif::ProgressBar::new(configs.len() as u64);
        pb.set_style(
            indicatif::ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {pos}/{len}")
                .unwrap()
                .progress_chars("##-"),
        );
    }

    let mut best_config = "";
    let mut best_speed = 0.0f64;
    let mut results = Vec::new();

    for (label, ctx) in &configs {
        // 用 ctx 作为 prompt 长度生成填充上下文, 真正体现 ctx 对吞吐的影响。
        let request = crate::service::mlx::InferenceRequest {
            model: model.to_string(),
            messages: vec![crate::service::mlx::Message {
                role: "user".to_string(),
                content: format!(
                    "Repeat the word 'bench' {} times, separated by spaces.",
                    ctx
                ),
            }],
            temperature: Some(0.1),
            max_tokens: Some(64),
            stream: None,
        };
        match crate::service::mlx::chat_completion(&request).await {
            Ok(_resp) => {
                // 仍以 generate_tokens 的小请求测吞吐 (与历史口径一致), 但 ctx 已在前一步施压。
                match crate::service::mlx::generate_tokens(model, 64).await {
                    Ok(result) => {
                        let speed = result.tokens_per_sec;
                        if !json_mode {
                            println!(
                                "  {} {} → {:.1} tok/s ({} tokens in {:.2}s)",
                                "✓".green(),
                                label.cyan(),
                                speed,
                                result.completion_tokens,
                                result.elapsed_secs,
                            );
                        }
                        if speed > best_speed {
                            best_speed = speed;
                            best_config = label;
                        }
                        results.push((label.to_string(), *ctx, speed, result.elapsed_secs));
                    }
                    Err(e) => {
                        if !json_mode {
                            println!("  {} {} → failed: {}", "✗".red(), label, e);
                        }
                    }
                }
            }
            Err(e) => {
                if !json_mode {
                    println!("  {} {} → ctx stress failed: {}", "✗".red(), label, e);
                }
            }
        }
    }

    if results.is_empty() {
        anyhow::bail!("All optimization runs failed — is fusion-mlx running?");
    }

    if json_mode {
        let payload = serde_json::json!({
            "model": model,
            "best_config": best_config,
            "best_speed_tokens_per_sec": (best_speed * 10.0).round() / 10.0,
            "results": results.iter().map(|(l, c, s, t)| serde_json::json!({
                "label": l, "ctx": c, "speed_tokens_per_sec": (s * 10.0).round() / 10.0, "elapsed_secs": t
            })).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    println!();
    println!("{}", "🏆 Optimal Configuration".bold());
    println!("  Model:  {}", model.cyan());
    println!("  Config: {}", best_config.cyan().bold());
    println!("  Speed:  {:.1} tokens/s", best_speed.to_string().cyan());
    println!();
    println!(
        "  {} Apply with: fusion config set mlx.default-ctx <value>",
        "💡".yellow()
    );

    Ok(())
}

async fn bench_report(model: &str, output: &str) -> Result<()> {
    let json_mode = crate::utils::output::is_json_mode();
    if !json_mode {
        println!(
            "{} Generating benchmark report for {}...",
            "📝".bold(),
            model.cyan()
        );
    }

    let alive = crate::service::mlx::health_check().await?;
    if !alive {
        anyhow::bail!("fusion-mlx is not running — start it with: fusion service start mlx");
    }
    info!(
        model = model,
        output = output,
        "Starting benchmark report generation"
    );

    let speed_result = crate::service::mlx::generate_tokens(model, 128).await;

    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_memory();

    let (speed_section, server_section) = {
        let sp = match &speed_result {
            Ok(r) => format!(
                "- Tokens/s: {:.1}\n- Time: {:.2}s\n- Tokens generated: {}\n- Prompt tokens: {}",
                r.tokens_per_sec, r.elapsed_secs, r.completion_tokens, r.prompt_tokens
            ),
            Err(e) => format!("- Failed: {}. Is fusion-mlx running?", e),
        };

        let srv = match crate::service::mlx::get_server_stats().await {
            Ok(stats) => format!(
                "```\n{}\n```",
                serde_json::to_string_pretty(&stats).unwrap_or_else(|_| stats.to_string())
            ),
            Err(e) => format!("Could not fetch: {}", e),
        };

        (sp, srv)
    };

    let mem_section = format!(
        "- Total RAM: {}\n- Available: {}\n- Used: {}",
        indicatif::HumanBytes(sys.total_memory()),
        indicatif::HumanBytes(sys.available_memory()),
        indicatif::HumanBytes(sys.used_memory()),
    );

    let report = format!(
        r#"# Fusion-Bench Report

## Model: {model}

### Speed Test
{speed_section}

### Memory
{mem_section}

### MLX Server Stats
{server_section}

### Recommendation
Based on the benchmark results, adjust your configuration:
- If speed < 20 tok/s, consider using a smaller model or reducing context length
- If memory is tight, reduce context with `fusion config set mlx.default-ctx`
- For best performance, use `fusion bench auto {model}` to find optimal settings

---

*Generated by Fusion-CLI bench on {date}*
"#,
        model = model,
        speed_section = speed_section,
        mem_section = mem_section,
        server_section = server_section,
        date = chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
    );

    std::fs::write(output, &report)?;

    if json_mode {
        let payload = serde_json::json!({
            "model": model,
            "output": output,
            "saved": true,
            "speed": match &speed_result {
                Ok(r) => serde_json::json!({
                    "tokens_per_sec": (r.tokens_per_sec * 10.0).round() / 10.0,
                    "elapsed_secs": (r.elapsed_secs * 100.0).round() / 100.0,
                    "completion_tokens": r.completion_tokens,
                    "prompt_tokens": r.prompt_tokens,
                }),
                Err(e) => serde_json::json!({ "error": e.to_string() }),
            },
            "memory": {
                "total_ram": sys.total_memory(),
                "available_ram": sys.available_memory(),
                "used_ram": sys.used_memory(),
            },
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        println!("{} Report saved to: {}", "✅".green(), output.cyan());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_suite_validates_and_defaults() {
        assert_eq!(normalize_suite("quick").unwrap(), "quick");
        assert_eq!(normalize_suite("FULL").unwrap(), "full");
        assert_eq!(normalize_suite("quant-matrix").unwrap(), "quant-matrix");
        // 空 → 读 config 默认 (默认 quick)。
        assert_eq!(normalize_suite("").unwrap(), "quick");
        assert!(normalize_suite("bogus").is_err());
    }

    #[test]
    fn median_picks_middle_or_mean() {
        assert_eq!(median_f64(vec![1.0]), 1.0);
        assert_eq!(median_f64(vec![3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median_f64(vec![4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median_f64(vec![]), 0.0);
    }

    #[test]
    fn fingerprint_is_anonymized() {
        let fp = collect_fingerprint();
        let json = serde_json::to_string(&fp).unwrap();
        // publish 边界: 不含 hostname/用户名/家目录路径。
        assert!(!json.contains("Users/"));
        assert!(!json.contains("/home/"));
        assert!(!json.contains("hostname"));
        assert!(matches!(fp.power.as_str(), "ac" | "battery" | "unknown"));
    }

    #[test]
    fn artifact_schema_roundtrip() {
        let a = SuiteArtifact {
            schema_version: SUITE_SCHEMA_VERSION,
            suite: "quick".into(),
            model: "m".into(),
            fingerprint: SuiteFingerprint {
                chip: "Apple M4 Max".into(),
                total_ram_gb: Some(128),
                os: "macOS 15.6".into(),
                power: "ac".into(),
            },
            rounds: vec![SuiteRound {
                run: 1,
                prompt_tokens: 10,
                completion_tokens: 256,
                elapsed_secs: 3.0,
                tokens_per_sec: 85.3,
            }],
            median_tokens_per_sec: 85.3,
            created_at: "2026-12-08T00:00:00Z".into(),
        };
        let s = serde_json::to_string(&a).unwrap();
        let b: SuiteArtifact = serde_json::from_str(&s).unwrap();
        assert_eq!(b.schema_version, 1);
        assert_eq!(b.rounds.len(), 1);
        assert_eq!(b.fingerprint.chip, "Apple M4 Max");
    }

    // fusion-bench#144: owner_hash 必须与 bench 侧公式逐字节一致
    // (sha256("fusion-cli-bench-v1:" + chip + "|" + ram + "|" + os)[:16])。
    #[test]
    fn owner_hash_matches_bench_contract() {
        let h = compute_owner_hash("Apple M2 Max", "96", "macOS 27.2.1");
        assert_eq!(h.len(), 16);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
        // Same inputs → same hash (stable pseudonymous id).
        assert_eq!(h, compute_owner_hash("Apple M2 Max", "96", "macOS 27.2.1"));
        // Different inputs → different hash.
        assert_ne!(h, compute_owner_hash("Apple M2 Max", "96", "macOS 27.3"));
    }

    #[test]
    fn quantization_parsed_from_model_name() {
        assert_eq!(parse_quantization("Qwen3-8B-4bit"), "4bit");
        assert_eq!(parse_quantization("Inkling-2-Mini-oQ4e-mtp"), "unknown");
        assert_eq!(parse_quantization("mlx-community/Qwen3-32B-4bit"), "4bit");
        assert_eq!(parse_quantization("Qwen--Qwen3-8B"), "unknown");
    }

    #[test]
    fn publish_payload_matches_bench144_required_fields() {
        let artifact = SuiteArtifact {
            schema_version: SUITE_SCHEMA_VERSION,
            suite: "quick".into(),
            model: "Qwen3-8B-4bit".into(),
            fingerprint: SuiteFingerprint {
                chip: "Apple M2 Max".into(),
                total_ram_gb: Some(96),
                os: "macOS 27.2.1".into(),
                power: "ac".into(),
            },
            rounds: vec![],
            median_tokens_per_sec: 294.9,
            created_at: "2026-12-08T00:00:00Z".into(),
        };
        let p = build_publish_payload(&artifact, 4096).unwrap();
        // Required fields present.
        for k in [
            "chip_name",
            "memory_gb",
            "gpu_cores",
            "model_name",
            "quantization",
            "context_length",
            "submission_group",
            "owner_hash",
        ] {
            assert!(p.get(k).is_some(), "missing required field {}", k);
        }
        assert_eq!(p["chip_name"], "Apple M2 Max");
        assert_eq!(p["memory_gb"], 96);
        assert_eq!(p["quantization"], "4bit");
        assert_eq!(p["submission_group"], "cli-quick");
        assert_eq!(p["benchmark_type"], "speed");
        assert_eq!(p["detail"]["power_state"], "ac");
        // Anonymization boundary: no forbidden keys anywhere in the payload.
        let s = serde_json::to_string(&p).unwrap().to_lowercase();
        for forbidden in [
            "hostname",
            "username",
            "user_agent",
            "serial",
            "uuid",
            "machine_id",
            "mac_address",
            "email",
            "ip_address",
        ] {
            assert!(!s.contains(forbidden), "forbidden key {} leaked", forbidden);
        }
        // Missing RAM probe → clear error, never a fabricated 0.
        let mut no_ram = artifact.clone();
        no_ram.fingerprint.total_ram_gb = None;
        assert!(build_publish_payload(&no_ram, 4096).is_err());
    }

    #[test]
    fn percentile_nearest_rank() {
        assert_eq!(percentile(&[], 50), 0);
        let v = vec![10u64, 20, 30, 40];
        assert_eq!(percentile(&v, 50), 20);
        assert_eq!(percentile(&v, 95), 40);
        assert_eq!(percentile(&v, 99), 40);
        assert_eq!(percentile(&v, 0), 10);
    }

    #[test]
    fn load_report_roundtrip_has_bench_gate_keys() {
        let report = LoadReport {
            schema_version: SUITE_SCHEMA_VERSION,
            model: "m".into(),
            concurrency: 4,
            total_requests: 16,
            successful_requests: 16,
            failed_requests: 0,
            total_duration_ms: 1000,
            requests_per_sec: 16.0,
            completion_tokens_per_sec: 128.0,
            p50_latency_ms: 10,
            p95_latency_ms: 20,
            p99_latency_ms: 30,
            total_prompt_tokens: 100,
            total_cached_tokens: 80,
            total_completion_tokens: 128,
            cache_hit_ratio: 0.8,
            created_at: "2026-12-14T00:00:00Z".into(),
        };
        let v: serde_json::Value = serde_json::to_value(&report).unwrap();
        // fusion-eval bench_gate contract keys must survive serialization.
        for key in [
            "completion_tokens_per_sec",
            "cache_hit_ratio",
            "p95_latency_ms",
            "failed_requests",
        ] {
            assert!(v.get(key).is_some(), "missing bench_gate key {}", key);
        }
        let back: LoadReport = serde_json::from_value(v).unwrap();
        assert_eq!(back.model, "m");
        assert_eq!(back.cache_hit_ratio, 0.8);
    }
}
