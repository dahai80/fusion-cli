---
doc_id: fusion-cli/readme
product: fusion-cli
class: core
entry: service
doc_type: readme
title: { zh: "fusion-cli 中文说明", en: "fusion-cli README (Chinese)" }
audience: engineer
status: draft
version: 0.4.6
updated: 2026-11-07
owner: "@dahai"
source_of_truth:
  - README_CN.md
---

<div align="center">
  # ⚡ Fusion-CLI
  <p>**一个 CLI，掌控整个 Fusion-MLX 本地 AI 生态。**</p>
  <p>*单一二进制文件管理模型、推理、知识库、基准测试、自动化和全部服务 — 全部基于 fusion-mlx。*</p>

<p>
  <a href="README.md">English</a> | **中文**
</p>
</div>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.80%2B-orange" alt="Rust">
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-brightgreen" alt="macOS">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License">
  <img src="https://img.shields.io/badge/Backend-fusion--mlx--only-important" alt="fusion-mlx">
  <img src="https://img.shields.io/badge/version-0.5.0-blue" alt="Version">
</p>

---

## 📋 概览

**Fusion-CLI** 是 Fusion-MLX 本地 AI 生态的统一命令行入口，提供单一二进制文件管理本地 AI 的所有环节：

- **模型管理** — 列出、拉取、转换、量化、删除 MLX 模型
- **推理** — 对话（SSE 流式）、单轮提示、代码分析、嵌入向量（均通过 fusion-mlx）
- **知识库** — 创建、导入、查询、管理 Fusion-KB 知识库
- **RAG 服务** — 启停 Fusion-RAG、语义搜索、知识库列表
- **基准测试** — 真实速度测试、内存分析、上下文压力测试、自动优化
- **服务控制** — 启停重启所有 Fusion 生态服务，真实进程管理
- **桌面自动化** — 运行 Fusion-Desk 模板、查看历史、停止任务
- **AI 代理** — 自然语言 + 工具调用（sandbox/ask/auto 权限级别）
- **TUI 仪表盘** — 交互式终端仪表盘，服务监控、模型列表、系统状态
- **Shell 补全** — 生成 bash/zsh/fish/elvish/powershell 补全脚本
- **初始化** — 一键环境搭建

### 核心设计理念

| 原则 | 实现 |
|------|------|
| **唯一后端** | 🔒 100% fusion-mlx — 不依赖 omlx、ollama、OpenAI |
| **完全离线** | 无遥测、无回传、无云 API |
| **macOS 原生** | Apple Silicon 优化，单二进制，无 Python/Node 依赖 |
| **可脚本化** | 每条命令支持 `--format=json` 程序化输出 |
| **生态统一** | 一个 CLI 统管：Desk、Code、KB、Bench、Model-Hub |
| **可配置 URL** | 所有服务 URL 从 `~/.fusion/config.toml` 读取，无硬编码 |
| **连接池** | 全局 `reqwest::Client` 持久连接，跨命令复用 |

---

## 🚀 快速开始

### 安装

独立安装（推荐 — 从 GitHub Releases 装到 `~/.fusion/bin` 持久路径，不依赖 FusionMLX 桌面应用的 shim）：

```bash
curl -fsSL https://raw.githubusercontent.com/dahai80/fusion-cli/main/install.sh | bash
```

`fusion version` / `fusion doctor` 会检测当前二进制是否运行在临时路径
（DMG 挂载卷 / app bundle / 临时目录）并给出修复提示。桌面应用的 CLI
shim 仅作为回退。

从源码构建：

```bash
# 克隆
git clone https://github.com/dahai80/fusion-cli.git
cd fusion-cli

# 构建（单二进制）
cargo build --release

# 安装到 PATH
cp target/release/fusion /usr/local/bin/

# 初始化环境
fusion init

# 验证
fusion --version
fusion doctor
```

### 基本用法

