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

## Private data: the rule above all others

Tenders, offers, client names, addresses and prices from real projects must never
reach GitHub. Read [docs/REPOSITORY.md](docs/REPOSITORY.md#private-data).

- Real documents stay outside this folder. Never copy them in, not even temporarily.
- Never repeat their contents in code, tests, docs, commit messages, branch names,
  issues, pull requests or comments. The hooks do not see text sent through `gh`.
- Invent test data from scratch. Do not anonymise real data.
- Before working with a real document, add its names to
  `~/.config/openava/private-terms.txt`.
- Never use `--no-verify` or `git add -f`, and never weaken the check to get something
  through. Entries in `.github/allowed-files.txt` need the maintainer's approval.
- When in doubt, stop and ask.

## Branches

`main` only changes through merged pull requests: branch, push, open a pull request,
wait for green CI, merge with a merge commit.

## Before committing

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
