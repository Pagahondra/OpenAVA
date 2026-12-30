# Guide for AI coding assistants

OpenAVA is a native AVA application in Rust. Read [docs/PLAN.md](docs/PLAN.md)
before changing anything; it holds the architecture and the decisions.

## Rules

- `core` contains all logic. `mcp` and `gui` depend on `core`, never on each other,
  and never run SQL. All SQL lives in one module of `core`.
- No `unsafe`, and no `unwrap`, `expect` or `panic!` outside tests.
- New dependencies must be pure Rust. SQLite is the only exception.
- Never use `f32`/`f64` for quantities, prices or totals.
- Code, identifiers and technical docs are in English. User-facing text is German
  and goes through i18n. Keep German domain terms (LV, OZ, Titel, Los, EP, GP).
- Do not guess GAEB elements. Check them against the official XSD from gaeb.de.
- Do not copy code or data from AGPL projects such as OpenConstructionERP.
- Released migrations in `core/migrations/` are immutable; add a new file instead.
- Never commit databases, real tender documents or the GAEB schemas.

## Before committing

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