```bash
# 一键拉起全栈（预检 + supervisor 编排）
fusion up            # -d 后台模式立即返回；前台 Ctrl-C 逆序退出
fusion down

# 环境检查（含硬件基线；--fix 写入安全默认值）
fusion doctor

# 列出可用模型
fusion model list

# 拉取模型
fusion model pull llama3-8b-instruct-4bit

# 开始对话（默认 SSE 流式）
fusion chat --model=llama3-8b-instruct-4bit

# 基准测试（真实推理）
fusion bench speed --model=llama3-8b-instruct-4bit --runs=3

# AI 代理
fusion agent "列出模型并基准测试最快的那个" --model=llama3-8b-instruct-4bit

# 启动 TUI 仪表盘
fusion dashboard

# 监控服务状态（每 5 秒自动刷新）
fusion service status --watch=5

# JSON 输出
fusion model list --format=json

# Shell 补全
fusion completions zsh
```

---

## 📖 命令参考

### 全局命令

| 命令 | 说明 |
|------|------|
| `fusion version` | 显示所有生态组件版本信息 |
| `fusion doctor` | 完整环境诊断（系统、MLX、KB、ModelHub、RAG、Desk） |
| `fusion install <id>` | 从目录安装模块（git 克隆；`--with-deps` 执行语言引导） |
| `fusion list` | 列出目录模块及安装/运行状态 |
| `fusion init` | 初始化 Fusion 环境（目录、配置、健康检查） |
| `fusion completions <shell>` | 生成 Shell 补全脚本（bash/zsh/fish/elvish/powershell） |
| `fusion dashboard` | 启动交互式 TUI 仪表盘 |
| `fusion config list` | 查看所有配置 |
| `fusion config set <key> <value>` | 设置配置值 |
| `fusion log` | 查看实时日志 |
| `fusion log clear` | 清除所有日志 |

**全局参数**：`--offline`、`--verbose`、`--mlx-ctx`、`--mlx-cache`、`--no-gpu`、`--format=json`

### TUI 仪表盘（`fusion dashboard`）

交互式终端仪表盘，实时监控：

- **服务标签** — 服务状态、延迟、端口，仪表盘内启停
- **模型标签** — 已加载 MLX 模型列表
- **系统标签** — CPU、内存、温度、架构
- **日志标签** — 最近日志条目

| 按键 | 动作 |
|------|------|
| `1-4` | 切换标签 |
| `↑/↓` 或 `j/k` | 列表导航 |
| `r` | 强制刷新 |
| `s` | 启动选中服务 |
| `x` | 停止选中服务 |
| `q` / `Esc` | 退出仪表盘 |

### 模型管理（`fusion model`）

| 命令 | 说明 |
|------|------|
| `list` | 列出所有本地 MLX 模型 |
| `pull <name> [--mirror=URL]` | 下载模型（ModelHub API 或 huggingface-cli 回退） |
| `info <name>` | 显示模型详情（大小、量化、参数量） |
| `delete <name>` | 删除模型 |
| `clean` | 清理模型缓存 |
| `convert <source> --quant=4/8/fp16` | 通过 mlx_lm 转换第三方模型为 MLX 格式 |
| `quant <name> --target=4bit` | 通过 mlx_lm 重新量化已有 MLX 模型 |

### 推理（`fusion chat / run / code / embed`）

| 命令 | 说明 |
|------|------|
| `chat --model=<name>` | 交互式终端对话（SSE 流式） |
| `run --model=<name> --prompt="..."` | 单轮推理 |
| `code --model=<name> --file=path --task=explain` | 代码分析 |
| `embed --text="..." / --dir=path` | 为 Fusion-KB 生成嵌入向量 |

**通用参数**：`--ctx`、`--temperature`、`--top-p`、`--no-cache`、`--quiet`、`--timeout`、`--no-stream`

### AI 代理（`fusion agent`）

| 命令 | 说明 |
|------|------|
| `agent <prompt>` | 自然语言 + 自动工具调用 |
| `agent <prompt> --model=<name>` | 指定模型 |
| `agent <prompt> --permission=sandbox` | 仅只读工具 |
| `agent <prompt> --permission=ask` | 危险操作前询问（默认） |
| `agent <prompt> --permission=auto` | 完全自动 |

