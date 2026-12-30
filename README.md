---
doc_id: fusion-cli/readme
product: fusion-cli
class: core
entry: service
doc_type: readme
title: { zh: "fusion-cli README", en: "fusion-cli README" }
audience: engineer
status: draft
version: 0.4.6
updated: 2026-11-07
owner: "@dahai"
source_of_truth:
  - README.md
---

<div align="center">
  # ⚡ Fusion-CLI
  <p>**One CLI, Control All Fusion-MLX Local AI Ecosystem.**</p>
  <p>*A single binary to manage models, inference, knowledge bases, benchmarks, automation, and services — all powered by fusion-mlx.*</p>

<p>
  **English** | <a href="README_CN.md">中文</a>
</p>
</div>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.80%2B-orange" alt="Rust">
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-brightgreen" alt="macOS">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License">
  <img src="https://img.shields.io/badge/Backend-fusion--mlx--only-important" alt="fusion-mlx">
  <img src="https://img.shields.io/badge/version-0.5.5-blue" alt="Version">
</p>

---

## 📋 Overview

**Fusion-CLI** is the unified command-line entry point for the entire Fusion-MLX local AI ecosystem. It provides a single binary to manage all aspects of your local AI setup:

- **Model Management** — List, pull, convert, quantize, delete MLX models
- **Inference** — Chat (SSE streaming), single-prompt, code analysis, embeddings (all via fusion-mlx)
- **Knowledge Base** — Create, ingest, query, manage Fusion-KB knowledge bases
- **RAG Service** — Start/stop Fusion-RAG, semantic search, knowledge base listing
- **Benchmarking** — Real speed tests, memory profiling, context stress testing, auto-optimization
- **Service Control** — Start/stop/restart all Fusion ecosystem services with real process management
- **Desktop Automation** — Run Fusion-Desk templates, view history, stop tasks
- **AI Agent** — Natural language with tool calling (sandbox/ask/auto permission tiers)
- **TUI Dashboard** — Interactive terminal dashboard with service monitoring, model list, system stats
- **Shell Completions** — Generate bash/zsh/fish/elvish/powershell completion scripts
- **Init** — One-command environment setup

### Core Design Philosophy

| Principle | Implementation |
|-----------|---------------|
| **One backend only** | 🔒 100% fusion-mlx — no omlx, no ollama, no OpenAI |
| **100% offline** | No telemetry, no phoning home, no cloud APIs |
| **macOS native** | Apple Silicon optimized, single binary, no Python/Node deps |
| **Scriptable** | Every command supports `--format=json` for programmatic output |
| **Ecosystem unified** | One CLI to rule them all: Desk, Code, KB, Bench, Model-Hub |
| **Configurable URLs** | All service URLs read from `~/.fusion/config.toml`, no hardcoding |
| **Connection pooling** | Global `reqwest::Client` with persistent connections across all commands |

---

## 🚀 Quick Start

### Installation

Standalone install from GitHub Releases (recommended — durable binary under
`~/.fusion/bin`, independent of the FusionMLX desktop app shim):

```bash
curl -fsSL https://raw.githubusercontent.com/dahai80/fusion-cli/main/install.sh | bash
```

Install via pip (platform wheels built with maturin — same `fusion` binary,
PyPI project name is `fusion-cli-dahai`):

```bash
pip install fusion-cli-dahai
```

Install via Homebrew (tap formula is pushed to `dahai80/homebrew-tap` on every
stable release):

```bash
brew install dahai80/tap/fusion-cli-dahai
```

`fusion version` / `fusion doctor` report when the running binary comes from
an ephemeral path (mounted DMG / app bundle / temp dir) with the fix hint.
The desktop app's CLI shim is a fallback only.

Build from source:

