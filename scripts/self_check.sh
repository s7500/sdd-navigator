#!/usr/bin/env bash
set -euo pipefail

cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo build --release
./target/release/sdd-coverage scan --requirements requirements.yaml --source ./src --tests ./tests --strict
