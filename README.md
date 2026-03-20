# SDD Navigator Service

`sdd-coverage` — a Rust HTTP service and CLI tool that scans codebases for `@req` annotations, cross-references them with `requirements.yaml` and `tasks.yaml`, computes coverage metrics, and serves results via REST API.

## Build

```bash
cargo build --release
```

## Setup

Enable the commit-message traceability gate (once per clone):

```bash
git config core.hooksPath .githooks
```

## CLI Usage

### Scan mode

```bash
./target/release/sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  [--tasks tasks.yaml] \
  [--strict]
```

`--strict` exits with code 2 if any requirement is uncovered or orphan references exist.

### Serve mode

```bash
./target/release/sdd-coverage serve \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  [--host 127.0.0.1] \
  [--port 4010]
```

## API Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | /healthcheck | Service health |
| GET | /stats | Aggregate coverage statistics |
| GET | /requirements | List requirements (filter by type, status; sort by id, updatedAt) |
| GET | /requirements/{requirementId} | Requirement detail with annotations and tasks |
| GET | /annotations | List annotations (filter by type, orphans) |
| GET | /tasks | List tasks (filter by status, orphans; sort by id, updatedAt) |
| POST | /scan | Trigger async re-scan |
| GET | /scan | Poll scan status |

## Verification

```bash
./scripts/self_check.sh
```

Or step by step:

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo build --release
./target/release/sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  --strict
```

## Supported Languages

`.rs`, `.ts`, `.js`, `.py`, `.go`, `.dart`

## Annotation Format

```rust
// @req SCS-SCAN-001
```

Test files are classified by path: `tests/`, `test/`, `test_*`, `*_test.*`, `*.test.*`, `*_spec.*`.