```bash
# Clone

Part of the **Fusion** ecosystem: local-first AI infrastructure for Apple Silicon. ⚡ Fusion-CLI — One CLI, Control All Fusion-MLX Local AI Ecosystem. Rust single binary for macOS Apple Silicon. Explore the full stack on the [dahai80 GitHub profile](https://github.com/dahai80).
<!-- readme-search-keywords -->
git clone https://github.com/dahai80/fusion-cli.git
cd fusion-cli

# Build (single binary)
cargo build --release

# Install to PATH
cp target/release/fusion /usr/local/bin/

# Initialize environment
fusion init

# Verify
fusion --version
fusion doctor
```

### Basic Usage

```bash
# Bring up the full stack (pre-flight + supervisor orchestration)
fusion up            # add -d to return immediately (daemon mode); Ctrl-C tears down
fusion down

# Check the environment (hardware baseline included; --fix writes safe defaults)
fusion doctor

# List available models
fusion model list

# Pull a model
fusion model pull llama3-8b-instruct-4bit

# Start a chat (SSE streaming by default)
fusion chat --model=llama3-8b-instruct-4bit

# Run benchmark (real inference)
fusion bench speed --model=llama3-8b-instruct-4bit --runs=3

# Use AI agent
fusion agent "list my models and benchmark the fastest one" --model=llama3-8b-instruct-4bit

# Launch TUI dashboard
fusion dashboard

# Watch service status (auto-refresh every 5s)
fusion service status --watch=5

# JSON output
fusion model list --format=json

# Shell completions
fusion completions zsh
```

---

## 📖 Command Reference

### Global Commands

| Command | Description |
|---------|-------------|
| `fusion version` | Show version info for all ecosystem components |
| `fusion doctor` | Full environment diagnostic (system, MLX, KB, ModelHub, RAG, Desk) |
| `fusion install <id>` | Install a module from the catalog (git clone; `--with-deps` runs the language bootstrap) |
| `fusion list` | List catalog modules with installed/running state |
| `fusion init` | Initialize Fusion environment (dirs, config, health check) |
| `fusion completions <shell>` | Generate shell completion scripts (bash/zsh/fish/elvish/powershell) |
| `fusion dashboard` | Launch interactive TUI dashboard |
| `fusion config list` | View all configuration |
| `fusion config set <key> <value>` | Set a configuration value |
| `fusion log` | View real-time logs |
| `fusion log clear` | Clear all logs |

**Global flags**: `--offline`, `--verbose`, `--mlx-ctx`, `--mlx-cache`, `--no-gpu`, `--format=json`

### TUI Dashboard (`fusion dashboard`)

Interactive terminal dashboard with real-time monitoring:

- **Services Tab** — Service status with latency, port, start/stop from dashboard
- **Models Tab** — Loaded MLX models list
- **System Tab** — CPU, memory, temperature, architecture
- **Logs Tab** — Recent log entries

| Key | Action |
|-----|--------|
| `1-4` | Switch tab |
| `↑/↓` or `j/k` | Navigate list |
| `r` | Force refresh |
| `s` | Start selected service |
| `x` | Stop selected service |
| `q` / `Esc` | Quit dashboard |

### Model Management (`fusion model`)

| Command | Description |
|---------|-------------|
| `list` | List all local MLX models |
| `pull <name> [--mirror=URL]` | Download model (ModelHub API or huggingface-cli fallback) |
| `info <name>` | Show model details (size, quantization, params) |
| `delete <name>` | Remove a model |
| `clean` | Clean model cache |
| `convert <source> --quant=4/8/fp16` | Convert third-party model to MLX via mlx_lm |
| `quant <name> --target=4bit` | Re-quantize an existing MLX model via mlx_lm |

### Inference (`fusion chat / run / code / embed`)

| Command | Description |
|---------|-------------|
| `chat --model=<name>` | Interactive terminal chat (SSE streaming) |
| `run --model=<name> --prompt="..."` | Single-prompt inference |
| `code --model=<name> --file=path --task=explain` | Code-specific analysis |
| `embed --text="..." / --dir=path` | Generate embeddings for Fusion-KB |