**可用工具**：`list_models`、`model_info`、`health`、`bench_speed`、`kb_query`、`service_status`、`model_pull`。sandbox 层仅放行只读工具（`list_models`、`model_info`、`health`、`kb_query`、`service_status`）；有副作用的工具（`bench_speed`、`model_pull`）在 sandbox 层被禁，在 `ask` 层需确认。

### 知识库（`fusion kb`）

| 命令 | 说明 |
|------|------|
| `list` | 列出所有知识库 |
| `create <name>` | 创建知识库 |
| `ingest <name> --path=<dir>` | 导入文档到知识库 |
| `query <name> --question="..."` | 语义搜索和问答 |
| `stat <name>` | 查看知识库统计 |
| `clear <name>` | 清空所有文档 |
| `delete <name>` | 删除知识库 |

### RAG 服务（`fusion rag`）

| 命令 | 说明 |
|------|------|
| `start [--port=11436]` | 启动 Fusion-RAG 服务 |
| `stop` | 停止 Fusion-RAG 服务 |
| `status` | 查看服务状态 + 嵌入可用性 |
| `search <kb_id> --query="..."` | RAG 语义搜索 |
| `list` | 列出所有 RAG 知识库 |

### 基准测试（`fusion bench`）

| 命令 | 说明 |
|------|------|
| `speed --model=<name> [--tokens=128] [--runs=1]` | 真实 token 生成速度测试 |
| `mem --model=<name>` | 内存 + MLX 服务器统计 |
| `ctx --model=<name> --max-ctx=8192 [--step=256]` | 上下文长度压力测试（真实推理） |
| `auto --model=<name>` | 自动参数优化（真实基准测试） |
| `report --model=<name> --output=report.md` | 导出真实数据基准报告 |
| `suite <model> [--suite=quick\|full\|quant-matrix] [--publish]` | 套件跑分：预热 + 3 轮实测（取中位数），JSON 产物落 `~/.fusion/bench/`，可选社区提交 |

### 服务控制（`fusion service`）

| 命令 | 说明 |
|------|------|
| `status [--watch=N]` | 查看所有服务状态（每 N 秒自动刷新） |
| `start [mlx/kb/modelhub/desk/rag/doc/all]` | 启动一个或所有服务 |
| `stop [mlx/kb/modelhub/desk/rag/doc/all]` | 停止一个或所有服务 |
| `restart [mlx/kb/modelhub/desk/rag/doc/all]` | 重启一个或所有服务 |
| `log [name] --lines=50` | 查看服务日志 |

### 桌面自动化（`fusion desk`）

| 命令 | 说明 |
|------|------|
| `list` | 列出自动化模板（API 或回退） |
| `run <name>` | 执行自动化模板 |
| `history [--limit=20]` | 查看任务执行历史 |
| `cron <name> --rule="0 21 * * *"` | 定时任务（持久化到 `~/.fusion/cron.json`） |
| `cron-list` | 列出已持久化的定时任务 |
| `cron-rm <name>` | 删除已持久化的定时任务 |
| `stop --task-id=<id>` | 停止运行中任务 |

### 文档服务（`fusion doc`）

| 命令 | 说明 |
|------|------|
| `start [--port=11449]` | 启动 Fusion-Doc 服务 |
| `stop` | 停止 Fusion-Doc 服务 |
| `status` | 查看 Fusion-Doc 服务状态 |
| `log [--lines=50]` | 查看 Fusion-Doc 日志 |

### 安全守护查询（`fusion guard`）

经 UDS（JSON-RPC 2.0，socket `/tmp/fusion-guard.sock`，可用 `FUSION_GUARD_SOCK` 覆盖）对 fusion-guard 守护进程发起只读查询。不做鉴权决策、不修改规则。

