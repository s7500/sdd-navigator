#!/usr/bin/env bash
# @req SCS-SCAN-006
set -euo pipefail

echo "=== SDD Navigator Self-Check ==="

echo "0. Enabling commit-msg hook..."
git config core.hooksPath .githooks

echo "1. Formatting..."
cargo fmt --check

echo "2. Linting..."
cargo clippy -- -D warnings

echo "3. Tests..."
cargo test

echo "4. Release build..."
cargo build --release

echo "5. Self-hosting strict scan..."
./target/release/sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  --strict

echo "=== All checks passed ==="
