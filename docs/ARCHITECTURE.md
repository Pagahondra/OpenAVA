# Architecture and decisions

What gets built in which order is in the [roadmap](../ROADMAP.md).

## Who it is for

First user: a contractor who offers work at a price. Two workflows matter:

1. **Own offer.** Write an LV from scratch or from the catalogue, price it, send
   it as a PDF offer.
2. **Answering a tender.** Import the client's X83, fill in prices, return an X84.

Writing tenders for others (X83 out) comes along with the first workflow. The
functional benchmark is RIB iTWO; code, texts and design are our own.

## Architecture

| Crate | Path | Responsibility | May depend on |
|---|---|---|---|
| `openava-core` | `core/` | SQLite storage, pricing, checks, proposals, DIN 276, GAEB XML, PDF | – |
| `openava-mcp` | `mcp/` | MCP server (stdio) for AI assistants | `core` |
| `openava-gui` | `gui/` | Native desktop interface (egui) | `core` |

`mcp` and `gui` never talk to SQLite directly and never depend on each other.
Both open the same database file, so the work of an assistant appears in the
running desktop application.

The directory is called `core`, the crate `openava-core`: a crate named `core`
would shadow Rust's own `core` library.

### How much Rust is possible

Measured on Linux, 2026-12-30, with throwaway builds:

| Part | Choice | C files compiled |
|---|---|---|
| Interface, GAEB XML, PDF, MCP | egui, roxmltree, krilla, rmcp | 0, system libraries are loaded at run time |
| Database, option A | SQLite through rusqlite | yes, SQLite itself |
| Database, option B | Turso 0.8.4, a SQLite rewrite in Rust | 1 (from its dependency `simsimd`) |

**Decision: option A for now.** Turso ran our schema correctly, but it locks the
file: a second process was refused while the first was writing. Desktop application
and MCP server are two processes. Its access from several processes is marked
experimental and it is not at 1.0 yet.

All SQL stays inside one module of `core`. Turso uses the SQLite file format, so
a later switch needs no data conversion. Switch when multi-process access is
stable and the C dependency is gone.

### Interface

- Views draw what `core` returned and collect what a click asks for; `app.rs` carries it out
  afterwards and reads everything again. No view changes data itself.
- A field stores itself when it is left. What `core` refuses stays visible in red until it
  is corrected or given up with Escape.
- Once per second the window asks SQLite whether another process has written, so proposals
  and changes of an assistant appear by themselves.
- `gui/tests/window.rs` uses the window like a person does. `gui/tests/layout.rs` looks at
  everything painted and fails if writing lies on top of other writing, in every view, window
  size and language. New views and dialogs are added there.
- `gui/tests/pictures.rs` renders the window to pictures, for looking at a change.

### Backup

- A backup (`store/backup.rs`) is a database in one file, made with `VACUUM INTO` beside the data and then copied to
  its place, so that a stick or network folder never holds half of one. It replaces an earlier file only when complete.
- Restoring reads the backup into a temporary database, brings it up to date, and checks pages, references, tables and
  columns. Only then are all data replaced in one step, also for other processes that have the file open.
- OpenAVA makes a copy by itself before a new version changes the format of the file and before restoring. It goes into
  the folder `Sicherungen` beside the database. If the copy fails, nothing is changed.

### The PDF offer

- `core/src/pdf/offer.rs` decides what is said, `sheet.rs` places it on pages, `write.rs` turns the
  finished pages into a file. The places are plain data, so tests can look at them without reading a PDF.
- Every word is shaped once; what was measured is what gets drawn.
- The file is PDF/A-2b, made for keeping, and contains its fonts. The same data always gives the same
  file, because its date is that of the offer.
- The font comes from the crate `ttf-noto-sans`. Characters it lacks are printed as `?`; the diameter sign
  `⌀` becomes `Ø`.
- Company and offer data live in the tables `company` and `offers`. A new offer suggests number, texts and
  client from earlier ones.

### GAEB tenders

