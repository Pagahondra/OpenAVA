# Implementation plan

Status: **draft, awaiting approval.** No application code is written before the
open decisions at the end are settled.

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

"100 % Rust" applies to all code in this repository. The SQLite engine itself is
C and is compiled in through `rusqlite`.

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

### MCP tools (Phase 1)

| Tool | Effect |
|---|---|
| `list_projects`, `get_boq`, `get_item` | read |
| `search_items` | find comparable positions in earlier LVs (texts, prices) |
| `search_cost_groups` | look up DIN 276 cost groups |
| `check_boq` | findings with code, severity and affected OZ |
| `propose_changes` | create, update or delete titles and positions as one change set |
| `get_change_set` | see what was accepted or rejected |

### Schema additions this needs

Not yet part of `0001_initial.sql`: tables `change_sets`, `proposed_changes` and
`change_log`; columns `version` and `origin` on `sections` and `items`.

## Decisions

1. **No floating point for money.** Decimals in the API, scaled integers in SQLite.
   GP = quantity × EP, rounded half away from zero to whole cents per position;
   sums add the rounded GPs.
2. **X83 carries no prices.** Phase 83 is the *Angebotsaufforderung*. The official
   schema has no price elements for positions, so EP/GP stay out of the file.
   Prices appear in the application and in the PDF.
3. **GAEB rules are enforced on write**, not discovered on export: OZ characters
   and length (max. 14), at most 5 levels, text limits, lots only on the top level.
4. **Official schemas are not redistributed** because the gaeb.de download page
   states no licence for them. A script downloads them; the validation test uses
   them when present.
5. **i18n** is a compile-time catalogue: a message without a translation does not build.

## Prior art

[OpenConstructionERP](https://github.com/datadrivenconstruction/OpenConstructionERP)
(AGPL-3.0, Python/TypeScript, 278 modules) was reviewed for structure.

| Adopted as an idea | Deliberately different |
|---|---|
| Agents propose, people apply | One native binary, no server, no accounts |
| Origin and evidence for numbers | Evidence informs the reviewer, it does not block a proposal |
| Row versions, activity log | Three crates instead of a plugin system |
| Hand-made GAEB fixtures for hard cases | Validation against the official XSD |

Only concepts are used. Its code and data must not be copied while OpenAVA is
licensed MIT/Apache-2.0, because the AGPL does not permit that.

## Phase 1 – MVP

- [x] 1. Repository, workspace, SQLite schema, plan
- [ ] 2. `core`: storage, numbering, pricing, DIN 276 catalogue, checks
- [ ] 3. `core`: change sets, origin, change log
- [ ] 4. `core`: GAEB DA XML 3.2/3.3 X83 export, validated against the official XSD
- [ ] 5. `core`: PDF export
- [ ] 6. `mcp`: the tools above
- [ ] 7. `gui`: projects, LV table, position editor, proposal review, checks, exports

## Later phases

- **Phase 2:** GAEB import (X81–X84), X84 with prices, GAEB DA XML 3.4 (current
  since edition 2026-09), Bedarfs-, Alternativ- and Pauschalpositionen, free
  quantities, client address
- **Phase 3:** Mengenermittlung (REB 23.003), Preisspiegel, Vergabe
- **Phase 4:** Aufmaß, Abrechnung, Nachträge, Kostenermittlung per DIN 276

## Open decisions

1. **How assistants write:** proposals with review (planned above), or direct
   writes with undo.
2. **Licence:** MIT/Apache-2.0 (current files) allows closed derivatives. AGPL-3.0
   prevents them and would permit reuse of OpenConstructionERP code.
3. **First user:** tendering side (Planer/Bauherr, X83 out) as planned, or bidder
   side (X83 in, X84 out), which would move GAEB import into Phase 1.
