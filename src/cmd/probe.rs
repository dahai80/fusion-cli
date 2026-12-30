// fusion probe — remote probe execution over HTTP (issue #66, GAP-001).
// HarmonyOS clients have no ssh binary, so a thin client must be able to
// run/collect remote probes (tailscale state, host load, doctor) through
// this server instead of spawning a local transport. Fixed probe set only —
// no arbitrary command execution. Bearer-auth, binds loopback by default.

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use colored::Colorize;
use rand::RngCore;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::time::Duration;
use tracing::{info, warn};

const MAX_HEADER_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 64;
const MAX_BODY: u64 = 64 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const SSH_CONNECT_TIMEOUT: &str = "ConnectTimeout=5";

#[derive(Subcommand)]
pub enum ProbeCommands {
    /// Start the probe HTTP server (fixed probe set, Bearer auth)
    Serve {
        /// Port to bind (default: probe.port from config, else 11494)
        #[arg(long)]
        port: Option<u16>,
        /// Bind address (default 127.0.0.1; 0.0.0.0 exposes to the LAN)
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
    },
    /// Run one probe against the probe server and print the JSON response
    Run {
        /// Probe name: tailscale | load | doctor
        #[arg(long)]
        name: String,
        /// Target host for the probe (empty = server-local)
        #[arg(long, default_value = "")]
        host: String,
        /// SSH user for remote targets
        #[arg(long, default_value = "")]
        user: String,
        /// Probe server base URL
        #[arg(long, default_value = "http://127.0.0.1:11494")]
        server: String,
    },
}

pub async fn handle_probe(action: ProbeCommands) -> Result<()> {
    match action {
        ProbeCommands::Serve { port, bind } => serve(port, bind).await,
        ProbeCommands::Run {
            name,
            host,
            user,
            server,
        } => run_probe_client(&name, &host, &user, &server).await,
    }
}

async fn serve(port: Option<u16>, bind: String) -> Result<()> {
    let mut config = crate::config::load_config();
    let port = port.unwrap_or(config.probe.port);
    let (api_key, generated) = ensure_api_key(&mut config)?;
    let addr = format!("{}:{}", bind, port);
    let listener = TcpListener::bind(&addr)
        .with_context(|| format!("failed to bind probe server on {}", addr))?;
    info!(%addr, "probe server listening");
    println!(
        "{} Probe server on {} (probes: tailscale, load, doctor)",
        "🛰".bold(),
        addr.cyan()
    );
    if generated {
        println!("  API key generated and saved to ~/.fusion/config.toml:");
        println!("  {}", api_key.yellow());
    }
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(s) => s,
            Err(e) => {
                warn!(error = %e, "probe server accept failed");
                continue;
            }
        };
        let api_key = api_key.clone();
        std::thread::spawn(move || {
            let peer = stream
                .peer_addr()
                .map(|a| a.to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            let _ = stream.set_read_timeout(Some(PROBE_TIMEOUT));
            let result = handle_connection(&mut stream, &api_key);
            match result {
                Ok(()) => info!(%peer, "probe request served"),
                Err(e) => warn!(%peer, error = %e, "probe request failed"),
            }
        });
    }
    Ok(())
}

fn ensure_api_key(config: &mut crate::config::FusionConfig) -> Result<(String, bool)> {
    if !config.probe.api_key.is_empty() {
        return Ok((config.probe.api_key.clone(), false));
    }
    let key = generate_api_key();
    config.probe.api_key = key.clone();
    crate::config::save_config(config)
        .context("probe.api-key was empty; auto-generation failed to save config")?;
    info!("generated new probe API key and saved to config");
    Ok((key, true))
}

