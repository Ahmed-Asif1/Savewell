# Savewell single-command verification harness (`just check`)

default:
    @just --list

check: fmt-check wasm-check clippy test ui-build

fmt-check:
    cargo fmt --all -- --check

wasm-check:
    cargo check -p savewell-core --no-default-features

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace

ui-build:
    npm --prefix ui run build

release: ui-build
    cargo build --release -p savewell-cli -p savewell-desktop

package: release
    powershell -ExecutionPolicy Bypass -File scripts/package-release.ps1
