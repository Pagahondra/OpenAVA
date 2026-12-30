# OpenAVA roadmap

OpenAVA is native software for *Ausschreibung, Vergabe und Abrechnung* in Rust. This file says what is
missing and in which order it gets built. How it is built, and why that way, is in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); the rules every change follows are in [AGENTS.md](AGENTS.md).

There are no calendar dates. A release ships when its exit criteria are met. An item is ticked off
when it is merged to `main` with its tests.

## 1. Where it stands

Projects, LVs with Lose, Titel and positions, exact prices with VAT, a catalogue of texts with dated
prices, DIN 276 cost groups, checks and the offer as a PDF work, in a native window in German and
English. A tender in GAEB DA XML can be read, priced and answered with a GAEB file. There are packages for
Windows, macOS and Linux.

## 2. How the order was chosen

1. **The bidder first.** The first user is a contractor who sends out offers. What helps to write and send an
   offer comes before what a client or planner needs.
2. **Usable before broad.** One workflow from start to finish, installed from a package, is worth more
   than five that stop halfway.
3. **RIB iTWO is the benchmark for functions.** Code, texts and design are our own.
4. **AI proposes, a person decides.** Nothing an assistant writes counts before it is approved.
5. **Open formats.** Exports follow the official specifications and are checked against them.

## 3. Releases

### 0.1: The first usable offer

The goal is to answer a tender, or write an offer of one's own, and send it.

- [x] Storage, numbering, prices, checks and DIN 276 cost groups
- [x] Catalogue with placeholders and dated prices
- [x] Desktop window: projects, LV table, position editor, catalogue
- [x] **PDF offer**: letterhead, client, offer number and date, validity, opening and closing text, sums
      per Titel, VAT, page numbers
- [x] **GAEB import** of a tender (X83, versions 3.2 and 3.3). What OpenAVA cannot represent is named, never
      dropped silently
- [x] **Bedarfs- and Alternativpositionen**, because tenders contain them: priced, but not part of the sum
- [x] **Zuschlagspositionen** in a tender: the bidder names the percentage, the amount follows from the positions
      it applies to
- [x] **GAEB offer** (X84) in the structure and version of the client's file, checked against the official schemas
- [x] **GAEB export** of an LV of one's own (X83), without prices, for example for subcontractors
- [x] **A README worth looking at**, with pictures of the program
- [x] **Backup** of all data into one file, and restoring it
- [x] **Packages** for Windows, Linux and macOS with checksums, built from a version tag
- [x] **Flatpak that updates itself**: a signed repository of our own on GitHub Pages, filled by the release
      workflow, so that Discover and GNOME Software offer every new version
- [x] **A copy of the data** before a new version changes the format of the file

**Exit criteria**: an invented tender is imported, priced, and sent back as X84 and PDF without touching
another program; both GAEB files are valid against the official schemas; the packages start on a computer
without Rust; data of 0.1 can be opened by every later version.

### 0.2: The assistant

The goal is an LV drafted by an AI assistant and approved by a person.

- [ ] Change sets: an assistant's changes are proposals with reasons and origin
- [ ] Review in the window, for all changes at once or position by position
- [ ] Change log with undo
- [ ] MCP server with the tools described in [the architecture](docs/ARCHITECTURE.md#mcp-tools)
- [ ] Search for comparable positions in earlier LVs
- [ ] Import of tenders in the older GAEB 90 (`.d83`), as soon as there are files to test it with

**Exit criteria**: an assistant drafts a Titel with prices from the catalogue, a person accepts one part
and rejects the other, and undo restores the state before; no tool can change an LV without approval.

### 0.3: Calculation

The goal is an EP that is calculated instead of typed.

- [ ] Cost per position from wages, material, equipment and subcontractors
- [ ] Markups for overheads, risk and profit, for the whole LV or by type of cost
- [ ] Working hours per position and in total
- [ ] Breakdown of the EP (*EP-Aufgliederung*) where a tender asks for it
- [ ] Price requests to suppliers and comparison of their offers
- [ ] Catalogue import from Excel, CSV and earlier LVs
- [ ] Pauschal- and Zuschlagspositionen in LVs of one's own, Nachlass and Skonto

**Exit criteria**: changing the hourly wage updates every EP that depends on it, and the sum of all cost
types plus markups equals the offer to the cent.

### 0.4: Carrying out the job

- [ ] Order confirmation, and the ordered LV (X86) kept beside the offer
- [ ] Aufmaß per position
- [ ] Nachträge
- [ ] Progress and final invoices, as PDF and as XRechnung

### 1.0: Dependable for one company

- [ ] GAEB DA XML 3.4, and import of GAEB 2000 if anybody still needs it
- [ ] Updates from within the program on Windows and macOS
- [ ] A handbook in German
- [ ] A file format that stays readable, with a test for every released version

## 4. After 1.0

- Mengenermittlung according to REB 23.003 and data exchange for invoices (X31)
- Preisspiegel and awarding, for those who invite tenders
- Kostenermittlung according to DIN 276 over several LVs
- Several people working on the same data

## 5. Risks and decisions

- **GAEB in practice.** Files from other programs do not always follow the schema. Import has to
  tolerate that and say what it found. Test files are invented; experience with real ones is only
  written down as a rule, never as a file.
- **Imported LVs are contracts in the making.** Texts and quantities of a client's LV are locked, otherwise
  an offer could differ from the tender without anyone noticing.
- **Unsigned packages.** Windows and macOS warn about programs without a paid certificate. The first releases
  come without one, and the download page says so.

- **No Flathub for now.** It reaches more people, but refuses very young programs and packaging files written with AI,
  and wants to be told about AI-written code. A person has to prepare and submit that. Our own
  repository does the job.
- **The key that signs the repository** has to be kept offline as well. Without it every user would have to add the
  repository again.

## 6. Suggestions

Wishes are collected as [issues](https://github.com/Pagahondra/OpenAVA/issues). They appear here once they have
a release. Never attach real tenders, offers or client data.