fn generate_api_key() -> String {
    let mut bytes = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn handle_connection(stream: &mut std::net::TcpStream, api_key: &str) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let request_line = read_header_line(&mut reader)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    let mut content_length: u64 = 0;
    let mut authorization = String::new();
    for _ in 0..MAX_HEADERS {
        let line = read_header_line(&mut reader)?;
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        if name == "content-length" {
            content_length = value.parse().unwrap_or(0);
        } else if name == "authorization" {
            authorization = value.to_string();
        }
    }
    if content_length > MAX_BODY {
        write_json_response(stream, 413, &json!({"error": "request body too large"}))?;
        bail!("request body too large");
    }
    let mut body = vec![0u8; content_length as usize];
    let _ = reader.read_exact(&mut body);
    let body: Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&body).unwrap_or(json!({}))
    };

    if method != "POST" {
        write_json_response(
            stream,
            405,
            &json!({"error": "method not allowed, use POST"}),
        )?;
        bail!("method not allowed: {}", method);
    }
    let Some(probe_name) = path.strip_prefix("/api/v1/probe/") else {
        write_json_response(stream, 404, &json!({"error": "unknown path"}))?;
        bail!("unknown path: {}", path);
    };
    if !bearer_matches(&authorization, api_key) {
        warn!("probe request rejected: invalid bearer token");
        write_json_response(
            stream,
            401,
            &json!({"error": "invalid or missing bearer token"}),
        )?;
        bail!("unauthorized probe request");
    }
    let host = body
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let user = body
        .get("user")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let started = std::time::Instant::now();
    let outcome = match probe_name {
        "tailscale" => probe_tailscale(&host, &user),
        "load" => probe_load(&host, &user),
        "doctor" => probe_doctor(&host, &user),
        other => {
            write_json_response(
                stream,
                404,
                &json!({"error": format!("unknown probe '{}', expected tailscale|load|doctor", other)}),
            )?;
            bail!("unknown probe: {}", other);
        }
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;
    match outcome {
        Ok(mut payload) => {
            payload["probe"] = json!(probe_name);
            payload["host"] = json!(host);
            payload["elapsed_ms"] = json!(elapsed_ms);
            write_json_response(stream, 200, &payload)
        }
        Err(e) => write_json_response(
            stream,
            502,
            &json!({
                "probe": probe_name,
                "host": host,
                "elapsed_ms": elapsed_ms,
                "error": e.to_string(),
            }),
        ),
    }
}

fn read_header_line<R: BufRead>(reader: &mut R) -> Result<String> {
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        bail!("client closed connection before request completed");
    }
    if line.len() > MAX_HEADER_LINE {
        bail!("header line too long");
    }
    Ok(line.trim_end().to_string())
}