| 命令 | 说明 |
|------|------|
| `status` | ping 守护进程 — 存活、版本、规则 epoch |
| `rules` | 列出当前 guard 规则集 + epoch |
| `audit [--limit=20]` | 查看最近的审计事件 |

### 服务编排（`fusion net`）

经 UDS（JSON-RPC 2.0，socket `/tmp/fusion-sv.sock`，可用 `FUSION_SV_SOCKET` 覆盖）转发至 fusion-supervisor 守护进程。可选 token 鉴权经 `FUSION_SV_TOKEN`（注入 `params.token`）。守护进程未运行时退出码 3，提示 `fusion-sv daemon`。

| 命令 | 说明 |
|------|------|
| `up` | 启动所有受管服务 |
| `down` | 停止所有受管服务 |
| `status` | 列出所有服务状态 + 端口 |
| `restart <service>` | 重启指定服务 |
| `ping` | 探活 supervisor 守护进程 |

### 记忆服务（`fusion memory`）

对接 fusion-memory `fm-server` 的 HTTP 客户端（端口 11435，Bearer 鉴权）。公开端点（`healthz`、`version`）无需密钥；检索/写入/删除等操作需先 `fusion config set memory.api-key <key>`。

| 命令 | 说明 |
|---------|-------------|
| `status` | 服务存活 + API 版本 |
| `version` | fm-server API 版本 |
| `search <query> [--top-k=5]` | 语义检索记忆 |
| `count` | 记忆条目总数 |
| `get <id>` | 按 ID 取单条记忆 |
| `commit <content> [--scope=...]` | 写入一条记忆 |
| `consolidate` | 触发短期→长期巩固 |
| `delete <id>` | 删除记忆（强制 confirm） |
| `audit` | 查看记忆审计日志 |

### 评测服务（`fusion eval`）

对接 fusion-bench 服务的 HTTP 客户端（端口 11467，`/api/v1/*`）。与 `fusion bench speed/mem/ctx/auto`（本地直测 MLX）不同：`fusion eval` 查询评测服务端的任务、套件、结果、基线与质量门。

| 命令 | 说明 |
|---------|-------------|
| `status` | 服务健康状态 |
| `resources` | CPU/GPU/内存资源 |
| `tasks` | 任务列表 |
| `task <task_id>` | 任务详情 |
| `suites` | 套件列表 |
| `result <task_id>` | 评测结果 |
| `trend` | 结果趋势 |
| `baselines` | 基线列表 |
| `gates` | 质量门列表 |

---

## 🔧 架构

