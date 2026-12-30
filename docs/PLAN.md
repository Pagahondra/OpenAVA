# Implementation plan

## Architecture

| Crate | Path | Responsibility | May depend on |
|---|---|---|---|
| `openava-core` | `core/` | SQLite storage, pricing, checks, DIN 276, GAEB XML, PDF | – |
| `openava-mcp` | `mcp/` | MCP server (stdio) for AI assistants | `core` |
| `openava-gui` | `gui/` | Native desktop interface (egui) | `core` |

`mcp` and `gui` never talk to SQLite directly and never depend on each other.
Both open the same database file, so changes made by an assistant appear in the
running desktop application.

The directory is called `core`, the crate `openava-core`: a crate named `core`
would shadow Rust's own `core` library.

## Decisions

1. **No floating point for money.** Decimals in the API, scaled integers in SQLite.
   GP = quantity × EP, rounded half away from zero to whole cents per position;
   sums add the rounded GPs.
2. **X83 carries no prices.** Phase 83 is the *Angebotsaufforderung*. The official
   schema has no price elements for positions, so EP/GP stay out of the file.
   Prices appear in the application and in the PDF.
3. **GAEB rules are enforced on write**, not discovered on export: OZ characters
   and length (max. 14), at most 5 levels, text limits, lots only on the top level.
4. **Official schemas are not redistributed** because gaeb.de states no licence for
   them. A script downloads them; the validation test uses them when present.
5. **i18n** is a compile-time catalogue: a message without a translation does not build.
6. **MCP tools cannot delete.** Deleting stays a deliberate act in the GUI.

## Phase 1 – MVP

- [x] 1. Repository, workspace, SQLite schema, plan
- [ ] 2. `core`: storage, numbering, pricing, DIN 276 catalogue, checks
- [ ] 3. `core`: GAEB DA XML 3.2/3.3 X83 export, validated against the official XSD
- [ ] 4. `core`: PDF export
- [ ] 5. `mcp`: create, read, update and check positions
- [ ] 6. `gui`: projects, LV table, position editor, checks, exports

## Later phases

- **Phase 2:** GAEB import (X81–X84), X84 with prices, GAEB DA XML 3.4,
  Bedarfs-, Alternativ- and Pauschalpositionen, free quantities, client address
- **Phase 3:** Mengenermittlung (REB 23.003), Preisspiegel, Vergabe
- **Phase 4:** Aufmaß, Abrechnung, Nachträge, Kostenermittlung per DIN 276