// Constant-time comparison so request timing does not leak the key prefix.
fn bearer_matches(authorization: &str, api_key: &str) -> bool {
    let Some(token) = authorization.strip_prefix("Bearer ") else {
        return false;
    };
    let token = token.trim();
    if token.len() != api_key.len() || api_key.is_empty() {
        return false;
    }
    token
        .bytes()
        .zip(api_key.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn write_json_response(
    stream: &mut std::net::TcpStream,
    status: u16,
    payload: &Value,
) -> Result<()> {
    let body = serde_json::to_vec(payload)?;
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        502 => "Bad Gateway",
        _ => "Internal Server Error",
    };
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()?;
    Ok(())
}

fn is_local(host: &str) -> bool {
    host.is_empty() || host == "local" || host == "localhost" || host == "127.0.0.1"
}

fn ssh_target(host: &str, user: &str) -> String {
    if user.is_empty() {
        host.to_string()
    } else {
        format!("{}@{}", user, host)
    }
}

fn run_command(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("failed to spawn {}", program))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "{} exited with {}: {}",
            program,
            output.status.code().unwrap_or(-1),
            stderr.trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn probe_tailscale(host: &str, user: &str) -> Result<Value> {
    let output = if is_local(host) {
        run_command("tailscale", &["status", "--json"])?
    } else {
        let target = ssh_target(host, user);
        run_command(
            "ssh",
            &[
                "-o",
                "BatchMode=yes",
                "-o",
                SSH_CONNECT_TIMEOUT,
                &target,
                "tailscale",
                "status",
                "--json",
            ],
        )?
    };
    let raw: Value = serde_json::from_str(output.trim())
        .map_err(|e| anyhow!("tailscale output is not valid JSON: {}", e))?;
    let self_online = raw
        .get("Self")
        .and_then(|s| s.get("Online"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut peers = Vec::new();
    if let Some(map) = raw.get("Peer").and_then(|p| p.as_object()) {
        for peer in map.values() {
            peers.push(json!({
                "hostname": peer.get("HostName").and_then(|v| v.as_str()).unwrap_or(""),
                "online": peer.get("Online").and_then(|v| v.as_bool()).unwrap_or(false),
                "relay": peer.get("Relay").and_then(|v| v.as_str()).unwrap_or(""),
                "cur_addr": peer.get("CurAddr").and_then(|v| v.as_str()).unwrap_or(""),
            }));
        }
    }
    let online_peers = peers.iter().filter(|p| p["online"] == json!(true)).count();
    Ok(json!({
        "self_online": self_online,
        "peers_total": peers.len(),
        "peers_online": online_peers,
        // relay present on any offline peer means traffic is DERP-relayed, not P2P
        "any_relay": peers.iter().any(|p| p["relay"] != json!("")),
        "peers": peers,
    }))
}

fn probe_load(host: &str, user: &str) -> Result<Value> {
    if is_local(host) {
        return probe_load_local();
    }
    let target = ssh_target(host, user);
    let uptime = run_command(
        "ssh",
        &[
            "-o",
            "BatchMode=yes",
            "-o",
            SSH_CONNECT_TIMEOUT,
            &target,
            "uptime",
        ],
    )?;
    let loadavg = parse_uptime_loadavg(&uptime)
        .ok_or_else(|| anyhow!("could not parse load averages from uptime output"))?;
    Ok(json!({
        "loadavg_1m": loadavg.0,
        "loadavg_5m": loadavg.1,
        "loadavg_15m": loadavg.2,
        "uptime_line": uptime.trim(),
    }))
}

fn probe_load_local() -> Result<Value> {
    let loadavg =
        read_local_loadavg().ok_or_else(|| anyhow!("could not read local load average"))?;
    let mem = read_local_mem_free_pct();
    Ok(json!({
        "loadavg_1m": loadavg.0,
        "loadavg_5m": loadavg.1,
        "loadavg_15m": loadavg.2,
        "mem_free_pct": mem,
        "os": std::env::consts::OS,
    }))
}

fn read_local_loadavg() -> Option<(f64, f64, f64)> {
    if let Ok(text) = std::fs::read_to_string("/proc/loadavg") {
        let mut it = text.split_whitespace();
        let a = it.next()?.parse().ok()?;
        let b = it.next()?.parse().ok()?;
        let c = it.next()?.parse().ok()?;
        return Some((a, b, c));
    }
    // macOS: sysctl -n vm.loadavg prints "{ 1.23 2.34 3.45 }"
    let text = run_command("sysctl", &["-n", "vm.loadavg"]).ok()?;
    let nums: Vec<f64> = text
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() >= 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

fn read_local_mem_free_pct() -> Option<u8> {
    // Linux: /proc/meminfo gives MemTotal + MemAvailable in kB.
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        let get = |key: &str| -> Option<u64> {
            text.lines().find_map(|l| {
                let (name, rest) = l.split_once(':')?;
                name.trim().eq_ignore_ascii_case(key).then(|| {
                    rest.split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                })?
            })
        };
        let total = get("MemTotal")?;
        let available = get("MemAvailable").or_else(|| get("MemFree"))?;
        if total > 0 {
            return Some(
                ((total - available) as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as u8,
            );
        }
        return None;
    }
    // macOS: memory_pressure prints "System-wide memory free percentage: 55%"
    let output = run_command("memory_pressure", &[]).ok()?;
    crate::utils::hwprobe::parse_free_memory_pct(&output)
}

// Handles both `load average: 0.10, 0.15, 0.09` (Linux) and
// `load averages: 0.10 0.15 0.09` (macOS) formats.
fn parse_uptime_loadavg(uptime: &str) -> Option<(f64, f64, f64)> {
    let idx = uptime
        .find("load average")
        .or_else(|| uptime.find("load averages"))?;
    let tail = &uptime[idx..];
    let nums: Vec<f64> = tail
        .split(|c: char| c == ',' || c == ':' || c.is_whitespace())
        .filter(|s| s.contains('.'))
        .filter_map(|s| s.parse().ok())
        .collect();
    if nums.len() >= 3 {
        Some((nums[0], nums[1], nums[2]))
    } else {
        None
    }
}

fn probe_doctor(host: &str, _user: &str) -> Result<Value> {
    if !is_local(host) {
        bail!(
            "doctor probe runs only on the server host (remote target '{}' would need a fusion binary there)",
            host
        );
    }
    let exe = std::env::current_exe().context("cannot locate fusion binary")?;
    let output = Command::new(exe)
        .args(["doctor", "--json"])
        .output()
        .context("failed to run fusion doctor --json")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| anyhow!("doctor --json output is not valid JSON: {}", e))?;
    Ok(json!({
        "exit_code": output.status.code().unwrap_or(-1),
        "doctor": parsed,
    }))
}

async fn run_probe_client(name: &str, host: &str, user: &str, server: &str) -> Result<()> {
    if !matches!(name, "tailscale" | "load" | "doctor") {
        bail!("unknown probe '{}', expected tailscale|load|doctor", name);
    }
    let config = crate::config::load_config();
    if config.probe.api_key.is_empty() {
        bail!(
            "probe.api-key is empty in ~/.fusion/config.toml; start `fusion probe serve` once to generate it"
        );
    }
    // no_proxy: the probe server is a direct LAN/loopback connection; going
    // through a system proxy breaks reachability (empty 502 from the proxy).
    let client = reqwest::Client::builder().no_proxy().build()?;
    let url = format!("{}/api/v1/probe/{}", server.trim_end_matches('/'), name);
    let resp = client
        .post(&url)
        .timeout(PROBE_TIMEOUT + Duration::from_secs(5))
        .bearer_auth(&config.probe.api_key)
        .json(&json!({"host": host, "user": user}))
        .send()
        .await
        .with_context(|| format!("request to {} failed", url))?;
    let status = resp.status();
    let payload: Value = resp.json().await.unwrap_or(Value::Null);
    println!("{}", serde_json::to_string_pretty(&payload)?);
    if !status.is_success() {
        bail!("probe server returned {}", status);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_matches_accepts_correct_key() {
        assert!(bearer_matches("Bearer secret-key", "secret-key"));
    }

    #[test]
    fn bearer_matches_rejects_wrong_or_malformed() {
        assert!(!bearer_matches("Bearer wrong-key", "secret-key"));
        assert!(!bearer_matches("secret-key", "secret-key"));
        assert!(!bearer_matches("Bearer ", "secret-key"));
        assert!(!bearer_matches("Bearer secret-key", ""));
    }

    #[test]
    fn parse_uptime_loadavg_linux_format() {
        let out = " 14:00  up 3 days,  1:02,  2 users,  load average: 0.10, 0.15, 0.09";
        let (a, b, c) = parse_uptime_loadavg(out).unwrap();
        assert_eq!((a, b, c), (0.10, 0.15, 0.09));
    }

    #[test]
    fn parse_uptime_loadavg_macos_format() {
        let out = "14:00  up 3 days,  1:02,  2 users, load averages: 1.23 2.34 3.45";
        let (a, b, c) = parse_uptime_loadavg(out).unwrap();
        assert_eq!((a, b, c), (1.23, 2.34, 3.45));
    }

    #[test]
    fn parse_uptime_loadavg_garbage_returns_none() {
        assert!(parse_uptime_loadavg("no numbers here").is_none());
    }

    #[test]
    fn generate_api_key_is_hex_and_unique() {
        let a = generate_api_key();
        let b = generate_api_key();
        assert_eq!(a.len(), 48);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn probe_doctor_rejects_remote_host() {
        assert!(probe_doctor("10.0.0.5", "admin").is_err());
    }

    // Live HTTP round-trip: server on an ephemeral port, wrong key -> 401,
    // correct key + unknown probe -> 404. Tailscale/load results depend on
    // the host binary set, so only auth and routing are asserted here.
    #[tokio::test]
    async fn server_auth_and_routing_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = "test-key-123".to_string();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let key = key.clone();
                let _ = handle_connection(&mut stream, &key);
            }
        });
        // no_proxy: reqwest 0.12 picks up the macOS system proxy by default,
        // which answers loopback test requests with an empty 502.
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let base = format!("http://{}", addr);

        let resp = client
            .post(format!("{}/api/v1/probe/load", base))
            .bearer_auth("bad-key")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        let status = resp.status();
        assert_eq!(status.as_u16(), 401);

        let resp = client
            .post(format!("{}/api/v1/probe/nope", base))
            .bearer_auth("test-key-123")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 404);

        let resp = client
            .get(format!("{}/api/v1/probe/load", base))
            .bearer_auth("test-key-123")
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 405);
    }
}