```
src/
├── main.rs              # 入口，CLI 框架（clap）
├── cmd/                 # 命令实现
│   ├── mod.rs
│   ├── version.rs       # fusion version
│   ├── doctor.rs        # fusion doctor
│   ├── init.rs          # fusion init (V0.2)
│   ├── completions.rs   # fusion completions (V0.2)
│   ├── dashboard.rs     # fusion dashboard (V0.2.1)
│   ├── log.rs           # fusion log
│   ├── model.rs         # fusion model（真实 pull/convert/quant）
│   ├── chat.rs          # fusion chat/run/code/embed（SSE 流式）
│   ├── kb.rs            # fusion kb
│   ├── bench.rs         # fusion bench（真实基准测试）
│   ├── service.rs       # fusion service（watch 模式 V0.2.1）
│   ├── rag.rs           # fusion rag
│   ├── doc.rs           # fusion doc（start/stop/status/log）
│   ├── desk.rs          # fusion desk（真实 API 调用）
│   ├── guard.rs         # fusion guard（UDS JSON-RPC status/rules/audit）
│   ├── net.rs           # fusion net（转发 fusion-supervisor UDS）
│   ├── memory.rs        # fusion memory（fm-server HTTP 客户端）
│   ├── benchsvc.rs      # fusion eval（fusion-bench HTTP 客户端）
├── service/             # 统一服务层
│   ├── mod.rs           # 全局 reqwest::Client + ServiceUrls + check_url()
│   ├── mlx.rs           # MLX 推理客户端（chat, stream, embed, bench, health）
│   ├── kb.rs            # Fusion-KB 客户端（list, query, health）
│   ├── modelhub.rs      # Model-Hub 客户端（list, search, download, health）
│   ├── rag.rs           # Fusion-RAG 客户端（search, health, list KBs）
│   ├── desk.rs          # Fusion-Desk 客户端（templates, tasks, history, stop, health）
│   ├── doc.rs           # Fusion-Doc 客户端（health check, status detail）
│   ├── gateway.rs       # Gateway 客户端（服务发现）（V0.2.1）
│   ├── guard.rs         # Guard UDS 客户端（JSON-RPC ping, rule.list, audit.list）
│   ├── sv.rs            # Supervisor UDS 客户端（JSON-RPC ping/status/up/down/restart）
│   ├── memory.rs        # fm-server 客户端（retrieve/commit/delete/audit, Bearer）
│   ├── benchsvc.rs      # fusion-bench 客户端（tasks/suites/results/gates/baselines）
│   └── health.rs        # 统一健康检查（check_all, check_all_with_latency）
├── tui/                 # TUI 仪表盘（V0.2.1）
│   ├── mod.rs           # 事件循环 + 终端设置
│   ├── app.rs           # App 状态机（标签页、选择、数据）
│   ├── ui.rs            # ratatui 渲染（服务、模型、系统、日志）
│   └── service_fetcher.rs # 后台数据获取（health, models, system info）
├── agent/               # AI 代理引擎（V0.2）
│   ├── mod.rs           # 代理循环 + 工具调用
│   ├── context.rs       # 上下文管理器（消息历史、裁剪）
│   ├── loop_engine.rs   # 循环统计追踪
│   └── permission.rs    # 权限级别（sandbox/ask/auto）
├── tools/               # 工具注册（V0.2）
│   └── mod.rs           # ToolExecutor + 内置工具
├── config/              # 全局配置管理
│   └── mod.rs           # FusionConfig: TOML 配置于 ~/.fusion/config.toml
└── utils/               # 日志、工具
    ├── mod.rs
    ├── logger.rs
    └── output.rs        # JSON 输出支持（V0.2）
```

### 服务 URL 配置

fusion-mlx 推理通过网关（`http://localhost:11432`，OpenAI 兼容 `/v1/*` 端点，需 `mlx.api_key`）。其他生态服务默认连接各自直连本地端口；网关当前仅代理 mlx 推理 API。

| 服务 | 默认 URL | 配置键 |
|------|----------|--------|
| fusion-mlx | `http://localhost:11432` | `mlx.base_url` |
| fusion-mlx API key | `fg-admin-key` | `mlx.api_key` |
| Fusion-KB | `http://localhost:11434` | `kb.base_url` |
| Model-Hub | `http://localhost:11444` | `modelhub.base_url` |
| Fusion-RAG | `http://localhost:11436` | `rag.base_url` |
| Fusion-Desk | `http://localhost:9000` | `desk.base_url` |
| Fusion-Doc | `http://localhost:11449` | `doc.base_url` |
| Fusion-Memory | `http://localhost:11435` | `memory.base_url` |
| Fusion-Memory 密钥 | _(无默认值)_ | `memory.api_key` |
| Fusion-Bench | `http://localhost:11467` | `bench.base_url` |
| Gateway | `http://localhost:11432` | `gateway.base_url` |

---

## 🚦 发布策略

`fusion` 二进制通过分阶段金丝雀 → beta → stable 渠道流水线发布，配备人工审核的晋升门禁与文档化的回滚流程。此为 CI/CD 层职责（GitHub Actions 发布工作流），非 CLI 源码。

