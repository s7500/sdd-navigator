# sdd-coverage

Rust service and CLI for Specification-Driven Development (SDD) traceability coverage.

## What It Does

- Scans a project for `@req <REQUIREMENT_ID>` annotations.
- Loads `requirements.yaml` and `tasks.yaml`.
- Computes per-requirement coverage (`covered` / `partial` / `missing`).
- Detects orphan annotations and orphan tasks.
- Exposes scan results through a REST API.

## Contract Source

API behavior is defined by the OpenAPI contract:

- [spec/sdd-coverage-api.yaml](spec/sdd-coverage-api.yaml)

## Build

```bash
cargo build
```

## Run (CLI)

```bash
cargo run -- scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests
```

Strict mode (non-zero exit on uncovered requirements or orphan references):

```bash
cargo run -- scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  --strict
```

## Run (HTTP Server)

```bash
cargo run -- serve --host 127.0.0.1 --port 4010
```

Optional path overrides:

```bash
cargo run -- serve \
  --requirements requirements.yaml \
  --tasks tasks.yaml \
  --source ./src \
  --tests ./tests
```

## Deterministic Checks

All checks used for submission:

```bash
./scripts/self_check.sh
```

Equivalent manual sequence:

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo build --release
./target/release/sdd-coverage scan --requirements requirements.yaml --source ./src --tests ./tests --strict
```

## Repository Notes

- `requirements.yaml` is the service specification (single source of truth).
- `tasks.yaml` links work items to requirement IDs.
- `fixtures/` contains integration-test sample project inputs.
- `tests/` includes scanner/API tests and traceability checks.
