# fusion-cli justfile (#51) — synced to the workspace root by `fusion justfile-sync`.
# Workspace root is not a git repo, so this file ships in fusion-cli and is
# copied out; edit here, then run `fusion justfile-sync`.

default:
    @just --list

build:
    cargo build --release

test:
    cargo test

fmt:
    cargo fmt --all

lint:
    cargo clippy --all-targets -- -D warnings

check: lint
    cargo fmt --all -- --check
    cargo test

up:
    fusion up

down:
    fusion down

doctor:
    fusion doctor

bench-load model concurrency="4" requests="16":
    fusion bench load {{model}} --concurrency {{concurrency}} --requests {{requests}} --json

clean:
    cargo clean