**Common parameters**: `--ctx`, `--temperature`, `--top-p`, `--no-cache`, `--quiet`, `--timeout`, `--no-stream`

### AI Agent (`fusion agent`)

| Command | Description |
|---------|-------------|
| `agent <prompt>` | Natural language with automatic tool calling |
| `agent <prompt> --model=<name>` | Use specific model |
| `agent <prompt> --permission=sandbox` | Read-only tools only |
| `agent <prompt> --permission=ask` | Ask before dangerous operations (default) |
| `agent <prompt> --permission=auto` | Full auto-pilot |

**Available tools**: `list_models`, `model_info`, `health`, `bench_speed`, `kb_query`, `service_status`, `model_pull`. Sandbox tier allows read-only tools only (`list_models`, `model_info`, `health`, `kb_query`, `service_status`); side-effect tools (`bench_speed`, `model_pull`) are blocked in sandbox and require confirmation in `ask` tier.

### Knowledge Base (`fusion kb`)

| Command | Description |
|---------|-------------|
| `list` | List all knowledge bases |
| `create <name>` | Create a new knowledge base |
| `ingest <name> --path=<dir>` | Import documents into a knowledge base |
| `query <name> --question="..."` | Semantic search and QA |
| `stat <name>` | View knowledge base statistics |
| `clear <name>` | Clear all documents |
| `delete <name>` | Delete a knowledge base |

### RAG Service (`fusion rag`)

| Command | Description |
|---------|-------------|
| `start [--port=11436]` | Start Fusion-RAG service |
| `stop` | Stop Fusion-RAG service |
| `status` | View service status + embedding availability |
| `search <kb_id> --query="..."` | Semantic search via RAG |
| `list` | List all RAG knowledge bases |

### Benchmark (`fusion bench`)

| Command | Description |
|---------|-------------|
| `speed --model=<name> [--tokens=128] [--runs=1]` | Real token generation speed test |
| `mem --model=<name>` | Memory + MLX server stats |
| `ctx --model=<name> --max-ctx=8192 [--step=256]` | Context length stress test (real inference) |
| `auto --model=<name>` | Auto-parameter optimization (real benchmarks) |
| `report --model=<name> --output=report.md` | Export benchmark report with real data |
| `suite <model> [--suite=quick\|full\|quant-matrix] [--publish]` | Suite run: warmup + 3 measured rounds (median), JSON artifact at `~/.fusion/bench/`, opt-in community publish |

### Service Control (`fusion service`)

| Command | Description |
|---------|-------------|
| `status [--watch=N]` | View all service statuses (auto-refresh every N seconds) |
| `start [mlx/kb/modelhub/desk/rag/doc/all]` | Start one or all services |
| `stop [mlx/kb/modelhub/desk/rag/doc/all]` | Stop one or all services |
| `restart [mlx/kb/modelhub/desk/rag/doc/all]` | Restart one or all services |
| `log [name] --lines=50` | View service logs |

### Desktop Automation (`fusion desk`)

| Command | Description |
|---------|-------------|
| `list` | List automation templates (API or fallback) |
| `run <name>` | Execute an automation template |
| `history [--limit=20]` | View task execution history |
| `cron <name> --rule="0 21 * * *"` | Schedule a recurring task (persisted to `~/.fusion/cron.json`) |
| `cron-list` | List persisted cron schedules |
| `cron-rm <name>` | Remove a persisted cron schedule |
| `stop --task-id=<id>` | Stop a running task |

### Document Service (`fusion doc`)

| Command | Description |
|---------|-------------|
| `start [--port=11449]` | Start Fusion-Doc service |
| `stop` | Stop Fusion-Doc service |
| `status` | View Fusion-Doc service status |
| `log [--lines=50]` | View Fusion-Doc logs |

### Guard Status (`fusion guard`)

Read-only queries to the fusion-guard daemon over UDS (JSON-RPC 2.0, socket `/tmp/fusion-guard.sock`, override with `FUSION_GUARD_SOCK`). No authz decisions, no rule mutation.

