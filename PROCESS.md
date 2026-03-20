# Development Process

This service was implemented following Specification-Driven Development (SDD).

## Process Artifact

Implementation order followed CLAUDE.md steps:

1. `requirements.yaml` — 15 SCS-* requirements authored first
2. `Cargo.toml` + skeleton — compile gate before any logic
3. `src/error.rs` — error types defined before any code that produces errors
4. Scanner submodules in dependency order:
   - `requirements.rs` → `languages.rs` → `annotations.rs` → `tasks.rs` → `coverage.rs` → `mod.rs`
5. `src/service.rs` — in-memory state with tokio RwLock
6. API submodules: `models` absorbed into `model.rs`, `handlers.rs`, `routes.rs`, `mod.rs`
7. `src/cli.rs` — scan + serve modes sharing scanner
8. Fixtures created before tests
9. Tests written against fixtures; every test function carries `// @req` annotations
10. Self-hosting verification: strict scan of own `src/` + `tests/` passes with 100% coverage

## Key Decisions

- Language prefixes defined once in `scanner/languages.rs` (DRY)
- Scanner is pure: `scan_project()` returns `ScanData`, no side effects
- Fixtures at root `fixtures/` (not inside `tests/`) to avoid orphan annotations in self-hosting scan
- `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used)]` enforced by compiler
