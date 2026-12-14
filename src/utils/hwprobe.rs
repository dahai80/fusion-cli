// Apple Silicon hardware probe (v0.5.0 plan P0, ~/fusion/architecture/fusion-cli-up-doctor-bench-plan-1208.md).
// Pure parse functions + thin command runners so every check is fixture-testable.
// macOS-specific probes degrade to Unsupported on other platforms (CI is ubuntu).

use serde::Serialize;
use std::net::TcpListener;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProbeKind {
    Ok,
    Warn,
    #[allow(dead_code)]
    Fail,
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub kind: ProbeKind,
    pub detail: String,
}

impl Check {
    pub fn new(name: &str, kind: ProbeKind, detail: impl Into<String>) -> Self {
        Self {
            name: name.to_string(),
            kind,
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PowerState {
    pub on_battery: bool,
    pub ac_connected: bool,
}

// Memory budget recommendation. Tiers bound inference-side memory so a
// mis-set limit can never wedge the whole UMA machine (doctor --fix writes
// the tier + limit; CLI never writes iogpu.wired_limit_mb — root-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Tier {
    Safe,
    Balanced,
    Aggressive,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Tier::Safe => "safe",
            Tier::Balanced => "balanced",
            Tier::Aggressive => "aggressive",
        }
    }
}

// Unified-memory watermark tiers (factory-archi contract): yellow when free
// memory drops below 20% (no NEW lease grants), red below 12% (revoke running
// leases). Deterministic, no I/O — thresholds fixed by the factory contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watermark {
    Green,
    Yellow,
    Red,
}

impl Watermark {
    pub fn label(self) -> &'static str {
        match self {
            Watermark::Green => "green",
            Watermark::Yellow => "yellow",
            Watermark::Red => "red",
        }
    }
}

pub fn watermark_tier(free_pct: u8) -> Watermark {
    if free_pct < 12 {
        Watermark::Red
    } else if free_pct < 20 {
        Watermark::Yellow
    } else {
        Watermark::Green
    }
}

// Recommend a tier from total RAM. <32GB: safe (leave headroom for macOS +
// display); 32-63: balanced; >=64: aggressive. Deterministic, no I/O.
pub fn recommend_tier(total_ram_gb: u64) -> Tier {
    if total_ram_gb < 32 {
        Tier::Safe
    } else if total_ram_gb < 64 {
        Tier::Balanced
    } else {
        Tier::Aggressive
    }
}

// Inference-side memory limit per tier, as a fraction of total RAM. Kept
// conservative: inference must coexist with gateway, trainer lease and macOS.
pub fn recommended_memory_limit_gb(total_ram_gb: u64, tier: Tier) -> u64 {
    let pct = match tier {
        Tier::Safe => 50,
        Tier::Balanced => 60,
        Tier::Aggressive => 70,
    };
    (total_ram_gb * pct / 100).max(4)
}

// Wired-limit safety check: system default (0 = unset, ~75%) is fine; an
// explicit value above 85% of RAM risks system-wide pressure. Read-only.
pub fn check_wired_limit(wired_limit_mb: u64, total_ram_gb: u64) -> ProbeKind {
    if wired_limit_mb == 0 {
        return ProbeKind::Ok;
    }
    let limit_gb = wired_limit_mb / 1024;
    if limit_gb * 100 > total_ram_gb * 85 {
        ProbeKind::Warn
    } else {
        ProbeKind::Ok
    }
}

// ---- Pure parsers (fixture-driven tests below) ----

// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
pub fn parse_sysctl_brand(output: &str) -> Option<String> {
    let line = output.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_string())
    }
}

// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
pub fn parse_sysctl_u32(output: &str) -> Option<u32> {
    output.trim().parse().ok()
}

// `memory_pressure` trailing line: "System-wide memory free percentage: 55%".
// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
pub fn parse_free_memory_pct(output: &str) -> Option<u8> {
    for line in output.lines() {
        if let Some(idx) = line.find("free percentage:") {
            let tail = line[idx + "free percentage:".len()..].trim();
            let num: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            return num.parse().ok();
        }
    }
    None
}

// `df -k <path>` POSIX output: header + "filesystem 1024-blocks used avail capacity mounted".
pub fn parse_df_avail_gb(output: &str) -> Option<u64> {
    output
        .lines()
        .rev()
        .find(|l| !l.starts_with("Filesystem"))
        .and_then(|line| {
            line.split_whitespace()
                .nth(3) // avail column, KB blocks
                .and_then(|v| v.parse::<u64>().ok())
        })
        .map(|kb| kb / 1024 / 1024)
}

// `pmset -g batt`: "Now drawing from 'AC Power'" vs "'Battery Power'".
// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
pub fn parse_pmset_batt(output: &str) -> Option<PowerState> {
    let on_battery = output.contains("Battery Power");
    let ac = output.contains("AC Power");
    if !on_battery && !ac {
        return None;
    }
    Some(PowerState {
        on_battery,
        ac_connected: ac,
    })
}

