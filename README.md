<div align="center">

<img src="docs/images/icon.svg" width="112" alt="The OpenAVA icon: a house whose walls are an LV">

# OpenAVA

**Read the tender. Price it. Send the offer.**

Free, native software for *Ausschreibung, Vergabe und Abrechnung* (AVA), written in Rust.<br>
Freie AVA-Software für Betriebe, die Ausschreibungen bepreisen und Angebote schreiben.

[![CI](https://github.com/Pagahondra/OpenAVA/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Pagahondra/OpenAVA/actions/workflows/ci.yml)
[![License: MIT or Apache 2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-0b6a5b)](#license)
[![Rust](https://img.shields.io/badge/built%20with-Rust-0b6a5b)](https://www.rust-lang.org)
[![GAEB DA XML 3.2 and 3.3](https://img.shields.io/badge/GAEB%20DA%20XML-3.2%20%7C%203.3-0b6a5b)](#what-works-today)
[![Release](https://img.shields.io/github/v/release/Pagahondra/OpenAVA?label=release&color=0b6a5b)](https://github.com/Pagahondra/OpenAVA/releases/latest)
[![Status: early development](https://img.shields.io/badge/status-early%20development-b26a00)](ROADMAP.md)

<img src="docs/images/lv.png" width="100%" alt="An LV with Titel and positions, the selected position on the right and the sums below">

*An LV in OpenAVA. All data in the pictures is invented.*

[Install](#install) · [Pictures](#pictures) · [Why OpenAVA](#why-openava) · [What works today](#what-works-today) · [Build it](#build-it) · [Languages](#languages) · [Contribute](#contribute) · [Roadmap](ROADMAP.md)

</div>

## Install

| System | How |
|---|---|
| **Windows** 10 and 11 | `…-windows-x64.msi` from the [latest release](https://github.com/Pagahondra/OpenAVA/releases/latest). Where you may not install programs, unpack `…-portable.zip` and start `openava.exe`. |
| **macOS** 11 or later | `…-macos-universal.dmg` from the [latest release](https://github.com/Pagahondra/OpenAVA/releases/latest), then drag OpenAVA to the applications. |
| **Linux** | [Install the Flatpak](https://pagahondra.github.io/OpenAVA/), which your software centre keeps up to date. The release also has `.deb`, `.rpm`, `.AppImage`, an Arch package and an archive. |

Windows and macOS warn before the first start, because the files are not signed with a bought certificate. On Windows choose
*Weitere Informationen* and *Trotzdem ausführen*; on macOS allow OpenAVA under *Systemeinstellungen*, *Datenschutz &
Sicherheit*. `SHA256SUMS` in every release holds the checksums.

Everything you enter is kept in one file on your computer. Removing or updating OpenAVA leaves it alone. The Flatpak has a file
of its own; to move from another package, use *Daten*, *Sicherung speichern* and *wiederherstellen*.

## Pictures

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/import.png" alt="Dialog for reading a tender"><br><sub><b>Read a tender.</b> The client's GAEB file, and what needs attention before you start.</sub></td>
    <td width="50%" valign="top"><img src="docs/images/tender.png" alt="A tender with prices and Zuschlagspositionen"><br><sub><b>Price it.</b> Texts and quantities stay locked. Alternativ-, Bedarfs- and Zuschlagspositionen are marked.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/images/offer.png" alt="Dialog for the offer"><br><sub><b>Write the offer.</b> Number, validity and texts are suggested; you change what you like.</sub></td>
    <td valign="top"><img src="docs/images/pdf.png" alt="Two pages of an offer as a PDF"><br><sub><b>Send it.</b> A PDF with your letterhead and, for a tender, the GAEB file the client expects.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/images/catalogue.png" alt="The catalogue of texts and prices"><br><sub><b>Use it again.</b> A catalogue of your own texts, each with its prices and their dates.</sub></td>
    <td valign="top"><img src="docs/images/lv-dark.png" alt="The LV in dark colours"><br><sub><b>Light or dark.</b> One click at the top right.</sub></td>
  </tr>
</table>

## Why OpenAVA

- **For the one who bids.** From the client's file to the finished offer in one window. What a contractor needs comes first.
- **Exact to the cent.** Prices and quantities are never kept as rounded floating-point numbers, and every sum can be checked by hand.
- **Nothing gets lost quietly.** If a tender contains something OpenAVA cannot represent, it says so. Checks lead you to the position with the missing price or text.
- **Open formats.** The GAEB offer keeps the structure of the client's file, and our tests check it against the official schemas.
- **Your data stays with you.** One file on your computer. No account, no cloud, no subscription.
- **Native and light.** One Rust program for Windows, Linux and macOS, without a browser inside.
- **Made for AI, decided by people.** Planned next: an assistant drafts positions and prices, and nothing counts before you approve it.

## What works today

OpenAVA is in **early development**. You can answer a tender or write an offer of your own, but
GAEB files from other AVA programs have not been tried so far. Please compare the sums before you send an offer.

| Area | What you can do |
|---|---|
| **LV** | Lose, Titel and positions, edited in a table; Alternativ- and Bedarfspositionen; DIN 276 cost groups |
| **GAEB** | Reads tenders in GAEB DA XML 3.2 and 3.3 (X81 to X83), answers them as X84; saves your own LVs as X83 without prices |
| **Prices** | Sums per Titel, VAT, Zuschlagspositionen of a tender in percent |
| **Offer** | PDF with letterhead, logo, texts, sums and page numbers |
| **Catalogue** | Texts with placeholders such as `{Dicke}`, dated prices |
| **Backup** | All data in one file, and back; a copy is kept before a new version changes the format |
| **Checks** | Missing prices, texts and bidder's details, with a click to the position |

Next up is the assistant, whose proposals you approve one by one. The order is in the [roadmap](ROADMAP.md).

## Build it

With [Rust](https://rustup.rs) installed:

```sh
git clone https://github.com/Pagahondra/OpenAVA
cd OpenAVA
cargo run --release -p openava-gui
```

The first build takes a few minutes. If memory is short, add `-j 4`. Everything is kept in one file, on Linux
`~/.local/share/openava/openava.db`; `OPENAVA_DB` or a path as argument chooses another one.

## Languages

OpenAVA is made for German tenders. The program speaks German, the offers are German, and technical terms such as LV, OZ, Titel and
Einheitspreis stay German everywhere, also in the code and in this text. The button **DE** at the top right switches the labels of
the window to English, as a help for contributors.

We do not plan a full English version or any other language. If you would like one, you are welcome to build it: the terms, the
texts and their upkeep would be yours. The texts are in [gui/src/texts.rs](gui/src/texts.rs) and
[core/src/i18n.rs](core/src/i18n.rs); please open an [issue](https://github.com/Pagahondra/OpenAVA/issues) before you start.

## Contribute

Bug reports, ideas and pull requests are welcome, in English or German.

- [docs/REPOSITORY.md](docs/REPOSITORY.md): how the repository works, and how to send a change
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how OpenAVA is built, and why that way
- [AGENTS.md](AGENTS.md): the rules for every change, for people and for AI assistants

**Never attach real tenders, offers or client data.** Describe the problem, or invent an example that shows it.

## License

[Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option. Offers are set in Noto Sans by Google, which is
built into the program under the Apache License 2.0.

OpenAVA is an independent project. It is not affiliated with RIB Software; iTWO is mentioned in the documentation only as a benchmark
for features.