| Command | Description |
|---------|-------------|
| `status` | Ping guard daemon — alive, version, rules epoch |
| `rules` | List current guard rule set + epoch |
| `audit [--limit=20]` | Show recent guard audit events |

### Service Orchestration (`fusion net`)

Thin forwarding to the fusion-supervisor daemon over UDS (JSON-RPC 2.0, socket `/tmp/fusion-sv.sock`, override with `FUSION_SV_SOCKET`). Optional token auth via `FUSION_SV_TOKEN` (forwarded in `params.token`). Daemon-down exits with code 3 and a hint to run `fusion-sv daemon`.

| Command | Description |
|---------|-------------|
| `up` | Start all supervised services |
| `down` | Stop all supervised services |
| `status` | List all services with state + port |
| `restart <service>` | Restart a named service |
| `ping` | Probe supervisor daemon (alive check) |

### Memory Service (`fusion memory`)

HTTP client to fusion-memory `fm-server` (port 11435, Bearer auth). Public endpoints (`healthz`, `version`) work without a key; set `fusion config set memory.api-key <key>` for retrieve/commit/delete/etc.

| Command | Description |
|---------|-------------|
| `status` | Service alive + API version |
| `version` | fm-server API version |
| `search <query> [--top-k=5]` | Semantic retrieve of memories |
| `count` | Total memory entries |
| `get <id>` | Fetch a single memory by ID |
| `commit <content> [--scope=...]` | Write a memory |
| `consolidate` | Trigger short→long consolidation |
| `delete <id>` | Delete a memory (confirm enforced) |
| `audit` | Show memory audit log |

### Probe Server (`fusion probe`)