- **渠道**：`stable`（`vX.Y.Z`）、`canary`（`canary-v…-日期-SHA`）、`beta`（`vX.Y.Z-beta.N`）。用户通过 `FUSION_RELEASE_CHANNEL` 或 Homebrew formula（`@stable` / `@canary` / `@beta`）选择渠道。
- **门禁**：CI 必须全绿；候选标签无未关闭的 `regression`/`bug` issue；`cargo deny` 通过；至少一名金丝雀用户报告 `fusion doctor` + `fusion audit verify` 干净。
- **回滚**：绝不移动标签 —— 通过切一个补丁回退标签向前回滚，并将分发渠道重新指向最近一个已知良好版本。

完整规范：[`docs/RELEASE_STRATEGY.md`](docs/RELEASE_STRATEGY.md)（英文）。

### 发布工作流（CI/CD）
- **CI 跨平台构建**（`.github/workflows/ci.yml`）：`build` 任务为 macOS + Linux 矩阵，每次 CI 全绿即上传 `fusion-darwin-arm64` / `fusion-linux-x86_64` 发布产物。
- **金丝雀**（`.github/workflows/release-canary.yml`）：`main` 的 CI 完成后触发，跨平台构建并发布预发布版，标签 `canary-v{版本}-{日期}-{SHA}`。
- **Stable/beta**（`.github/workflows/release.yml`）：推 `v*` / `v*-beta.*` 标签触发，在标签上跑全门禁，跨平台构建，附带 `Cargo.lock` 保证可复现，发布 GitHub Release（stable 正式版，beta 预发布）。

### 可观测性导出
- `fusion metrics export` —— Prometheus 0.0.4 文本 exposition 格式（6 计数器 + 延迟直方图），供 node_exporter textfile collector 采集。
- 告警规则与 SLO 规范：[`docs/ALERTING.md`](docs/ALERTING.md)（英文）（错误率、P95 延迟、熔断器开启、审计链断裂）。

### 集成测试
- `cargo test -- --ignored mlx_live` —— 3 个针对真实 fusion-mlx 实例 + 已加载模型的活体测试（健康/列表、对话补全、背压准入）。默认门禁不含（无需后端）。

---

## 🏢 企业运维

代码之外，企业生产还需运维/法务/支持交付件。以下以可执行脚本 + 文档形式随仓提供，运维直接跑：

- **规模化压测** —— `scripts/load_test.sh [并发] [持续秒] [模型]`：并发 worker 持续打 `fusion chat`，汇总请求/错误/延迟/RPS，校验 SLO（错误率 < 5%）。
- **监控栈** —— `deploy/prometheus-alertmanager/`：`docker-compose.yml`（Prometheus + Alertmanager + node_exporter + Grafana）、`prometheus.yml`、`rules/fusion-alerts.yml`、`alertmanager.yml`（通道待填）。接线见 [`docs/ALERTING.md`](docs/ALERTING.md)（英文）。
- **灾备备份** —— `scripts/backup.sh [保留份数]` 打包 `~/.fusion/`（config、KB、RAG、审计、metrics），校验完整性，轮转保留。恢复 + RPO/RTO 见 [`docs/BACKUP_DR.md`](docs/BACKUP_DR.md)（英文）。
- **SLA 与支持** —— [`docs/ENTERPRISE_SLA.md`](docs/ENTERPRISE_SLA.md)（英文）：可用性/延迟 SLO 分级、支持优先级/响应、升级路径、补救条款、客户责任。模板，按合同填写。
- **合规** —— [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md)（英文）：许可证清单（cargo deny 白名单）、安全审计 checklist、证据包命令、数据处理、签字表。
- **运维手册** —— [`docs/OPS_RUNBOOK.md`](docs/OPS_RUNBOOK.md)（英文）：部署拓扑（单机 + 多节点目标）、日常运维、按症状排查 SOP、值班升级、上线前 checklist。

### 企业就绪状态

| 层 | 状态 |
|----|------|
| fusion-cli（本仓） | ✅ v0.4.2 —— 10 阻塞 + 4 发布缺口已闭 + 审计链并发硬化 |
| 服务端 HA | ⏫ fusion-mlx#754 待修 —— 阻断多节点 HA SLA |
| 多租户隔离 | ⏫ fusion-gateway#150 待修 —— 阻断多租户 |
| 运维/法务/支持 | ✅ 交付件已随仓（上方脚本 + 文档） |

