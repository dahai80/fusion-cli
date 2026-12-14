---
name: Factory-ready task
about: PR-gate checklist template used across fusion-* repos (issue #51)
title: "[factory-ready] "
labels: factory-ready
assignees: ''
---

<!-- Factory-ready contract: an issue is only marked factory-ready when every
     gate below is verifiably green at merge time. Copy the checklist into the
     closing PR description and tick each item with evidence (link, command
     output, or CI run). -->

## Task

<!-- One paragraph: what changes and why. Link the driving spec/contract. -->

## Factory gate checklist (all must pass before merge)

- [ ] **Tests green** — full test suite passes locally and in CI (no skipped/ignored tests added without justification)
- [ ] **Port registry check** — `python scripts/check-ports.py` clean; any new/changed port is registered in `architecture/port-registry.yaml`
- [ ] **Docs updated** — README/README_CN/CHANGELOG/CLAUDE.md reflect the change; no doc drift
- [ ] **No secrets** — no credentials, tokens, API keys, or machine-specific paths in code, config examples, or logs
- [ ] **Contracts intact** — cross-repo contracts (JSON-RPC methods, payload schemas) unchanged or versioned; upstream issues filed for any drift
- [ ] **CI all-pass** — every CI check green on the PR head (no cancelled-then-ignored jobs)
- [ ] **Fail-visible** — new failure paths bail loudly; no silent fallbacks or swallowed errors

## Verification evidence

<!-- Paste command outputs / CI links here. -->
