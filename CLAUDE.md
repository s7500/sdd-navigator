# CLAUDE.md — SDD Navigator Service

## Project Identity

SDD Navigator Service (`sdd-coverage`) — a Rust HTTP service and CLI tool that scans codebases for `@req` annotations, cross-references them with `requirements.yaml` and `tasks.yaml`, computes coverage metrics, and serves results via REST API.

API spec: `sdd-coverage-api.yaml` (OpenAPI 3.0.3, version 3.0.0).

## Methodology

This project follows **Specification-Driven Development (SDD)**. Four pillars govern every decision:

1. **Traceability** — every behavioral change traces to a requirement via `@req` annotations in code, tests, and commit messages
2. **DRY** — every fact has one authoritative source; types derive from the API spec, not duplicated
3. **Deterministic Enforcement** — every check that can be scripted MUST be scripted; AI fills judgment gaps
4. **Parsimony** — minimum representation preserving full semantics; no filler, no redundant comments

Reference: https://blog.rezvov.com/posts/specification-driven-development-four-pillars

## Build & Verify Commands

```bash
cargo fmt --check          # formatting
cargo clippy -- -D warnings  # lint — zero warnings policy
cargo test                 # unit + integration
cargo build --release      # release binary

# Self-hosting check (service scans its own codebase):
./target/release/sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  --strict
```

All five commands MUST pass before any commit.

## Git Hooks

Enable the commit-message traceability check (one-time per clone):

```bash
git config core.hooksPath .githooks
```

The `commit-msg` hook rejects commits whose message does not contain a requirement ID matching `[SCS-XXX-NNN]`.

## Code Conventions

- `#![forbid(unsafe_code)]` in `main.rs` and `lib.rs`
- `#![deny(clippy::unwrap_used)]` — no `.unwrap()`; use `?`, `.context()`, or explicit match
- Error handling via `anyhow::Result` in binary, `thiserror` for library error types
- No `.clone()` to bypass borrow checker without justification
- Commit format: `feat(scope): description [REQ-ID]` or `fix(scope): description [REQ-ID]`

## Architecture

```
sdd-coverage/
├── CLAUDE.md                    # this file
├── Cargo.toml
├── requirements.yaml            # source of truth for service requirements
├── tasks.yaml                   # work items linked to requirements
├── spec/
│   └── sdd-coverage-api.yaml    # OpenAPI 3.0.3 spec (authoritative API contract)
├── fixtures/                    # test fixture projects
│   ├── valid_project/           # happy path fixture
│   │   ├── requirements.yaml
│   │   ├── tasks.yaml
│   │   └── src/
│   ├── empty_project/           # edge case: no annotations
│   ├── malformed_yaml/          # edge case: broken YAML
│   ├── orphan_annotations/      # edge case: refs to non-existent reqs
│   └── mixed_languages/         # .rs, .ts, .py, .go, .js, .dart files
├── src/
│   ├── main.rs                  # CLI + HTTP entrypoint
│   ├── lib.rs                   # re-exports
│   ├── scanner/
│   │   ├── mod.rs
│   │   ├── requirements.rs      # @req SCS-SCAN-001 — parse requirements.yaml
│   │   ├── tasks.rs             # @req SCS-SCAN-007 — parse tasks.yaml
│   │   ├── annotations.rs       # @req SCS-SCAN-002 — find @req in source files
│   │   ├── coverage.rs          # @req SCS-SCAN-003 — compute coverage metrics
│   │   └── languages.rs         # comment patterns per language, defined ONCE
│   ├── api/
│   │   ├── mod.rs
│   │   ├── routes.rs            # endpoint wiring
│   │   ├── handlers.rs          # request handlers — thin, delegate to scanner
│   │   └── models.rs            # HTTP response types — Serialize only
│   └── cli.rs                   # CLI argument parsing (clap)
├── tests/
│   ├── scanner_test.rs          # unit: YAML parsing, annotation scanning
│   ├── coverage_test.rs         # unit: coverage calculation
│   └── api_test.rs              # integration: HTTP endpoints
├── README.md
└── PROCESS.md                   # AI development process artifact
```

## Implementation Order

Follow this sequence. Each step must compile and pass tests before proceeding.

### Step 1: Write `requirements.yaml`

Create at minimum 8 requirements for the service itself. ID format: `SCS-{DOMAIN}-{NNN}`.

Required coverage:

| ID | Domain | Title |
|----|--------|-------|
| SCS-SCAN-001 | SCAN | Parse requirements.yaml — validate id + title fields |
| SCS-SCAN-002 | SCAN | Scan @req annotations across .rs, .ts, .js, .py, .dart, .go |
| SCS-SCAN-003 | SCAN | Compute per-requirement coverage (covered/partial/missing) |
| SCS-SCAN-004 | SCAN | Detect orphan annotations |
| SCS-SCAN-005 | SCAN | Detect orphan tasks |
| SCS-API-001 | API | Serve requirements list with filtering and sorting |
| SCS-API-002 | API | Serve requirement detail with linked annotations and tasks |
| SCS-API-003 | API | Aggregate stats endpoint |
| SCS-ERR-001 | ERR | No panics under any input — missing files, malformed YAML, permissions |
| SCS-SELF-001 | SELF | Self-hosting: service scans its own codebase successfully |

Each requirement MUST have a `description` field with MUST/SHOULD directive.

### Step 2: Scanner Core

