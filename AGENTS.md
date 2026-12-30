# Guide for AI coding assistants

OpenAVA is a native AVA application in Rust. Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
before changing anything; it holds the architecture and the decisions. What comes next is in
[ROADMAP.md](ROADMAP.md): tick off an item in the pull request that finishes it.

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

## Tests grow with the code

- A feature comes with its tests in the same pull request, including wrong input and
  the limits. What cannot be tested automatically is named in the pull request.
- A bug first gets a test that shows it, then the fix.
- Test through the public interface where possible: `core/tests/` by topic. Unit tests
  beside the code are for small, tricky functions such as number parsing.
- Tests check results a person can verify, such as amounts worked out by hand, not
  whatever the code happens to return.
- A new function of `Store` is added to `core/tests/hostile.rs`, which feeds it everything
  that could break it. Whatever has to cope with large LVs is added to the `speed.rs` tests.
- A new view or dialog is added to `gui/tests/layout.rs`, which finds overlapping writing.
  Render it with `gui/tests/pictures.rs` and look at it before finishing.
- Exports are checked against their official format, not only against our own reader.
- Changes to the hooks or the private data check are covered by
  `scripts/test-private-data-check.sh`.
- Docs that a change makes wrong are corrected in the same pull request.

## Before committing

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    scripts/test-private-data-check.sh    # after changing hooks or scripts