单租户/单节点企业部署现已可生产。多租户 HA 待 2 上游 issue 解决。

---

## 🛣️ 路线图

### V0.1 (MVP) ✅
- [x] 全局命令：version、doctor、config、log
- [x] 模型管理：list、pull、info、delete、clean、convert、quant
- [x] 推理：chat、run、code、embed（均通过 fusion-mlx）
- [x] 知识库：list、create、ingest、query、stat、clear、delete
- [x] 基准测试：speed、mem、ctx、auto、report
- [x] 服务控制：status、start、stop、restart、log
- [x] 桌面自动化：list、run、history、cron、stop
- [x] Rust 单二进制，无运行时依赖

### V0.2 ✅
- [x] 统一服务层（`src/service/`）替代废弃的 `ecosystem/`、`mlx_bind/`、`system/`
- [x] 全局 `reqwest::Client` 连接池
- [x] 可配置服务 URL（从 `config.toml` 读取）
- [x] 类型化服务 API（mlx、kb、modelhub、rag、desk、health）
- [x] SSE 流式支持（`chat_completion_stream`）
- [x] 真实 MLX 启停（通过 `~/claude-home/fusion-mlx/start.sh`）
- [x] RAG 服务集成（start/stop/status/search/list）
- [x] 真实基准测试（通过 MLX API `generate_tokens`）
- [x] 真实模型拉取（ModelHub API + huggingface-cli 回退）
- [x] 真实模型转换/量化（通过 `mlx_lm.convert`）
- [x] 真实 Desk 操作（API 调用、历史、停止）
- [x] 代理模式（自然语言 → 工具调用，权限级别）
- [x] 工具注册（list_models、model_info、health、bench_speed）
- [x] `--format=json` 全局输出模式
- [x] `fusion init` 一键搭建
- [x] `fusion completions` Shell 补全生成
- [x] 上下文管理器 + 消息裁剪
- [x] 循环统计追踪

### V0.2.1 ✅
- [x] TUI 仪表盘（`fusion dashboard`），基于 ratatui — 4 标签页：服务/模型/系统/日志
- [x] Gateway 集成（`src/service/gateway.rs`）— 服务发现 + 回退
- [x] 带延迟的服务健康检测（`check_all_with_latency`）
- [x] Watch 模式（`fusion service status --watch=N`）— 每 N 秒自动刷新
- [x] 仪表盘内服务启停（s/x 键）

### V0.3 ✅
- [x] `fusion memory` — fusion-memory fm-server 客户端（status/version/search/count/get/commit/consolidate/delete/audit）
- [x] `fusion eval` — fusion-bench HTTP 服务客户端（status/resources/tasks/suites/results/trend/baselines/gates）
- [x] `fusion cluster`/`fusion sync` 重写，直连 multi-node Master（11452），不再误连网关
- [x] 健康检查新增 Memory/Bench/MultiNode 探测
- [x] 配置段 `[memory]`/`[bench]`/`[multinode]`