// `pmset -g therm`: any "<X>_Limit = N" line below 100 means throttling.
// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
pub fn parse_thermal_throttled(output: &str) -> Option<bool> {
    let mut seen = false;
    for line in output.lines() {
        if !line.contains("_Limit") {
            continue;
        }
        if let Some(val) = line
            .split('=')
            .nth(1)
            .and_then(|v| v.trim().parse::<u32>().ok())
        {
            seen = true;
            if val < 100 {
                return Some(true);
            }
        }
    }
    if seen { Some(false) } else { None }
}

// `lsof -ti :PORT` output: one PID per line.
pub fn parse_lsof_pids(output: &str) -> Vec<String> {
    output
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()))
        .map(|s| s.to_string())
        .collect()
}

// ---- Command runners (macOS; Unsupported elsewhere) ----

// Platform-neutral parser; only the macOS-gated runner consumes it —
// on Linux the whole chain is cfg-ed out and this is dead code by design.
#[allow(dead_code)]
fn parse_gpu_cores(output: &str) -> Option<u32> {
    output
        .lines()
        .find(|l| l.contains("Total Number of Cores"))
        .and_then(|l| l.rsplit(':').next())
        .and_then(|v| v.trim().parse::<u32>().ok())
}

#[cfg(target_os = "macos")]
pub fn probe_gpu_cores() -> Option<u32> {
    let out = std::process::Command::new("system_profiler")
        .args(["SPDisplaysDataType"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    parse_gpu_cores(&s)
}

#[cfg(not(target_os = "macos"))]
pub fn probe_gpu_cores() -> Option<u32> {
    None
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(target_os = "macos")]
pub fn probe_chip() -> Check {
    match (
        run("sysctl", &["-n", "machdep.cpu.brand_string"]).and_then(|s| parse_sysctl_brand(&s)),
        run("sysctl", &["-n", "hw.ncpu"]).and_then(|s| parse_sysctl_u32(&s)),
    ) {
        (Some(brand), Some(cores)) => Check::new(
            "chip",
            ProbeKind::Ok,
            format!("{} ({} cores)", brand, cores),
        ),
        _ => Check::new("chip", ProbeKind::Unsupported, "sysctl unavailable"),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn probe_chip() -> Check {
    Check::new("chip", ProbeKind::Unsupported, "not macOS")
}

#[cfg(target_os = "macos")]
pub fn probe_total_ram_gb() -> Option<u64> {
    run("sysctl", &["-n", "hw.memsize"])
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|bytes| bytes / 1024 / 1024 / 1024)
}

#[cfg(not(target_os = "macos"))]
pub fn probe_total_ram_gb() -> Option<u64> {
    None
}

#[cfg(target_os = "macos")]
pub fn probe_wired_limit_mb() -> Option<u64> {
    run("sysctl", &["-n", "iogpu.wired_limit_mb"])
        .and_then(|s| parse_sysctl_u32(&s))
        .map(|v| v as u64)
}

#[cfg(not(target_os = "macos"))]
pub fn probe_wired_limit_mb() -> Option<u64> {
    None
}

// Free+purgeable percentage from memory_pressure; None = could not measure.
#[cfg(target_os = "macos")]
pub fn probe_free_memory_pct() -> Option<u8> {
    run("memory_pressure", &["-Q"]).and_then(|s| parse_free_memory_pct(&s))
}

#[cfg(not(target_os = "macos"))]
pub fn probe_free_memory_pct() -> Option<u8> {
    None
}

pub fn probe_disk_free_gb(path: &std::path::Path) -> Option<u64> {
    run("df", &["-k", &path.to_string_lossy()]).and_then(|s| parse_df_avail_gb(&s))
}

#[cfg(target_os = "macos")]
pub fn probe_power() -> Option<PowerState> {
    run("pmset", &["-g", "batt"]).and_then(|s| parse_pmset_batt(&s))
}

#[cfg(not(target_os = "macos"))]
pub fn probe_power() -> Option<PowerState> {
    None
}

#[cfg(target_os = "macos")]
pub fn probe_thermal_throttled() -> Option<bool> {
    run("pmset", &["-g", "therm"]).and_then(|s| parse_thermal_throttled(&s))
}

#[cfg(not(target_os = "macos"))]
pub fn probe_thermal_throttled() -> Option<bool> {
    None
}

// Port occupancy: bind-probe first (cheap, no lsof); only on bind failure
// resolve the holder PID via lsof. Ok = port free, Fail + PID = foreign holder.
pub fn check_port_holder(port: u16) -> Check {
    let name = format!("port {}", port);
    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Check::new(&name, ProbeKind::Ok, "free"),
        Err(_) => {
            let pids = run("lsof", &["-ti", &port.to_string()])
                .map(|s| parse_lsof_pids(&s))
                .unwrap_or_default();
            if pids.is_empty() {
                Check::new(&name, ProbeKind::Fail, "in use (holder PID unknown)")
            } else {
                Check::new(
                    &name,
                    ProbeKind::Fail,
                    format!("in use by PID {}", pids.join(", ")),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watermark_tier_boundaries() {
        assert_eq!(watermark_tier(11), Watermark::Red);
        assert_eq!(watermark_tier(12), Watermark::Yellow);
        assert_eq!(watermark_tier(19), Watermark::Yellow);
        assert_eq!(watermark_tier(20), Watermark::Green);
        assert_eq!(Watermark::Red.label(), "red");
    }

    #[test]
    fn brand_and_u32_parse() {
        assert_eq!(
            parse_sysctl_brand("Apple M4 Max\n"),
            Some("Apple M4 Max".to_string())
        );
        assert_eq!(parse_sysctl_brand(""), None);
        assert_eq!(parse_sysctl_u32("16\n"), Some(16));
        assert_eq!(parse_sysctl_u32("x"), None);
    }

    #[test]
    fn free_memory_pct_parses() {
        let out = "The system has 2147483648 bytes.\nSystem-wide memory free percentage: 55%\n";
        assert_eq!(parse_free_memory_pct(out), Some(55));
        assert_eq!(parse_free_memory_pct("no match"), None);
    }

    #[test]
    fn df_avail_parses_kb_blocks() {
        let out = "Filesystem 1024-blocks Used Avail Capacity Mounted on\n/dev/disk3s1 1984741380 1845234000 412537380 82% /\n";
        assert_eq!(parse_df_avail_gb(out), Some(393));
        assert_eq!(parse_df_avail_gb("Filesystem only"), None);
    }

    #[test]
    fn pmset_batt_distinguishes_power_source() {
        let ac = "Now drawing from 'AC Power'\n -InternalBattery-0 100%\n";
        let p = parse_pmset_batt(ac).unwrap();
        assert!(p.ac_connected && !p.on_battery);
        let bat = "Now drawing from 'Battery Power'\n -InternalBattery-0 55%\n";
        let p = parse_pmset_batt(bat).unwrap();
        assert!(p.on_battery && !p.ac_connected);
        assert_eq!(parse_pmset_batt("garbage"), None);
    }

    #[test]
    fn thermal_flags_any_limit_below_100() {
        let ok = "CPU_Scheduler_Limit = 100\nCPU_Available_CPUs = 12\n";
        assert_eq!(parse_thermal_throttled(ok), Some(false));
        let hot = "CPU_Scheduler_Limit = 87\n";
        assert_eq!(parse_thermal_throttled(hot), Some(true));
        assert_eq!(parse_thermal_throttled("no limits"), None);
    }

    #[test]
    fn lsof_pids_filters_non_numeric() {
        let out = "1234\n5678\n\nfusion\n";
        assert_eq!(
            parse_lsof_pids(out),
            vec!["1234".to_string(), "5678".to_string()]
        );
    }

    #[test]
    fn tier_recommends_by_ram() {
        assert_eq!(recommend_tier(16), Tier::Safe);
        assert_eq!(recommend_tier(48), Tier::Balanced);
        assert_eq!(recommend_tier(128), Tier::Aggressive);
    }

    #[test]
    fn memory_limit_by_tier_fraction() {
        assert_eq!(recommended_memory_limit_gb(128, Tier::Aggressive), 89);
        assert_eq!(recommended_memory_limit_gb(128, Tier::Safe), 64);
        assert_eq!(recommended_memory_limit_gb(16, Tier::Safe), 8);
        assert_eq!(recommended_memory_limit_gb(0, Tier::Safe), 4);
    }

    #[test]
    fn wired_limit_flags_only_over_85pct() {
        assert_eq!(check_wired_limit(0, 128), ProbeKind::Ok); // system default
        assert_eq!(check_wired_limit(90 * 1024, 128), ProbeKind::Ok); // 70%
        assert_eq!(check_wired_limit(110 * 1024, 128), ProbeKind::Warn); // 86%
    }

    #[test]
    fn check_port_holder_reports_free_or_pid() {
        // Bind an ephemeral port, then probe it — must report the holder.
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        let c = check_port_holder(port);
        assert_eq!(c.kind, ProbeKind::Fail);
        assert!(c.detail.contains("in use"), "detail: {}", c.detail);
        // Free ephemeral port: bind succeeds (OS assigns ports above ip_local_port_range
        // rarely colliding in CI; retry-safe because listener above is still bound).
        drop(l);
        let c2 = check_port_holder(port);
        assert_eq!(c2.kind, ProbeKind::Ok);
    }
}