Implement in order:
1. `scanner/requirements.rs` — YAML parsing with serde, validate required fields
2. `scanner/languages.rs` — define comment prefixes per extension ONCE (DRY)
3. `scanner/annotations.rs` — recursive file walk, regex for `@req {ID}`, classify impl vs test by path
4. `scanner/tasks.rs` — parse tasks.yaml
5. `scanner/coverage.rs` — join requirements + annotations + tasks, compute status per requirement

Test classification rules (a file is "test" if):
- Path contains `/tests/` or `/test/`
- Filename matches `test_*`, `*_test.*`, `*.test.*`, `*_spec.*`

Coverage status:
- **covered** = has at least one impl annotation AND at least one test annotation
- **partial** = has impl annotations but no test annotations
- **missing** = no annotations at all

### Step 3: REST API

HTTP framework: `axum` (preferred) or `actix-web`.

Endpoints per `sdd-coverage-api.yaml`:

| Method | Path | Operation | Response |
|--------|------|-----------|----------|
| GET | /healthcheck | healthcheck | 200 |
| GET | /stats | getStats | 200 |
| GET | /requirements | listRequirements | 200 |
| GET | /requirements/{requirementId} | getRequirement | 200, 404 |
| GET | /annotations | listAnnotations | 200 |
| GET | /tasks | listTasks | 200 |
| POST | /scan | triggerScan | 202 |
| GET | /scan | getScanStatus | 200 |

Query parameters — implement exactly as specified in the YAML:
- `/requirements` — `type` (FR|AR), `status` (covered|partial|missing), `sort` (id|updatedAt), `order` (asc|desc)
- `/annotations` — `type` (impl|test), `orphans` (bool)
- `/tasks` — `status` (open|in_progress|done), `orphans` (bool), `sort` (id|updatedAt), `order` (asc|desc)

Response models MUST match API spec schemas. Define once in `api/models.rs`, derive `Serialize`.

### Step 4: Tests

Every test function MUST carry `// @req SCS-XXX-NNN` annotation.

Unit tests:
- YAML parsing: valid, missing fields, malformed
- Annotation scanning: one file per supported language
- Coverage calculation: all three statuses, orphans
- Filtering and sorting logic

Integration tests:
- Use fixture directories under `tests/fixtures/`
- Spawn test HTTP server, call endpoints, assert JSON responses
- Cover: happy path, empty project, orphan detection, filtering, 404 for unknown requirement

Edge cases:
- Empty requirements.yaml
- requirements.yaml missing entirely
- Annotations referencing deleted requirements
- Tasks referencing deleted requirements
- Binary files in source directory (must not crash)
- Deeply nested directory structures

### Step 5: CLI Mode

Binary supports two modes:

```bash
# CLI scan mode — prints results to stdout
sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  [--strict]  # exit code 1 if coverage < 100% or orphans exist

# HTTP server mode
sdd-coverage serve \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  [--port 4010]
```

Use `clap` for argument parsing.

### Step 6: Self-Hosting Verification

Ensure the service's own `src/` and `tests/` contain `@req SCS-*` annotations that trace back to `requirements.yaml`. Running the scanner on itself MUST produce non-zero coverage with no orphans.

## Key Dependencies (Cargo.toml)

```toml
[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_yaml = "0.9"
serde_json = "1"
regex = "1"
walkdir = "2"
clap = { version = "4", features = ["derive"] }
anyhow = "1"
thiserror = "2"
chrono = { version = "0.4", features = ["serde"] }
tracing = "0.1"
tracing-subscriber = "0.3"
tower-http = { version = "0.6", features = ["cors"] }

[dev-dependencies]
reqwest = { version = "0.12", features = ["json"] }
tokio-test = "0.4"
tempfile = "3"
```

Keep dependencies minimal. Justify each addition. Do NOT add dependencies speculatively.

## DRY Enforcement

- Language comment patterns: defined once in `scanner/languages.rs`, consumed everywhere
- API response types: defined once in `api/models.rs`, matching spec schemas
- Requirement ID regex pattern: defined once as a constant
- Test path classification: one function, reused in scanner and test utilities
- Scanner core: shared between CLI mode and HTTP handlers — scanner returns data structures, presentation layer (CLI stdout / JSON HTTP) is separate

## Error Handling

- `thiserror` for domain errors (`ScanError`, `ParseError`)
- `anyhow` for application-level propagation in `main`
- File I/O errors: wrap with path context (`anyhow::Context`)
- YAML parse errors: include filename and line number
- Missing files: return descriptive error, not panic
- Permission errors: log warning, skip file, continue scan
- Unknown file extensions: silently skip (not a supported language)
- All API error responses follow the `Error` schema: `{ "error": "string", "message": "string" }`

## What Claude Code Should NOT Do

- Do NOT generate code without a `@req` annotation linking to a requirement
- Do NOT duplicate type definitions — derive from one source
- Do NOT use `.unwrap()`, `.expect()` in library code — handle errors explicitly
- Do NOT add `unsafe` blocks — `#![forbid(unsafe_code)]` is active
- Do NOT write comments that restate what the code does — parsimony
- Do NOT create abstractions before they are needed — no premature generalization
- Do NOT skip tests — every requirement needs at least one test
- Do NOT hardcode comment prefixes per scan function — use the language registry

## Verification Checklist (Run Before Every Commit)

```bash
cargo fmt --check && \
cargo clippy -- -D warnings && \
cargo test && \
cargo build --release && \
./target/release/sdd-coverage scan \
  --requirements requirements.yaml \
  --source ./src \
  --tests ./tests \
  --strict
```

If any command fails, fix before committing. The commit message MUST reference a requirement ID.