### V0.3.5 — 企业级生产就绪 R2 ✅
- [x] 审计轨迹 (`~/.fusion/audit/audit.log`): 追加式 JSONL, `ts/actor/command/outcome/duration/detail`, 凭证自动脱敏, `fusion audit view/path`
- [x] 可观测性 metrics (`~/.fusion/metrics/metrics.json`): 请求/错误/模型拉取/KB入库/bench/服务操作 计数器 + 延迟直方图, `fusion metrics view/json/path` (JSON 导出供 Prometheus)
- [x] A1 ServiceUrls 收敛: 删除重复 `base_url()`/`stats_url()`, 集中 `ServiceUrls::mlx_base()`, 每次调用仅一次 `from_config()`
- [x] G1 `kb ingest` 明确提示 "尚未向量化" (完整向量化 → issue #18)
- [x] G2 `Agent` 帮助文本定位为 "只读助手" (不夸大写/编排能力)
- [x] 测试数 95 → 101; 全部门禁通过

### V0.3.4 — 产品审计整改 ✅
- [x] `fusion init` 生成随机 `/dev/urandom` API key（不再硬编码 `fg-admin-key`），config chmod 0600
- [x] 配置 schema 全面 `#[serde(default)]` 逐字段默认 + 迁移（`config_version` 0.3.4）+ 损坏配置备份 —— 拒绝静默回退，容忍部分 TOML
- [x] 路径穿越封死全部用户可控 URL 段（kb/rag/desk/modelhub/bench），统一 `validate_path_segment`
- [x] HTTP 错误可见性统一走 `json_or_error`（15+ 处裸 `resp.json()` + 3 处 `unwrap_or_default`）
- [x] 外部子进程（huggingface-cli/mlx_lm）启用 `kill_on_drop(true)` —— 超时真正 SIGKILL，无孤儿进程
- [x] `rag` pid/log 父目录 `.unwrap()` 改为 `ok_or_else` 报错
- [x] 文件日志分层（tracing-appender `~/.fusion/logs/fusion-cli.log`）与控制台并存，优雅降级
- [x] `service restart` 轮询 health-check 等待退出（替代写死 1s sleep 竞态）
- [x] `doctor` 新增生态服务（memory/bench/multinode/doc）+ 配置解析/版本/权限校验
- [x] KB 入库元数据记录真实成功数（非尝试数）
- [x] Bench sysinfo 用 `System::new()` + `refresh_memory()`（不再全量进程枚举）
- [x] 测试数 91 → 95（路径段校验）；全部门禁通过

### V0.3.3 — 安全与可靠性加固 ✅
- [x] `model pull` 路径穿越封死（repo-id 清洗 + canonicalize 前缀校验）
- [x] `config.toml` 权限收紧为 0600（内含网关 API key）
- [x] Agent 上下文对所有消息类型裁剪（token 预算上限，防窗口溢出）
- [x] SSE 非流式响应增量解析（不再整流缓冲，RSS 受控）
- [x] `service start/stop` 诚实区分 已启动/需人工
- [x] Bench JSON 纯净化 + `bench_auto` 真实上下文长度压测
- [x] 类型化 `check_url` 重试（4xx 不重试，瞬时错误指数退避）
- [x] TUI 系统信息复用单一 `System` 实例（不再每 tick 全量进程枚举）
- [x] 配置 mtime 缓存 + 保存即失效
- [x] 环境变量在 tokio runtime 前设置（无 `set_var` 竞态）
- [x] `check_named` 覆盖全部 9 服务；IPv6 安全的 `extract_port`
- [x] 清理死代码（`OutputFormat`、`check_all`、`ContextManager::clear`）；`LoopStats` 接入主循环
- [x] 测试数 71 → 91（风险路径覆盖：路径穿越、IPv6 端口、上下文裁剪）

### V0.4.3 — 单机定位 ✅
- [x] `v0.4.3-beta.1` RC 晋升稳定版
- [x] 移除 `fusion cluster`/`fusion sync` 及 multinode 服务客户端（#25）— 多节点操作改由 fusion-multi-node 自身工具承担
- [x] `MultinodeConfig` 仅保留向后兼容的配置解析

### V0.4（未来）
- [ ] 分布式节点管理（经 fusion-multi-node 工具，非本 CLI）
- [ ] 一键生态部署
- [ ] 完整 CI/CD 本地 AI 流水线
- [ ] 代理自修复循环
- [ ] MCP 协议支持

---

## 📄 许可证

Apache 2.0 许可证。详见 [LICENSE](LICENSE)。

---

<p align="center">
  **Fusion-CLI — 一个 CLI，掌控整个 Fusion-MLX 本地 AI 生态。**
</p>
<p align="center">
  用 ❤️ 和 Rust 🦀 构建
</p>