Remote probe execution over HTTP (issue #66 / GAP-001): lets thin clients without an `ssh` binary (e.g. HarmonyOS) run/collect probes as structured JSON. A fixed probe set only — no arbitrary command execution. Bearer auth via `probe.api-key` (auto-generated into `~/.fusion/config.toml` on first serve); binds loopback by default (`--bind 0.0.0.0` exposes to the LAN). Port 11494.

| Command | Description |
|---------|-------------|
| `serve [--port] [--bind]` | Start the probe HTTP server (`POST /api/v1/probe/<name>`) |
| `run --name <probe> [--host] [--user] [--server]` | Run one probe against the server and print the JSON response |

Probes: `tailscale` (P2P vs DERP relay state), `load` (loadavg + memory, local or remote via ssh from the server host), `doctor` (server-local `fusion doctor --json`).

### Eval Service (`fusion eval`)

HTTP client to fusion-bench service (port 11467, `/api/v1/*`). Distinct from `fusion bench speed/mem/ctx/auto` (local MLX self-benchmark): `fusion eval` queries the bench server for tasks, suites, results, baselines, and quality gates.

| Command | Description |
|---------|-------------|
| `status` | Service health |
| `resources` | CPU/GPU/memory resources |
| `tasks` | List bench tasks |
| `task <task_id>` | Task detail |
| `suites` | List bench suites |
| `result <task_id>` | Evaluation result |
| `trend` | Results trend |
| `baselines` | List baselines |
| `gates` | List quality gates |

---

## 🔧 Architecture

```
src/
├── main.rs              # Entry point, CLI framework (clap)
├── cmd/                 # Command implementations
│   ├── mod.rs
│   ├── version.rs       # fusion version
│   ├── doctor.rs        # fusion doctor
│   ├── init.rs          # fusion init (V0.2)
│   ├── completions.rs   # fusion completions (V0.2)
│   ├── dashboard.rs     # fusion dashboard (V0.2.1)
│   ├── log.rs           # fusion log
│   ├── model.rs         # fusion model (real pull/convert/quant)
│   ├── chat.rs          # fusion chat/run/code/embed (SSE streaming)
│   ├── kb.rs            # fusion kb
│   ├── bench.rs         # fusion bench (real benchmarks)
│   ├── service.rs       # fusion service (watch mode V0.2.1)
│   ├── rag.rs           # fusion rag
│   ├── doc.rs           # fusion doc (start/stop/status/log)
│   ├── desk.rs          # fusion desk (real API calls)
│   ├── guard.rs         # fusion guard (UDS JSON-RPC status/rules/audit)
│   ├── net.rs           # fusion net (forward to fusion-supervisor UDS)
│   ├── memory.rs        # fusion memory (fm-server HTTP client)
│   └── benchsvc.rs      # fusion eval (fusion-bench HTTP client)
├── service/             # Unified service layer
│   ├── mod.rs           # Global reqwest::Client + ServiceUrls + check_url()
│   ├── mlx.rs           # MLX inference client (chat, stream, embed, bench, health)
│   ├── kb.rs            # Fusion-KB client (list, query, health)
│   ├── modelhub.rs      # Model-Hub client (list, search, download, health)
│   ├── rag.rs           # Fusion-RAG client (search, health, list KBs)
│   ├── desk.rs          # Fusion-Desk client (templates, tasks, history, stop, health)
│   ├── doc.rs           # Fusion-Doc client (health check, status detail)
│   ├── gateway.rs       # Gateway client (service discovery) (V0.2.1)
│   ├── guard.rs         # Guard UDS client (JSON-RPC ping, rule.list, audit.list)
│   ├── sv.rs            # Supervisor UDS client (JSON-RPC ping/status/up/down/restart)
│   ├── memory.rs        # fm-server client (retrieve/commit/delete/audit, Bearer)
│   ├── benchsvc.rs      # fusion-bench client (tasks/suites/results/gates/baselines)
│   └── health.rs        # Unified health check (check_all, check_all_with_latency)
├── tui/                 # TUI dashboard (V0.2.1)
│   ├── mod.rs           # Event loop + terminal setup
│   ├── app.rs           # App state machine (tabs, selection, data)
│   ├── ui.rs            # ratatui rendering (services, models, system, logs)
│   └── service_fetcher.rs # Background data fetching (health, models, system info)
├── agent/               # AI Agent engine (V0.2)
│   ├── mod.rs           # Agent loop with tool calling
│   ├── context.rs       # Context manager (message history, trimming)
│   ├── loop_engine.rs   # Loop statistics tracking
│   └── permission.rs    # Permission tiers (sandbox/ask/auto)
├── tools/               # Tool registry (V0.2)
│   └── mod.rs           # ToolExecutor + built-in tools
├── config/              # Global configuration management
│   └── mod.rs           # FusionConfig: TOML at ~/.fusion/config.toml
└── utils/               # Logging, utilities
    ├── mod.rs
    ├── logger.rs
    └── output.rs        # JSON output support (V0.2)
```

### Service URL Configuration

fusion-mlx inference routes through the gateway (`http://localhost:11432`, OpenAI-compatible `/v1/*` endpoints, requires `mlx.api_key`). All other ecosystem services connect to their direct local ports by default; the gateway currently proxies only the mlx inference API.

| Service | Default URL | Config Key |
|---------|-------------|------------|
| fusion-mlx | `http://localhost:11432` | `mlx.base_url` |
| fusion-mlx API key | `fg-admin-key` | `mlx.api_key` |
| Fusion-KB | `http://localhost:11434` | `kb.base_url` |
| Model-Hub | `http://localhost:11444` | `modelhub.base_url` |
| Fusion-RAG | `http://localhost:11436` | `rag.base_url` |
| Fusion-Desk | `http://localhost:9000` | `desk.base_url` |
| Fusion-Doc | `http://localhost:11449` | `doc.base_url` |
| Fusion-Memory | `http://localhost:11435` | `memory.base_url` |
| Fusion-Memory API key | _(no default)_ | `memory.api_key` |
| Fusion-Bench | `http://localhost:11467` | `bench.base_url` |
| Gateway | `http://localhost:11432` | `gateway.base_url` |

---

## 🚦 Release Strategy

The `fusion` binary ships through a staged canary → beta → stable channel
pipeline with human-reviewed promotion gates and a documented rollback
procedure. This is a CI/CD-layer concern (GitHub Actions release workflows),
not CLI source code.

- **Channels**: `stable` (`vX.Y.Z`), `canary` (`canary-v…-DATE-SHA`), `beta`
  (`vX.Y.Z-beta.N`). Users opt into a channel via `FUSION_RELEASE_CHANNEL` or
  the Homebrew formula (`@stable` / `@canary` / `@beta`).
- **Gates**: CI must be green; no open `regression`/`bug` issue against the
  candidate tag; `cargo deny` clean; at least one canary user reports clean
  `fusion doctor` + `fusion audit verify`.
- **Rollback**: never re-tag — roll forward by cutting a patch revert tag and
  re-pinning the distribution surfaces to the last known-good release.

Full spec: [`docs/RELEASE_STRATEGY.md`](docs/RELEASE_STRATEGY.md).

### Release Workflows (CI/CD)
- **CI cross-platform build** (`.github/workflows/ci.yml`): the `build` job is a
  macOS + Linux matrix that uploads `fusion-darwin-arm64` / `fusion-linux-x86_64`
  release artifacts on every green CI run.
- **Canary** (`.github/workflows/release-canary.yml`): on CI completion of
  `main`, cross-builds and publishes a prerelease tagged
  `canary-v{VERSION}-{DATE}-{SHA}`.
- **Stable/beta** (`.github/workflows/release.yml`): on `v*` / `v*-beta.*` tag
  push, runs the full gate on the tag, cross-builds, stages `Cargo.lock`, and
  publishes a GitHub Release (stable published, beta prerelease).

### Observability Export
- `fusion metrics export` — Prometheus 0.0.4 text exposition (6 counters +
  latency histogram) for the node_exporter textfile collector.
- Alert rules + SLO spec: [`docs/ALERTING.md`](docs/ALERTING.md) (error rate,
  P95 latency, circuit-breaker-open, audit-chain-broken).

### Integration Tests
- `cargo test -- --ignored mlx_live` — 3 live tests against a real fusion-mlx
  instance + loaded model (health/list, chat completion, backpressure admit).
  Excluded from the default gate (no backend required).

---

## 🏢 Enterprise Operations

Beyond the code, enterprise production needs ops/legal/support deliverables.
These ship as executable scripts + docs so operators run them directly:

- **Load testing** — `scripts/load_test.sh [concurrency] [duration] [model]`:
  concurrent workers hammer `fusion chat` for a duration, aggregate
  requests/errors/latency/RPS, and check against the SLO (error rate < 5%).
- **Monitoring stack** — `deploy/prometheus-alertmanager/`:
  `docker-compose.yml` (Prometheus + Alertmanager + node_exporter + Grafana),
  `prometheus.yml`, `rules/fusion-alerts.yml`, `alertmanager.yml` (channels to
  fill). Wiring in [`docs/ALERTING.md`](docs/ALERTING.md).
- **Backup & DR** — `scripts/backup.sh [keep]` tars `~/.fusion/` (config, KB,
  RAG, audit, metrics), verifies integrity, rotates. Restore + RPO/RTO in
  [`docs/BACKUP_DR.md`](docs/BACKUP_DR.md).
- **SLA & support** — [`docs/ENTERPRISE_SLA.md`](docs/ENTERPRISE_SLA.md):
  uptime/latency SLO tiers, support priority/response, escalation path,
  remediation credits, customer responsibilities. Template — fill per contract.
- **Compliance** — [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md): license posture
  (cargo deny whitelist), security audit checklist, evidence-bundle commands,
  data handling, sign-off table.
- **Ops runbook** — [`docs/OPS_RUNBOOK.md`](docs/OPS_RUNBOOK.md): deployment
  topology (single + multi-node target), daily ops, troubleshooting SOPs by
  symptom, on-call escalation, pre-production checklist.

### Enterprise readiness status

| Layer | Status |
|-------|--------|
| fusion-cli (this repo) | ✅ v0.4.2 — 10 blockers + 4 release gaps closed + audit-chain concurrency hardening |
| Server-side HA | ⏫ fusion-mlx#754 open — blocks multi-node HA SLA |
| Multi-tenant isolation | ⏫ fusion-gateway#150 open — blocks multi-tenant |
| Ops / legal / support | ✅ deliverables shipped (scripts + docs above) |

Single-tenant / single-node enterprise deployment is production-ready now.
Multi-tenant HA awaits the 2 upstream issues.

---

## 🛣️ Roadmap

### V0.1 (MVP) ✅
- [x] Global commands: version, doctor, config, log
- [x] Model management: list, pull, info, delete, clean, convert, quant
- [x] Inference: chat, run, code, embed (all via fusion-mlx)
- [x] Knowledge base: list, create, ingest, query, stat, clear, delete
- [x] Benchmark: speed, mem, ctx, auto, report
- [x] Service control: status, start, stop, restart, log
- [x] Desktop automation: list, run, history, cron, stop
- [x] Rust single binary, no runtime dependencies

### V0.2 ✅
- [x] Unified service layer (`src/service/`) replacing dead `ecosystem/`, `mlx_bind/`, `system/`
- [x] Global `reqwest::Client` connection pooling
- [x] Configurable service URLs from `config.toml`
- [x] Typed service APIs (mlx, kb, modelhub, rag, desk, health)
- [x] SSE streaming support (`chat_completion_stream`)
- [x] Real MLX start/stop via `~/claude-home/fusion-mlx/start.sh`
- [x] RAG service integration (start/stop/status/search/list)
- [x] Real bench benchmarks via MLX API (`generate_tokens`)
- [x] Real model pull (ModelHub API + huggingface-cli fallback)
- [x] Real model convert/quantize via `mlx_lm.convert`
- [x] Real desk operations (API calls, history, stop)
- [x] Agent mode (natural language → tool calling with permission tiers)
- [x] Tool registry (list_models, model_info, health, bench_speed)
- [x] `--format=json` global output mode
- [x] `fusion init` one-command setup
- [x] `fusion completions` shell completion generation
- [x] Context manager with message trimming
- [x] Loop statistics tracking

### V0.2.1 ✅
- [x] TUI dashboard (`fusion dashboard`) with ratatui — 4 tabs: Services/Models/System/Logs
- [x] Gateway integration (`src/service/gateway.rs`) — service discovery with fallback
- [x] Service health with latency detection (`check_all_with_latency`)
- [x] Watch mode (`fusion service status --watch=N`) — auto-refresh every N seconds
- [x] Dashboard service start/stop from TUI (s/x keys)

### V0.3 ✅
- [x] `fusion memory` — fusion-memory fm-server client (status/version/search/count/get/commit/consolidate/delete/audit)
- [x] `fusion eval` — fusion-bench HTTP service client (status/resources/tasks/suites/results/trend/baselines/gates)
- [x] `fusion cluster`/`fusion sync` rewritten to route to multi-node Master (11452), not the gateway
- [x] Health checks probe Memory/Bench/MultiNode
- [x] Config sections `[memory]`/`[bench]`/`[multinode]`

### V0.3.5 — Enterprise Production-Readiness R2 ✅
- [x] Audit trail (`~/.fusion/audit/audit.log`): append-only JSONL, `ts/actor/command/outcome/duration/detail`, credential auto-redact, `fusion audit view/path`
- [x] Observability metrics (`~/.fusion/metrics/metrics.json`): request/error/model-pull/kb-ingest/bench-run/service-op counters + latency histogram, `fusion metrics view/json/path` (JSON export for Prometheus)
- [x] A1 ServiceUrls consolidation: removed duplicate `base_url()`/`stats_url()`, centralized `ServiceUrls::mlx_base()`, single `from_config()` per call
- [x] G1 `kb ingest` explicit "not yet vectorized" notice (full vectorization → issue #18)
- [x] G2 `Agent` help text = "read-only assistant" (no write/orchestration over-promise)
- [x] Test count 95 → 101; all gates green

### V0.3.4 — Product Audit Remediation ✅
- [x] `fusion init` generates random `/dev/urandom` API key (no hardcoded `fg-admin-key`) and chmods config 0600
- [x] Config schema uses `#[serde(default)]` per-field + migration (`config_version` 0.3.4) + corrupt-config backup — no silent fallback, partial TOML tolerated
- [x] Path traversal sealed across all user-controlled URL segments (kb/rag/desk/modelhub/bench) via shared `validate_path_segment`
- [x] HTTP error visibility unified through `json_or_error` (15+ bare `resp.json()` + 3 `unwrap_or_default` sites)
- [x] External child commands (huggingface-cli/mlx_lm) use `kill_on_drop(true)` — timeout actually SIGKILLs, no orphans
- [x] `rag` pid/log parent-dir `.unwrap()` replaced with `ok_or_else` error
- [x] File logging layered (tracing-appender `~/.fusion/logs/fusion-cli.log`) with console, graceful fallback
- [x] `service restart` polls health-check until exit (replaces hardcoded 1s sleep race)
- [x] `doctor` adds ecosystem services (memory/bench/multinode/doc) + config parse/version/permission validation
- [x] KB ingest records real success count (not attempted count) in metadata
- [x] Bench sysinfo uses `System::new()` + `refresh_memory()` (no full process enumeration)
- [x] Test count 91 → 95 (path-segment validation); all gates green

### V0.3.3 — Security & Reliability Hardening ✅
- [x] `model pull` path traversal sealed (repo-id sanitize + canonicalize prefix check)
- [x] `config.toml` permissions restricted to 0600 (holds gateway API key)
- [x] Agent context trimming on all message types (token-budget cap, prevents window overflow)
- [x] SSE non-streaming response incremental parsing (no whole-body buffering, bounded RSS)
- [x] `service start/stop` honest started/manual-required summary
- [x] Bench JSON purity + context-length stress in `bench_auto`
- [x] Typed `check_url` retry (no retry on 4xx, exponential backoff on transient)
- [x] TUI system-info single reused `System` instance (no per-tick process enumeration)
- [x] Mtime-cached config with invalidation on save
- [x] Env vars set before tokio runtime (no `set_var` race)
- [x] `check_named` covers all 9 services; IPv6-safe `extract_port`
- [x] Dead code removed (`OutputFormat`, `check_all`, `ContextManager::clear`); `LoopStats` wired in
- [x] Test count 71 → 91 (risk-path coverage: path traversal, IPv6 port, context trim)

### V0.4.3 — Single-Machine Scope ✅
- [x] Promoted `v0.4.3-beta.1` RC to stable
- [x] Removed `fusion cluster`/`fusion sync` and the multinode service client (#25) — multi-node ops move to fusion-multi-node's own tooling
- [x] `MultinodeConfig` kept in config parsing for backward compatibility only

### V0.4 (Future)
- [ ] Distributed node management (via fusion-multi-node tooling, not this CLI)
- [ ] Distributed node management
- [ ] One-click ecosystem deployment
- [ ] Full CI/CD local AI pipeline
- [ ] Agent auto-repair loop
- [ ] MCP protocol support

---

## 📄 License

Apache License 2.0. See [LICENSE](LICENSE) for details.

---

<p align="center">
  **Fusion-CLI — One CLI, Control All Fusion-MLX Local AI Ecosystem.**
</p>
<p align="center">
  Built with ❤️ and Rust 🦀
</p>