- `core/src/gaeb/` turns a file into a `Tender`: `decode.rs` finds the character encoding, `read.rs` walks
  the XML, `text.rs` makes plain text of formatted text. Nothing is stored before a person has seen what was read.
- An imported LV is **locked**. `core` refuses every change except EP, surcharge percentage, cost group, the
  quantities the client left open and the gaps for the bidder. The table `tenders` holds the original file for the X84.
- Whatever OpenAVA shows differently or not at all becomes a **notice** with its OZ, shown before the import and
  kept in the check. Unknown elements are reported by name. What would lead to a wrong offer, such as a
  negative quantity, another currency or an OZ that occurs twice, is refused.
- **Zuschlagspositionen** (`MarkupItem`) follow the GAEB rules: a surcharge applies to the positions *before* it
  in its Titel (all, or those marked since the surcharge before), or to a list with quantities. Its base is the sum
  of the rounded GPs of positions that count, never of other surcharges. `boq_tree` works it out on every
  reading, so it cannot be out of date.
- **The X84** (`write.rs`) walks through the stored original file and fills in prices. Numbers, IDs and layout are
  the client's, because the client's program finds the prices by them; texts are not repeated, except what the
  bidder has filled in. A position without a price is marked `NotOffered`, a price of 0 is a price. The sum is
  added up along the client's structure and compared with that of the LV; if they differ, no file is written.
- **The X83** (`own.rs`) of an LV of one's own is written from the database, always in version 3.3. It has the cost
  groups as a catalogue, but no prices. A client's LV is not exported this way; others should get the client's file.
- Order comes from the file (`rank`), not from the numbers, because those need not have leading zeros.
- Files come from strangers: size, number of nodes and depth are limited, and DTDs with their entities are refused.

### Tests

The kinds of tests follow BIMCraft, as far as they apply here.

| Question | Where |
|---|---|
| Does it calculate and store correctly? | `core/tests/` by topic, amounts worked out by hand |
| Does a second, separate calculation agree after thousands of random edits? | `core/tests/hostile.rs` |
| Does anything panic or store nonsense, whatever is put in? | `core/tests/hostile.rs` |
| Does it stay quick with thousands of positions? | `speed.rs` in `core/tests/` and `gui/tests/` |
| Can a person work with the window? | `gui/tests/window.rs` |
| Does the PDF say everything, in the right place? | `core/tests/offer.rs`, read back with `pdftotext`; `core/src/pdf/tests.rs` |
| Is the PDF valid? | CI: `qpdf` for the structure, veraPDF for PDF/A-2b |
| Can an older file still be opened, does a backup bring everything back? | `core/tests/files.rs`, damaged ones in `hostile.rs` |
| Is a tender read completely, and are harmful or damaged files refused? | `core/tests/gaeb.rs`, invented files valid against the official schemas |
| Are the GAEB files we write correct? | `core/tests/x84.rs` and `x83.rs`, which also reads its files again; on Linux `xmllint` checks every file against the official schemas, fetched by `scripts/gaeb-schemas.sh` |
| Does writing overlap, are dialogs within reach, are colours readable? | `gui/tests/layout.rs`, `gui/src/theme.rs` |
| Does a package install, open its window, and leave the data alone when it goes? | workflow *Release* with `packaging/linux-check.sh`, `windows.sh` and `macos.sh` |
| Can private data slip through? | `scripts/test-private-data-check.sh` |
| Are scripts, workflows and the links in the guides sound? | CI, `core/tests/docs.rs` |

Still to come with the feature it belongs to: the MCP server fed with hostile calls.

## Working with AI

The assistant drafts, a person decides. An LV has contractual weight, so nobody
should have to guess which text or price came from a model.

```
assistant ──MCP──▶ change set (proposed) ──▶ review in the GUI ──▶ LV
                                             accept / reject,
                                             all or per position
```

- **Change sets.** Write tools store a proposal instead of altering the LV. One
  change set can hold a whole title with dozens of positions.
- **Reasons.** Each proposed change carries a short rationale and, for quantities
  and prices, its basis (drawing, catalogue, earlier LV, or plain estimate).
