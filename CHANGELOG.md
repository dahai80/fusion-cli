---
doc_id: fusion-cli/changelog
product: fusion-cli
class: core
entry: service
doc_type: changelog
title: { zh: "更新日志", en: "Changelog" }
audience: engineer
status: draft
version: 0.5.5
updated: 2026-12-30
owner: "@dahai"
source_of_truth:
  - CHANGELOG.md
---

# Changelog

All notable changes to **fusion-cli** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.5] - 2026-12-30
### Added
- `fusion probe serve` / `fusion probe run` (issue #66 / GAP-001): remote probe execution over HTTP so thin clients without an `ssh` binary (HarmonyOS) can run/collect probes — a fixed set of `tailscale` (P2P vs DERP relay state), `load` (loadavg + memory snapshot, local or remote via ssh from the server host) and `doctor` (server-local `fusion doctor --json`) probes, returned as structured JSON from `POST /api/v1/probe/<name>`. Bearer auth against `probe.api-key` (auto-generated into `~/.fusion/config.toml` on first serve), loopback bind by default (`--bind 0.0.0.0` to expose to the LAN), no arbitrary command execution. Probe client uses a no-proxy HTTP client (system proxies answer loopback with empty 502s). Port 11494 registered in `architecture/port-registry.yaml`

### Fixed
- CI: pin `Test` and the release-build matrix's darwin job to `macos-15` — the `macos-latest` label queue preempted/cancelled long jobs repeatedly (3 consecutive Test cancellations on PR #67)
- `deny.toml`: ignore RUSTSEC-2026-0733 (eventsource-stream panics on a UTF-8 BOM-prefixed stream; no patched release yet, `patched = []`; upstream issue jpopesculian/eventsource-stream#15). Crash-only, not memory unsafety; remove the ignore when a patched 0.2.x publishes

## [0.5.4] - 2026-12-19
### Added
- Hub catalog default model resolution (issue #60, fusion-models-hub#113): when no model is explicitly specified (`-m`/`--model`), inference commands (`chat`/`run`/`code`/`agent`) now query `{modelhub.base_url}/api/v1/catalog` and select the entry marked `default: true`; explicit user-specified model remains authoritative; falls back to previous behavior (empty string / config default) when the Hub is unreachable
- PyPI distribution via maturin (`pip install fusion-cli-dahai`): `pyproject.toml` with bin bindings packages the `fusion` binary as platform wheels (version sourced dynamically from Cargo.toml); `release-pypi.yml` builds darwin-arm64 + linux-x86_64 wheels + sdist and publishes through PyPI Trusted Publishing on stable releases (`fusion-cli` and `fusion` are taken on PyPI, hence the `fusion-cli-dahai` distribution name)
- Homebrew distribution (`brew install dahai80/tap/fusion-cli-dahai`): binary-only formula template `packaging/homebrew/fusion-cli.rb` + `release-homebrew.yml` which computes release-tarball sha256s, renders the formula, and pushes it to the `dahai80/homebrew-tap` tap on stable releases

## [0.5.3] - 2026-12-14
### Added
- Factory probes in `fusion doctor` (issue #51): memory watermark tier report (green ≥20% / yellow <20% / red <12% free, per the factory-archi.md unified-memory contract; red counts as a hard failure with non-zero exit) and a lease-authority probe against the supervisor `lease.state` RPC — honestly classifies daemon-down / method-not-found (upstream contract pending in fusion-supervisor) / probe failure
- `fusion bench load <model>`: concurrency load generator (N concurrent clients, sequential requests per worker) producing a JSON artifact with bench_gate-consumable keys (`completion_tokens_per_sec`, `cache_hit_ratio`, `p50/p95/p99_latency_ms`, `failed_requests`); load calls deliberately bypass the backpressure gate so admission control does not skew percentiles
- `fusion justfile-sync [--check]`: syncs the workspace justfile (shipped in-repo at `fusion-cli/justfile` since the workspace root is not a git repo) out to the workspace root; `--check` exits 1 on drift or missing copy
- `.github/ISSUE_TEMPLATE/factory-ready.md`: PR-gate factory checklist template (tests green, port-registry check, docs updated, no secrets, contracts intact, CI all-pass with no cancelled-then-ignored jobs)

## [0.5.2] - 2026-12-09
### Added
- `fusion doctor --fix --yes`: skip the interactive confirm for non-TTY/automation runs (config backup still written first; discovered live when `--fix` failed with "not a terminal" over SSH)

## [0.5.1] - 2026-12-08
### Added
- `fusion up --slim` / `--with-trainer` now work end-to-end via the per-service supervisor RPC landed in fusion-supervisor#195 (`up` with a `service` param → probe-first, idempotent `up_one`): `--slim` starts `fusion-mlx` only; `--with-trainer` runs the full fleet then starts `fusion-trainer-bridge`, gated on AC power when `trainer.require-ac-power=true` (default, per the fusion-trainer#168 recommendation)

### Changed
- `bench suite --publish` now speaks the fusion-bench#144 contract (verified live against the leaderboard): contract payload (chip_name, memory_gb, gpu_cores, model_name, quantization, context_length, submission_group, client-computed `owner_hash` = sha256("fusion-cli-bench-v1:" + chip|ram|os)[:16], tg_tps, benchmark_type, detail.power_state) instead of raw artifact upload; User-Agent header added (Cloudflare bot rules reject UA-less requests with 403/1010); `201` prints the leaderboard URL + markdown snippet, `409` dedup hit prints the existing entry URL, `400` surfaces the server's `detail` reason. GPU core count probed via `system_profiler` (0 when unavailable); missing RAM probe fails publish instead of fabricating data. Suite gains `--context-length` (default 4096) reported to the leaderboard

## [0.4.8] - 2026-11-16
### Changed
- CI retrofit per the fusion#2 checklist (closes #36): `concurrency` groups with `cancel-in-progress` on `ci.yml` + `docs.yml` (superseded runs on the same ref cancel instead of piling up), and the cargo-deny binary is now cached in the deny job (source install dominated that job). Assessed and skipped: test sharding (~40s suite) and a nightly tiered gate (~5-6 parallel job-minutes total, no slow tail).

## [0.5.0] - 2026-12-08
### Added
- Hardware probe module `utils/hwprobe.rs` (plan: `~/fusion/architecture/fusion-cli-up-doctor-bench-plan-1208.md`): Apple Silicon checks (chip, total RAM, wired limit, memory pressure, disk free, power, thermal, port holder with PID) as pure fixture-tested parsers + thin runners; non-macOS degrades to Unsupported. Tier recommendation (safe/balanced/aggressive by RAM) drives the inference memory budget
- Config schema 0.5.0: new `[hardware]` (doctor --fix snapshot) and `[trainer]` (daemon_enabled, max_lease_gb, require_ac_power, flywheel_dir) sections; `[mlx].memory-limit-gb` and `[bench].default-suite`/`publish-url` extensions. Lossless migration from 0.4.2 via serde defaults — no keys dropped, no silent resets
- `fusion doctor` Hardware Baseline section (WARN-only, never blocks) + `--fix` (interactive confirm, writes hardware snapshot and fills `mlx.memory-limit-gb` only when unset; backs up config.toml first) + `--json` fast path (hardware-only structured report, zero service probes)
- `fusion up` / `fusion down`: user-facing facade over fusion-supervisor UDS (plan decision D1 — supervisor remains the sole orchestrator). Pre-flight (config validity, port holders, memory budget warning, <200ms), daemon-alive ping with bounded retry, ordered bring-up via supervisor, status panel (entrypoint/direct/memory budget/tier), `-d` daemon mode; foreground mode waits on Ctrl-C then tears down. `--slim`/`--with-trainer` fail visibly pending fusion-supervisor#195 (per-service start)
- `fusion bench suite <model> [--suite quick|full|quant-matrix] [--publish]`: warmup ×1 (unscored) + measured ×3 with median reporting, anonymized hardware fingerprint (no hostname/username/paths), JSON artifact at `~/.fusion/bench/<ts>.json` (schema v1), `--publish` opt-in POST to `bench.publish-url` (clear error when unset). `quant-matrix` fails visibly pending the quant-listing/ppl contract (fusion-mlx#1914)

### Fixed
- `service/sv.rs`: `up`/`down` UDS read timeout 5s → 120s — the daemon serially starts all managed services and cold starts exceeded 5s, surfacing as `os error 35` (EAGAIN); confirmed live on a real stack, `fusion net up` was affected too

### Tests
- 21 new tests (probe parsers, tier/limit math, port holder, preflight matrix, memory budget, fix-changes decision matrix, suite normalization/median/fingerprint anonymization/artifact schema) — 183 total

## [0.4.9] - 2026-11-26
### Added
- Standalone install path so the `fusion` binary no longer depends on the FusionMLX desktop app's CLI shim (closes #40; upstream breakage: dahai80/fusion-mlx#1733):
  - `install.sh`: downloads a release tarball from GitHub Releases and installs to a durable path (`~/.fusion/bin` by default; `FUSION_INSTALL_DIR` / `FUSION_INSTALL_VERSION` env overrides). No third-party mirror proxying (supply-chain decision); api.github.com source-tarball fallback. The app shim remains a fallback only
  - `src/utils/install.rs`: `InstallKind` path classifier — `/Volumes/`, `.app/Contents/`, temp dirs, and cargo `target/` are ephemeral; `/usr/local/`, `/opt/`, `/usr/bin/`, `/Users/`, `/home/` are durable; unresolvable paths degrade to ephemeral (fail visible)
  - `fusion version`: reports `install: <path> (durable|ephemeral)`; JSON mode gains `install_kind` / `install_path`; ephemeral runs print a warning + the standalone-install one-liner
  - `fusion doctor`: new "Install Durability" section flagging ephemeral installs with remediation
- README/README_CN: standalone install presented as the primary path, app shim documented as fallback

### Fixed
- Dependency policy: `url` bumped to 2.5.9 (RUSTSEC-2026-0592, stack overflow in `Url::origin()` on nested `blob:` URLs); chrono unmaintained advisory (RUSTSEC-2026-0543, non-CVE, no patched version) accepted with reason in `deny.toml`, same precedent as paste/number_prefix

### Tests
- 6 unit tests for path classification (dmg/bundle, temp/target, empty, durable prefixes, app-shim through public bin) — 162 total

## [0.4.7] - 2026-11-07
### Added
- Onboarded to the fusion docs-system v1.1 contract (class=core, entry=service): six Tier docs under `docs/` (product-page, get-started, api-reference, config-reference, architecture, troubleshooting; bilingual, command/config verified against source), 12-key frontmatter on repo-root + ops docs, hardened stdlib validator at `ci/validate_docs.py`, and `.github/workflows/docs.yml` gating markdown PRs (43 baseline errors down to 0)
- AGENTS.md reverted to local-only (gitignored) per workspace policy

## [0.4.6] - 2026-11-05
### Added
- `fusion install <id>` on-demand module install from the gateway catalog (closes #32):
  - Fetches the entry from `GET /v1/catalog` (client-key candidate chain with 401 fallthrough; bundled catalog snapshot fallback for offline/gateway-down), routes ai-* ids to `~/fusion/business/` and everything else to `~/fusion/`
  - Idempotent: re-install with the same repo origin is a safe no-op; a foreign origin or non-clone directory is a hard error
  - Git clone with automatic https→ssh fallback for networks that block HTTPS to github.com; partial clones are cleaned up on failure
  - `--with-deps` runs the language-appropriate bootstrap: pyproject.toml → workspace venv (created on a clean machine) + fusion-core provisioning + `pip install -e` via the aliyun mirror (respects `PIP_INDEX_URL`); Cargo.toml → `cargo build --release`; package.json → `bun install` (npm fallback)
- `fusion list`: catalog view with installed state (workspace scan) and running state (supervisor status, best-effort); `--format=json` supported
- 10 new unit tests (routing, catalog snapshot, URL normalization/ssh conversion, origin detection, JSON purity) — 157 total

## [0.4.5] - 2026-10-30
### Added
- `fusion doctor` one-shot environment health check (closes #30, config governance Phase 3.2):
  - Workspace governance: invokes `scripts/check-ports.py` + `scripts/check-env.py` (aggregated, not reimplemented — run concurrently, drift FAIL entries surfaced verbatim; check-env verdict includes legacy-key grace countdown, e.g. `legacy warns: N (escalate to error on 2027-01-01)`)
  - Gateway connectivity + client key validity probe (`GET /v1/models`); 401 names the key provenance and remediation (`FUSION_CLIENT_KEY` from gateway admin API); connection refused prints an explicit "gateway not running" hint
  - Client key resolution chain: `FUSION_CLIENT_KEY` env → fusion-core `client_key()` (single-point Python resolver, venv python preferred) → `config mlx.api_key`
  - Profile precheck: reports active `FUSION_PROFILE` (default `dev`, lenient); `fusion doctor --prod` fails fast (non-zero exit) when required keys are missing
  - New flags: `--root <PATH>` (workspace root, default `~/fusion`, env `FUSION_WORKSPACE_ROOT`) and `--prod`
  - Doctor now exits non-zero on hard failures (gateway down / key rejected / port-registry conflicts); check-env repo-hygiene debt stays informational (owned by CI)
- 8 unit tests for the doctor governance helpers (147 total)

### Fixed
- Local environment: stale `fg-admin-key` (rejected by gateway, HTTP 401) replaced with the gateway-issued admin key in `~/.fusion/config.toml` and `~/.zshrc`

## [0.4.4] - 2026-10-26

Documentation-only patch. No code change; config schema unchanged →
`CURRENT_CONFIG_VERSION` stays `0.4.2` (no migration triggered).

### Documentation

- CLAUDE.md: add test-count regeneration hint next to the `cargo test`
  command (closes #28 — requirement 2 of #26 dropped in #27)

## [0.4.3] - 2026-10-26

Stable promotion of the `v0.4.3-beta.1` RC. First stable release on the
single-machine scope. Config schema unchanged → `CURRENT_CONFIG_VERSION`
stays `0.4.2` (no migration triggered).

### Changed

- **Single-machine scope** (#25): removed `fusion sync` and `fusion cluster`
  commands and the `service/multinode.rs` client. `MultinodeConfig` remains
  in config parsing for backward compatibility only. Multi-node sync now
  happens out-of-band via fusion-multi-node's own tooling, not this CLI.
- README / README_CN version badges resynced (were stale at 0.3.5).

### Documentation

- CLAUDE.md refreshed for post-#25 reality: subcommand inventory, audit
  chain flock constraint, ops & release section.

## [0.4.3-beta.1] - 2026-09-02

First release candidate on the `beta` channel (see
`docs/RELEASE_STRATEGY.md`). Pre-release — opt-in early adopters only; not
for production until promoted to stable `v0.4.3`.

This RC carries no schema or behavior change over v0.4.2. It exists to
validate the beta release pipeline end-to-end (tag `v*-beta.*` → gate →
cross-build → GitHub prerelease) and to exercise the promotion path before
cutting stable. Config schema unchanged → `CURRENT_CONFIG_VERSION` stays
`0.4.2` (no migration triggered).

### Closed
- **#18 (kb real vectorization)**: the `fusion kb ingest` → fusion-rag
  routing was already shipped (offline-graceful fallback to local staging
  when fusion-rag is not running). Issue tracked open after delivery; now
  closed by this RC. No code change needed.

### Notes
- Single-tenant/single-node enterprise deployment remains production-ready
  at stable **v0.4.2**. Use this beta only if you want to preview the
  release pipeline.
- Upstream blockers still open: fusion-mlx#754 (server HA), fusion-gateway#150
  (multi-tenant isolation) — out of this repo's scope.

## [0.4.2] - 2026-09-02

Audit hash-chain hardening — fixes 2 real defects found during the v0.4.1
load-test / DR drill (`跑实测`). 143 → 144 tests (+1 concurrency regression
test). All gates green (fmt/test/clippy/deny).

### Fixed — Audit Integrity
- **Concurrent-write race in the audit hash chain** (#51, P0): `record()`
  read `last_hash()` then appended non-atomically, so concurrent `fusion run`
  workers (separate processes) each read the same `prev_hash` and forked the
  chain. Live load test (10-20 concurrent) broke `~/.fusion/audit/audit.log`
  at line 23. Fix: hold `flock(LOCK_EX)` across the read-last-hash + append
  window, serializing cross-process writes so every record's `prev_hash`
  points at the true predecessor. Verified live: 8 concurrent `fusion run` →
  chain stays intact. `libc = "0.2"` added (already a transitive dep — no new
  version, deny `multiple-versions` stays green).
- **`fusion audit verify` exit code** (#51, P0): a broken chain printed
  `❌ Audit chain BROKEN` but the process exited 0, breaking the documented
  contract (CHANGELOG/COMPLIANCE/OPS_RUNBOOK all claim exit 1 on break, and
  the pre-prod checklist + cron probe rely on it). Now exits 1 on a broken
  chain. Confirmed: raw `exit=1` when chain broken, `exit=0` when intact.

### Fixed — Load Test Script
- `scripts/load_test.sh`: corrected the worker command (`fusion chat -p` was
  interactive with no `-p`; now `fusion run -m <model> -p "..." --no-stream`),
  added local-release-binary resolution (`$SCRIPT_DIR/../target/release/fusion`
  with PATH fallback), and switched model discovery to the MLX direct
  `/v1/models` endpoint (model-hub is not guaranteed running during a load
  test).

## [0.4.1] - 2026-09-01
production (ops / legal / support). Shipped as executable scripts + docs so
operators run them directly. No CLI source changes.

### Added — Enterprise Operations
- **Load testing** (`scripts/load_test.sh`): concurrent `fusion chat` workers
  over a duration, aggregating requests/errors/latency/RPS and checking the
  error-rate < 5% SLO. Verifies enterprise-scale capacity before signing an SLA.
- **Monitoring stack** (`deploy/prometheus-alertmanager/`): docker-compose
  (Prometheus + Alertmanager + node-exporter + Grafana), `prometheus.yml`,
  `rules/fusion-alerts.yml`, `alertmanager.yml` (channel templates). Lands the
  ALERTING.md spec as a deployable stack.
- **Backup & DR** (`scripts/backup.sh` + `docs/BACKUP_DR.md`): full tar of
  `~/.fusion/` (config/KB/RAG/audit/metrics) with integrity verify + retention
  rotation; restore procedure, RPO/RTO template, DR drill.
- **SLA & support** (`docs/ENTERPRISE_SLA.md`): uptime/latency SLO tiers,
  support priority + response times, escalation path, remediation credits,
  customer responsibilities, sign-off table. Template — fill per contract.
- **Compliance** (`docs/COMPLIANCE.md`): license posture (cargo deny
  whitelist), security audit checklist with evidence-bundle commands, data
  handling, compliance-gap transparency table, sign-off table.
- **Ops runbook** (`docs/OPS_RUNBOOK.md`): single + multi-node deployment
  topology, daily ops commands, troubleshooting SOPs by symptom (unhealthy
  service, high error rate, latency, audit tamper, chat hang), on-call
  escalation tiers, pre-production checklist.

### Documentation
- README.md / README_CN.md: new "Enterprise Operations" section listing all
  6 deliverables + an enterprise-readiness status table.

## [0.4.1] - 2026-09-01

Enterprise production-readiness — production-release gaps (round 4). Closes the
4 in-repo gaps remaining after the v0.4.0 baseline (the other 2 are upstream:
fusion-mlx#754 HA, fusion-gateway#150 multi-tenant isolation — filed, out of
this repo's scope). 142 → 143 tests (+3 `#[ignore]` integration tests behind a
flag). All gates green (fmt/test/clippy/deny).

### Added — Release Pipeline
- **Cross-platform CI build** (gap #1): the `build` job is now a macOS + Linux
  matrix that uploads `fusion-darwin-arm64` and `fusion-linux-x86_64` release
  artifacts on every CI pass — eliminating the macOS-only / no-artifact gap.
- **Canary release workflow** (gap #2): `.github/workflows/release-canary.yml`
  triggers on CI completion of `main` (via `workflow_run`), cross-builds, and
  publishes a prerelease GitHub Release tagged
  `canary-v{VERSION}-{DATE}-{SHA}` — landing the canary pipeline defined in
  `docs/RELEASE_STRATEGY.md`. Injection-safe: only `GITHUB_SHA`/`head_sha`
  appear in `run:` steps.
- **Stable/beta release workflow** (gap #2): `.github/workflows/release.yml`
  triggers on `v*` (stable) and `v*-beta.*` (beta) tag pushes, runs the full
  CI gate (check/fmt/clippy/deny) on the tag, cross-builds + stages
  `Cargo.lock` for reproducibility (#53), and publishes a GitHub Release
  (stable = published, beta = prerelease) with auto-generated notes.

### Added — Observability
- **Prometheus exposition exporter** (gap #4): `fusion metrics export` emits
  the process counters + latency histogram in Prometheus 0.0.4 text exposition
  format (6 counters + cumulative `le` buckets 50/200/500/2000/+Inf + `_count`),
  for the node_exporter textfile collector pattern.
- **Alerting & SLO spec** (gap #5): `docs/ALERTING.md` — collection wiring
  (textfile collector cron), metric reference, Prometheus alert rules (error
  rate, P95 latency, circuit-breaker-open, audit-chain-broken), and the SLO
  summary table.

### Added — Integration Tests
- **Live integration test suite** (gap #3): 3 `#[ignore]` tests in
  `service/mlx.rs` — `mlx_live_health_and_list`, `mlx_live_chat_completion`,
  `mlx_live_backpressure_admits` — run against a real fusion-mlx instance with
  a loaded model via `cargo test -- --ignored mlx_live`. Excluded from the
  default gate (no network/backend requirement) per the existing test
  convention.

## [0.4.0] - 2026-09-01

Enterprise production-readiness round 3 — completes all 10 blockers to
commercial-grade production (#46–#55): audit tamper-proofing (#6), rate-limit
+ circuit-breaker backpressure (#7), dependency lock hardening (#8),
canary/gray-release strategy spec (#9), and agent tool expansion + cron
persistence (#10). 138 → 142 tests. All gates green (fmt/test/clippy/deny).

### Added — Compliance & Reliability
- **Audit hash chain** (#51): append-only `audit.log` records now carry
  `prev_hash` + `hash` forming a SHA-256 chain (genesis = 64 zeros), so any
  in-place edit, insertion, deletion, or reorder is detectable. New
  `fusion audit verify` exits non-zero on a broken chain. Old un-hashed records
  still parse via `#[serde(default)]`.
- **Backpressure** (#52): token-bucket rate limiter + circuit breaker guard all
  MLX inference entry points (`chat`, `chat_completion_stream`, `create_embedding`).
  Breaker fail-fasts (Open) after N consecutive failures to avoid per-command
  120s timeouts when the backend is down; cools down to HalfOpen, probes one
  call, then recovers (Closed) or re-opens. Configurable via `[backpressure]`
  section; lightweight `health`/`list_models`/`stats` GETs are NOT throttled.
  `fusion doctor` now reports bucket capacity/refill + breaker state.
- **Dependency lock hardening** (#53): `Cargo.lock` is now committed (binary
  crate convention) for reproducible builds. New `deny.toml` + CI `cargo deny`
  job guard licenses (permissive allow-list, no copyleft), RustSec advisories,
  duplicate deps, and crates.io-only sources. Three non-CVE "unmaintained"
  transitive crates documented as accepted risk pending upstream migrations.

### Documentation — Release Strategy
- **Canary/gray-release strategy** (#54): new [`docs/RELEASE_STRATEGY.md`](docs/RELEASE_STRATEGY.md)
  specifies release channels (stable/canary/beta), SemVer tag policy, the
  staged canary→beta→stable promotion pipeline with human-reviewed gates,
  gray-release mechanics via distribution surfaces (Homebrew tap delay +
  `FUSION_RELEASE_CHANNEL` install-script opt-in), rollback procedure, and
  observability/gating signals. This is a CI/CD-layer concern (GitHub Actions
  release workflows), not CLI source code — owned by release engineering.

### Added — Agent Tools & Cron Persistence (#10)
- **G2 agent tool expansion**: `ToolExecutor` now registers 3 new tools —
  `kb_query` (read-only KB query via fusion-kb), `service_status` (read-only
  ecosystem health check), and `model_pull` (side-effect model download via
  ModelHub). `PermissionTier` updated: sandbox allows the 5 read-only tools,
  blocks `bench_speed` + `model_pull`; `ask` tier requires confirmation for
  the 2 side-effect tools. Total registered tools: 4 → 7.
- **G3 cron persistence**: `fusion desk cron` now persists schedules to
  `~/.fusion/cron.json` (atomic write, upsert by task name) instead of only
  validating. New `fusion desk cron-list` (table of persisted schedules) and
  `fusion desk cron-rm <name>` (delete). CLI still does not *execute*
  schedules (crontab/fusion-desk service remains the executor) — persistence
  removes the prior "CLI does NOT persist" gap. New `utils/cron_store.rs`
  module with 4 unit tests.

## [0.3.5] - 2026-09-01

Enterprise production-readiness round 2 — added audit trail, observability
metrics, and consolidated architecture debt (A1). 95 → 101 tests. All gates green.

### Added — Compliance & Observability
- **Audit trail** (`~/.fusion/audit/audit.log`): append-only JSONL recording
  `ts/actor/command/outcome/duration_ms/detail` for every invocation. Credential
  fields (api_key/token/secret/password) auto-redacted; detail capped at 2 KB.
  New `fusion audit view -c N` / `fusion audit path` subcommands (read-only).
- **Observability metrics** (`~/.fusion/metrics/metrics.json`): process-level
  counters (requests, errors, model pulls, KB ingests, bench runs, service ops)
  + latency histogram buckets (0-50/50-200/200-500/500-2000/2000+ ms). New
  `fusion metrics view` / `fusion metrics json` / `fusion metrics path`
  subcommands. JSON export enables external Prometheus exporter wiring.
- Both audit + metrics hooked into the central `async_main` dispatch loop —
  no per-command instrumentation needed.

### Architecture — A1 ServiceUrls Consolidation
- Removed drift-prone duplicate `base_url()`/`stats_url()` helpers in
  `service/mlx.rs` that each called `from_config()` independently of the
  same function's `service_urls()` (redundant config reads + duplicated
  trim-`/v1` logic). Centralized MLX root-path trimming into a new
  `ServiceUrls::mlx_base()` accessor; `mlx_api()` now delegates to it. Every
  mlx.rs function now resolves `ServiceUrls` exactly once per call.

### Fixed — Product Audit Functional (G-series)
- **G1 (P2)**: `kb ingest` now explicitly prints "Files staged in KB dir (not
  yet vectorized)" so users know the op is file staging, not real indexing.
  Full vectorization routing to fusion-rag's `/bases/{kb_id}/documents/ingest`
  tracked in issue #18 (requires running fusion-rag + embedding model).
- **G2 (P2)**: `Agent` subcommand help text now reads "AI 只读助手 (带只读工具
  调用)" — accurate positioning, no over-promise of write/orchestration ability.
- **G3 (P3)**: `desk cron` non-persistence already explicitly labeled (unchanged,
  audit confirmed non-concealed).

### Tests
- 95 → 101 (audit redaction + metrics bucketing + metrics snapshot).

## [0.3.4] - 2026-09-01

Product-readiness audit remediation — fixed all P0–P3 findings from the
six-dimension product audit (`audit/fusion-cli-audit-result-product-0901.md`).
91 → 95 tests. Build, fmt, clippy (`-D warnings`) all green.

### Security (P0)
- **`fusion init` no longer writes a world-readable 0644 config with a hardcoded
  default `fg-admin-key`.** Init now generates a random 32-byte hex API key from
  `/dev/urandom` and writes the config via `save_config` (chmod 0600). Existing
  configs keep their key but `doctor` now flags open permissions (P0-1).
- **Upgrade no longer silently drops user config.** All config sub-structs
  (`model`/`kb`/`mlx`/`modelhub`/`rag`/`desk`/`doc`/`memory`/`bench`/`multinode`/`log`)
  now use `#[serde(default)]` per-field with `default = "fn"` helpers plus a per-struct
  `Default` impl, so a v0.2.x config missing newer sections parses and fills defaults
  instead of failing. A `config_version` field + `migrate_config()` tracks schema versions
  (current `0.3.4`). Malformed TOML is backed up to `config.toml.bak.<unix_ts>` and
  surfaced via `eprintln` + `tracing::error` rather than silently falling back (P0-2).

### Fixed (P1)
- **Path-traversal injection on URL path segments.** Added a shared
  `service::validate_path_segment` rejecting `/` and `\`, applied to kb names,
  RAG `kb_id`, KB service `kb_id`, ModelHub model name, desk `task_id`,
  bench `task_id`, memory `id`, and multinode `node_id`/`model_name` (S5/A14).
- **Bare `resp.json()` swallowed HTTP errors as opaque serde failures.** Unified
  15+ sites across `service/{kb,rag,doc,benchsvc,modelhub,desk}.rs` through
  `json_or_error(resp, service)`, which bails with service name + status + body
  snippet on non-2xx. Replaced `unwrap_or_default()` silent swallows in
  `desk::list_templates`/`get_history` and `modelhub::search` (P1-3).
- **Orphaned child processes on timeout.** `model pull/convert/quant` external
  commands now set `kill_on_drop(true)` so a timeout actually SIGKILLs the
  `huggingface-cli`/`mlx_lm` child instead of leaving it consuming bandwidth/disk (P1-4).
- **`parent().unwrap()` panic risk in `rag start`** replaced with `ok_or_else`
  error propagation (P1-4).
- **Persistent file logging.** Added `tracing-appender` writing to
  `~/.fusion/fusion-cli.log` alongside the console layer; terminal output stays
  timestamp-free while the file layer carries timestamps for post-mortem audit.
  Falls back to console-only if the log dir is unwritable (P1-6).
- **`service restart` raced on a hardcoded 1s sleep.** Now polls
  `health_check` until the service is confirmed down (up to 5s) before
  starting, avoiding port-in-use failures (P1-7).
- **`doctor` now covers the full ecosystem.** Added `fusion-memory`,
  `fusion-bench`, `fusion-multi-node`, and `Fusion-Doc` health checks, plus a
  config validation block: parse success, `config_version` freshness, and
  `0600` permission check (P1-8).
- **Dead gateway subsystem removed.** `GatewayConfig` struct, `gateway` field,
  and `default_gateway_url()` deleted; MLX port routing is independent and
  unchanged (P1-9).

### Fixed (P2/P3)
- **`kb ingest` reported attempted count as success.** Metadata `document_count`
  now reflects the actual count of successfully copied files, and a warning lists
  failures (F6).
- **`bench` `System::new_all()` enumerated all processes for a memory-only read.**
  Switched to `System::new()` + `refresh_memory()` at both bench sites (P3-4).

## [0.3.3] - 2026-09-01

### Security
- **`model pull` path traversal fully sealed.** HF repo id (e.g. `mlx-community/Qwen2-7B`)
  is sanitized to a flat local name via `replace('/', "_")` *before* `validate_model_name`,
  then a `canonicalize().starts_with(models_dir)` prefix check blocks symlink escape. The
  download still uses the original repo id for the upstream fetch (P0-1, audit A3).
- **`config.toml` permissions restricted to 0600** on save (chmod via
  `PermissionsExt`), since the file holds the gateway API key (`mlx.api_key`). Write/parse
  errors now `tracing::error!` instead of silently returning defaults (audit R10).

### Fixed
- **Agent context unbounded growth → context-window overflow.** `add_assistant_message`
  and `add_system_message` (tool results can reach tens of KB) previously never trimmed;
  10 tool-dense turns blew past `max_position_embeddings` → 400/413 with no fallback. Now
  every add calls `trim()`: a message-count cap (`max_turns*2`) plus a token-budget cap
  (75% of `mlx.default_ctx`) dropping oldest messages first (audit A5).
- **SSE non-streaming response buffered whole body into memory.** `chat_completion`
  aggregated by `resp.text().await` then line-parsed — long generations held the entire
  token stream as a resident `String`, RSS climbing linearly, defeating streaming. Rewritten
  to `resp.bytes_stream()` incremental parsing; memory = content string only (audit R1).
- **`service start/stop` honesty.** Each start/stop function returns `bool` (true = CLI
  managed the process, false = manual launcher needed). The `all` branch splits results
  into `started`/`manual_required` and prints an honest summary — never claims `✅ All
  started` when services are no-ops (audit A1, hardens v0.3.2 A1).
- **Bench JSON purity + correctness.** `bench_mem`/`bench_ctx`/`bench_auto`/`bench_report`
  now guard all banners with `is_json_mode()` and emit structured JSON payloads; progress
  bars removed from the JSON path. `bench_auto` actually exercises context length via
  `chat_completion` before `generate_tokens`. `bench_ctx` adds a 500ms settle sleep between
  steps; `bench_speed` 1s between runs (audit R2, E12, R8).
- **`check_url` typed retry.** `check_url_verbose` distinguishes connection-refused /
  timeout / invalid-request / HTTP-status / other, and `check_url_with_retry` returns
  false immediately on 4xx (no retry) with exponential backoff on transient errors
  (audit R3/R4).
- **TUI system-info CPU/IO churn.** `fetch_system_info` reused a single `System` instance
  `Lazy<Mutex<System>>` calling only `refresh_cpu_usage`+`refresh_memory` — no per-tick
  `System::new_all()`/`refresh_all()` process enumeration (audit R9).
- **Config cache invalidation.** `ServiceUrls::from_config()` now reads an mtime-cached
  config (reloads only on file change); `save_config` invalidates the cache after write
  (audit A4).
- **Env-var race before tokio workers.** `main` is now sync, sets `FUSION_OUTPUT_FORMAT` /
  `FUSION_OFFLINE` before building the multi-thread runtime — no `set_var` after workers
  start (audit R6).
- **`check_named` covers all 9 services** (mlx/kb/modelhub/rag/desk/doc/memory/bench/
  multinode) with per-service health paths and latency timing (audit E8).
- **`extract_port` IPv6-safe** via `reqwest::Url::port()` — old `split(':').next_back()`
  misparsed `[::1]:11434` and path-bearing URLs (audit E7).
- **`convert_model` script-existence check** uses the convert script if present, else
  falls back to `python3 -m mlx_lm.convert`; no silent invocation of a missing script
  (audit E11).

### Changed
- `service::mod::check_url` delegates to `check_url_verbose().0`; the verbose variant
  returns `(bool, String)` reason for retry logic.
- Dead code removed: `OutputFormat` enum + `JsonPrinter` (`utils/output.rs`), `check_all`
  (`service/health.rs`), `ContextManager::clear`. `agent::loop_engine::LoopStats` is now
  wired into the agent loop (was scaffold) — logs `Turns/Tools/Tokens` at loop end
  (audit E2).

### Tests
- Unit test count: 71 → 91 (+20). Added risk-path coverage the audit flagged as absent:
  - `validate_model_name` path-traversal rejection (`../etc/passwd`, `org/../../sensitive`,
    `..`, `.`, `/`, `\`, `.hidden`) and acceptance of safe ids (audit E1).
  - `pull_model` safe-name derivation neutralizes `/` traversal (audit E1).
  - `extract_port` IPv4/IPv6/path/invalid (audit E7).
  - `ContextManager` trim by message-count, by token-budget, across assistant/system
    messages, empty context (audit A5).
- Gates green: `cargo fmt --all -- --check` (exit 0), `cargo clippy --all-targets --
  -D warnings` (exit 0), `cargo test` (91 passed, 0 failed).

## [0.3.2] - 2026-09-01

### Security
- **Permission system now enforced (was non-functional).** `agent::permission::confirm`
  actually prompts and honors the tiered tool list — previously all tools auto-allowed
  regardless of the "dangerous" classification (P0-1). Default-to-deny on prompt error.
- **Path traversal in model delete/info/convert/quantize blocked.** `validate_model_name`
  rejects names containing path separators/back-segments, preventing `../` escape out of
  the models directory (P0-2).

### Fixed
- Fake service stops removed: `service stop kb/modelhub/desk/doc` now print honest
  "manual stop required" hints instead of a false `✅` (P1-1).
- `service log <name>` matching fixed — only tail files whose name starts with the
  service prefix, no longer grabs unrelated logs (P1-2).
- `desk run --params` now forwards params to the service; `desk cron` honestly reports
  it does not persist schedules (no placebo) (P1-3).
- `--ctx` is a documented legacy alias for `--max-tokens` (generation cap), not context
  window size; `effective_max_tokens()` resolves both (P1-5).
- `net` subcommand error path honors `--format=json` (P1-6).
- `--format=json` purity extended to all remaining handlers: `model` (pull/info/delete/
  clean/convert/quant), `desk` (list/run/history/cron/stop), `service` (start/stop/log),
  `rag` (start/stop/status/search/list), `chat` (rejects interactive REPL in JSON mode)
  (P2-2).
- `--version` now driven by `env!("CARGO_PKG_VERSION")` — single source of truth (P2-3).
- `--offline` now gates external-network commands (`model pull/convert`) via the
  `FUSION_OFFLINE` env var, failing fast with a clear message instead of hanging on DNS
  (P2-4).
- Dead `service::gateway` module deleted — gateway routing already lives in
  `ServiceUrls::mlx_api()` (P2-1).

### Changed
- Health checks now probe all 9 services **concurrently** (`futures::join_all`); worst-case
  blocking drops from 18s to 2s (P3-1).
- All service modules route HTTP responses through `json_or_error()`: non-2xx bodies are
  surfaced as `"<service> HTTP <status>: <body>"` instead of opaque serde parse errors
  (P3-2). Applied to `mlx`, `memory`, `multinode`, `desk`.
- SSE aggregator logs malformed chunks (`info!`) instead of silently dropping them, and
  propagates the real `finish_reason` (e.g. `"length"` on truncation) instead of a
  hardcoded `"stop"` (P3-3, P3-7).
- `bench_speed` tool bails on a non-integer `tokens` arg instead of silently defaulting
  to 128 (P3-4).
- External process calls (`huggingface-cli download`, `mlx_lm.convert`) now run with
  timeouts (60min download / 30min convert) via `tokio::time::timeout`, preventing
  indefinite hangs on network stall or full disk (P3-5).
- `embed --dir` now recurses into subdirectories and enforces a 512KB total cap, bailing
  with a clear message instead of building an unbounded payload (P3-6).
- `memory` and `multinode` URL path segments (`id`, `node_id`, `model_name`) validated
  against `/` and `\` to prevent path injection (P3-8).

### Tests
- Unit test count: 69 → 71 (added `aggregate_sse` finish_reason propagation + default).

## [0.3.1] - 2026-09-01

### Fixed
- `--format=json` no longer leaks banner text before JSON in `cluster`, `memory`,
  and `eval` command groups. All pre-match `println!` banners are now guarded by
  `if !output::is_json_mode()`, so `--format=json` emits pure JSON (verified live:
  `{` on first line). Established by the v0.2.6 JSON-purity pattern; missed on the
  new v0.3.0 command groups, now applied to `cluster.rs`, `memory.rs`,
  `benchsvc.rs` (`sync.rs` was already clean).
- `cluster status` / `cluster nodes` / `cluster routing` / `cluster pending` /
  `sync manifest` / `sync incremental` now reach the fusion-multi-node Master
  directly (port 11452) instead of the MLX gateway. The old routing hit
  `mlx.base_url/api/cluster/status`, which the gateway has no route for (404).
- `cluster` / `sync` commands no longer return `{"detail":"Unauthorized"}` from
  the Master. `BearerAuthMiddleware` (fusion_multi_node/utils/auth.py) requires a
  Bearer `cluster_token` on all routes except `/api/health*`. CLI now attaches
  `Authorization: Bearer <multinode.api_key>` via an `auth_header()` helper
  (mirroring memory.rs); send no header when the key is empty.

### Added
- `multinode.api-key` config key (`~/.fusion/config.toml`, `[multinode]` section,
  default empty). Set with `fusion config set multinode.api-key <FUSION_CLUSTER_TOKEN>`
  to unlock `cluster` / `sync` against a token-protected Master.

### Tests
- 63 → 69 unit tests (+6 multinode service URL/payload-shape tests, +1 config
  default-`api_key`-empty test). Gates green: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` (exit 0), `cargo test`.

## [0.3.0] - 2026-09-01

### Added
- `fusion memory` subcommand group — HTTP client to fusion-memory `fm-server`
  (port 11435, Bearer auth). Routes source: `crates/fm-server/src/http.rs`.
  - `fusion memory status` — alive + API version (`/healthz`, `/v1/memory/version`).
  - `fusion memory version` — API version (public endpoint).
  - `fusion memory search <query> [--top-k=N]` — semantic retrieve (`/v1/memory/retrieve`).
  - `fusion memory count` — total entries (`/v1/memory/count`).
  - `fusion memory get <id>` — fetch one (`/v1/memory/:id`).
  - `fusion memory commit <content> [--scope=...]` — write (`/v1/memory/commit`).
  - `fusion memory consolidate` — short→long (`/v1/memory/consolidate`).
  - `fusion memory delete <id>` — delete with `confirm:true` (`/v1/memory/delete`).
  - `fusion memory audit` — audit log (`/v1/memory/audit`).
  - Auth: Bearer from `memory.api-key` (config). Default empty → `auth_header()`
    returns `None`, only public endpoints (healthz, version) work unauthenticated.
    Set `fusion config set memory.api-key <key>` for commit/retrieve/delete/etc.
- `fusion eval` subcommand group — HTTP client to fusion-bench service
  (port 11467, `/api/v1/*`). Distinct from `fusion bench speed/mem/ctx/auto`
  (local MLX self-benchmark): `fusion eval` queries the bench server.
  - `fusion eval status` — service health (`/api/v1/system/health`).
  - `fusion eval resources` — CPU/GPU/mem (`/api/v1/system/resources`).
  - `fusion eval tasks` / `eval task <id>` — task list/detail (`/api/v1/tasks`).
  - `fusion eval suites` — suite list (`/api/v1/suites`).
  - `fusion eval result <task_id>` — result (`/api/v1/results/:id`).
  - `fusion eval trend` — results trend (`/api/v1/results/trend`).
  - `fusion eval baselines` / `eval gates` — baselines + quality gates.
- `fusion cluster` rewritten — now hits fusion-multi-node Master (11452) via
  `service/multinode.rs` (was wrongly routing to the MLX gateway → 404).
  - `fusion cluster status` — `/api/cluster/status`.
  - `fusion cluster nodes` / `node <id>` / `remove <id>` — `/api/nodes*`.
  - `fusion cluster pending` / `approve <id> [--approved-by]` / `reject <id> [--reason]`.
  - `fusion cluster routing` — `/api/routing/summary`.
- `fusion sync` rewritten — same fix, routes to Master 11452 not gateway:
  - `fusion sync manifest <model>` — `/api/models/:name/manifest`.
  - `fusion sync incremental <model> [--source=...]` — `POST /api/sync/incremental`.
- Config: new sections `[memory]` (base_url, api_key), `[bench]` (base_url),
  `[multinode]` (base_url). Default ports 11435/11467/11452. New config keys:
  `memory.base-url`, `memory.api-key`, `bench.base-url`, `multinode.base-url`.
- `service/health.rs`: `check_all_with_latency` now probes Memory/Bench/MultiNode.
- 13 new unit tests (config +3, memory +6, benchsvc +4). Test count 51 → 63.

### Changed
- `fusion sync`/`fusion cluster` no longer route through the MLX gateway — bug
  fix: old `get_base_url()` returned `ServiceUrls.mlx` (gateway 11432) then
  appended `/api/cluster/*`, hitting routes the gateway does not serve (404).
  Real routes live on the multi-node Master at 11452.

## [0.2.8] - 2026-09-01

### Added
- `fusion net` subcommand group (closes #13): thin forwarding to the
  fusion-supervisor daemon over UDS (JSON-RPC 2.0, newline-framed, 5s timeout).
  Socket defaults to `/tmp/fusion-sv.sock`, overridable via `FUSION_SV_SOCKET`.
  - `fusion net up` → `up` → start all supervised services.
  - `fusion net down` → `down` → stop all supervised services.
  - `fusion net status` → `status` → service table (name, state, port).
  - `fusion net restart <service>` → `restart` → restart a named service.
  - `fusion net ping` → `ping` → daemon alive check.
  - Optional token auth via `FUSION_SV_TOKEN` (forwarded in `params.token`,
    matching supervisor's optional token check).
  - Daemon-down exits with code 3 + `fusion-sv daemon` hint (matches `fusion-sv` CLI).
- `service/sv.rs`: sync UDS client mirroring `service/guard.rs` pattern, with a
  typed `SvError` (DaemonDown / Rpc / Other) so the command layer can map
  daemon-down to exit 3 vs rpc-error to exit 1. Envelope mirrors
  fusion-supervisor `src/rpc/schema.rs` (`id: i64`, `params: Value`).
- 13 unit tests for sv wire framing (JSON-RPC envelope, result/error parsing,
  status array, restart params, token injection pure fn, socket-path resolution,
  error classification) — race-free, no env mutation. Test count 38 → 51.

## [0.2.7] - 2026-08-29

### Added
- `fusion guard` subcommand group (closes #9): read-only queries to the
  fusion-guard daemon over UDS (JSON-RPC 2.0, newline-framed, 2s timeout).
  Socket defaults to `/tmp/fusion-guard.sock`, overridable via `FUSION_GUARD_SOCK`.
  - `fusion guard status` → `guard.ping` → alive, version, rules epoch.
  - `fusion guard rules` → `guard.rule.list` → current rule set + epoch.
  - `fusion guard audit --limit=N` → `guard.audit.list` → recent audit events.
  - No authz decisions, no rule mutation (PRD §11 boundary respected).
- `service/guard.rs`: sync UDS client mirroring the `fg-pyo3` `UdsClient` pattern
  (`std::os::unix::net::UnixStream`, `BufReader` newline framing).
- 6 unit tests for guard wire framing (JSON-RPC envelope, result/error parsing,
  socket-path resolution) — no socket, network, or env mutation needed. Test count 32 → 38.

## [0.2.6] - 2026-08-07

### Fixed
- Wire `--format=json` into `version`, `model`, `run`, `embed`, `service`, and `bench`
  subcommands so JSON mode emits pure JSON (no progress-text leak).
- `version` command now uses `env!("CARGO_PKG_VERSION")` instead of a placeholder.

### Added
- Unit-test coverage expanded from 4 to 32 tests covering the critical path with
  zero network dependency (suitable for CI):
  - `aggregate_sse_to_response` (SSE delta concatenation + usage capture, empty stream).
  - `extract_tool_calls` (single/multiple/unclosed/non-kv ```tool block parsing).
  - `ToolExecutor::is_known` / `list_tools` (registry membership + sorting).
  - `ServiceUrls::mlx_api` (v1 append, idempotency, trailing-slash handling).
  - `ServiceUrls::mlx_auth_header` (Bearer scheme, empty-key).
  - `FusionConfig::default` (gateway port, api key, ctx/cache, direct service ports,
    gateway=None, log level).
  - `is_json_mode` (env var set/unset/case-insensitive/non-json).
- `CHANGELOG.md`.

### Changed
- Fixed `mlx_api()` trailing-slash bug: a `mlx.base_url` ending in `/` (e.g.
  `http://localhost:11432/v1/`) no longer produces a doubled `/v1/v1` path.
  Same fix applied to `stats_url()` and `health_check()` base trimming.

### Added
- `fusion doctor` now warns when `mlx.base_url` points at the gateway (:11432)
  but fusion-mlx is unreachable, with a one-line remediation command to switch
  back to the direct MLX port — closes the "config defaults depend on gateway" gap.

## [0.2.5] - 2026-08-07

### Fixed
- Gateway authentication and SSE aggregation: gateway returns `data:` chunks even
  for `stream:false`; `aggregate_sse_to_response()` now concatenates
  `choices[].delta.content` and captures `usage` into a single `InferenceResponse`.
- Service URL routing: all MLX inference routes through `ServiceUrls::from_config()`;
  direct services (kb/modelhub/rag/desk/doc) keep their own ports, not the gateway.
- MLX health check path corrected to `/health` (not `/v1/models`).

### Added
- Gateway `/stats` reverse-proxy support (upstream PR #35 merged, closes issue #34):
  `fusion bench mem` now reports full server memory stats through the gateway.

## [0.2.4] - 2026-08-06

### Changed
- Migrated `mlx.base_url` default to gateway port `:11432` (was direct `:11434`).
- Added Apache License 2.0 (closes #8).
- Added `README_CN.md` for bilingual (Chinese/English) documentation.

## [0.2.3] - 2026-08-06

### Fixed
- `version` command reads `CARGO_PKG_VERSION` (v0.2.3).
- MLX health check uses `/health` instead of `/v1/models`.

### Added
- `fusion doc` subcommand (closes #6): start/stop/status/log for the document service.

## [0.2.2] - 2026-08-05

### Fixed
- CI pipeline: clippy clean, patch version 0.2.1 baseline.

## [0.2.1] - 2026-08-05

### Added
- TUI dashboard (ratatui + crossterm): 4 tabs (Services, Models, System, Logs).
- Gateway service discovery with fallback to `config.toml` URLs.
- `service --watch` continuous refresh mode.

## [0.2.0] - 2026-08-04

### Added
- Real operations: ModelHub API + `huggingface-cli` fallback + `mlx_lm` shell-out
  for model list/pull/info/delete/clean/convert/quant.
- SSE streaming chat/run/code/embed inference via `eventsource-stream`.
- Knowledge base CRUD + ingest/query.
- Speed/mem/ctx/auto/report benchmarking against the real MLX API.
- AI agent with tool calling (`prompt`, `model`, permission tiers).
- `init`, `completions`, `sync`, `cluster`, `desk` subcommands.

### Changed
- Unified HTTP service layer with a global `reqwest::Client` pool.
- Port standardization across all ecosystem services.

## [0.1.1] - 2026-08-03

### Changed
- Phase 1 refactor: unified service layer, port standardization, CI/lint baseline.

## [0.1.0] - 2026-08-01

### Added
- Initial `fusion` single-binary CLI (Rust 2024 edition, clap derive).

[0.3.0]: https://github.com/dahai80/fusion-cli/releases/tag/v0.3.0
[0.2.6]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.6
[0.2.5]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.5
[0.2.4]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.4
[0.2.3]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.3
[0.2.2]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.2
[0.2.1]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.1
[0.2.0]: https://github.com/dahai80/fusion-cli/releases/tag/v0.2.0
[0.1.1]: https://github.com/dahai80/fusion-cli/releases/tag/v0.1.1
[0.1.0]: https://github.com/dahai80/fusion-cli/releases/tag/v0.1.0