- **Origin.** Accepted positions remember that they came from an assistant until
  a person edits or confirms them. Unreviewed estimates show up in the checks.
- **No silent overwrites.** Rows carry a version. A proposal based on an outdated
  version is reported as a conflict.
- **History.** Every change is logged with actor and before/after values, which
  also provides undo.
- **Same rules for everyone.** Checks live in `core`; assistant and GUI see the
  same findings, with machine-readable codes the assistant can act on.
- **Provider-neutral.** OpenAVA contains no AI model and needs no API key. Any
  MCP client can connect. What an assistant reads goes to that assistant's provider.

### MCP tools

| Tool | Effect |
|---|---|
| `list_projects`, `get_boq`, `get_item` | read |
| `search_catalog` | find text modules with their prices |
| `search_items` | find comparable positions in earlier LVs |
| `search_cost_groups` | look up DIN 276 cost groups |
| `check_boq` | findings with code, severity and affected OZ |
| `propose_changes` | create, update or delete titles and positions as one change set |
| `propose_catalog_entries` | suggest new or changed text modules, also subject to review |
| `get_change_set` | see what was accepted or rejected |

## Catalogue (Leistungskatalog)

Texts and prices are written once and reused.

- An entry holds Kurztext, Langtext, unit, optional DIN 276 cost group and trade.
- **Prices with history:** each entry has dated prices with a source (own
  calculation, supplier, earlier offer). The newest one is the default.
- **Placeholders** in texts, for example `{Dicke} cm`, are filled on insertion.
- **Inserting copies.** An LV position remembers its catalogue entry, but later
  catalogue changes never alter an existing offer. A check reports outdated prices.
- **Both directions:** a position from any LV can be saved to the catalogue.
- No third-party texts are bundled. STLB-Bau and similar works are licensed.

## Schema changes still to come

Each feature adds its own migration:

- change sets (0.2): `change_sets`, `proposed_changes`, `change_log`; `version` and `origin`
  on `sections` and `items`

## Decisions

1. **No floating point for money.** Quantities, prices and amounts are types of their
   own over scaled integers, in memory as in SQLite.
   GP = quantity × EP, rounded half away from zero to whole cents per position;
   sums add the rounded GPs.
2. **X83 carries no prices.** Phase 83 is the *Angebotsaufforderung*. The official
   schema has no price elements for positions, so EP/GP stay out of the file.
   Prices appear in the application, in the PDF and in the X84 bid.
3. **GAEB rules are enforced on write**, not discovered on export: OZ characters
   and length (max. 14), at most 5 levels, text limits, lots only on the top level.
4. **Official schemas are not redistributed** because the gaeb.de download page
   states no licence for them. A script downloads them; the validation test uses
   them when present.
5. **Licence: MIT OR Apache-2.0**, the same as BIMCraft, so code can move between
   the two projects.
6. **Alternatives use GAEB's Zuordnungszahl**: a position and its alternatives share a group, the position
   has serial 0. Sums leave out alternatives and Bedarfspositionen without Gesamtbetrag; their GP is
   shown in brackets.
7. **i18n** is a compile-time catalogue: a message without a translation does not build.

## Prior art

[OpenConstructionERP](https://github.com/datadrivenconstruction/OpenConstructionERP)
(AGPL-3.0, Python/TypeScript, 278 modules) was reviewed for structure.

| Adopted as an idea | Deliberately different |
|---|---|
| Agents propose, people apply | One native binary, no server, no accounts |
| Origin and evidence for numbers | Evidence informs the reviewer, it does not block a proposal |
| Row versions, activity log | Three crates instead of a plugin system |
| Hand-made GAEB fixtures for hard cases | Validation against the official XSD |

Only concepts are used. Its code and data must not be copied into
OpenAVA, because the AGPL is not compatible with MIT/Apache-2.0.

BIMCraft (MIT OR Apache-2.0) is the model for the stack and for rules such as
"no `unwrap`, no `unsafe`, the UI is thin". Its code may be reused with attribution.
