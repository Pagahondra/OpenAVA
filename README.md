# OpenAVA

Native open-source software for *Ausschreibung, Vergabe und Abrechnung* (AVA),
written in Rust.

> Status: early development. LVs can be written or read from a client's GAEB file, priced, checked
> and sent as an offer in PDF and GAEB. There are no packages to install yet. What comes next is in the [roadmap](ROADMAP.md).

What works so far, in a native window:

- projects and LVs with Lose, Titel and positions, edited in a table
- exact price calculation with VAT, sums per Titel
- a catalogue of reusable texts with placeholders and dated prices
- DIN 276 cost groups, and checks that lead to the position concerned
- tenders in GAEB DA XML (X81 to X83): texts and quantities stay locked, prices are filled in, and the
  offer goes back as X84
- the offer as a PDF with letterhead, logo, sums per Titel and VAT

## Try it

With [Rust](https://rustup.rs) installed:

    cargo run --release -p openava-gui

The first build takes a few minutes. If memory is short, add `-j 4`. The data is kept in
one file, on Linux `~/.local/share/openava/openava.db`; `OPENAVA_DB` or a path as argument
chooses another one. The interface is German; the button at the top right switches to English.

OpenAVA is an independent project. It is not affiliated with RIB Software; iTWO is
mentioned in the documentation only as a benchmark for features.

## Contribute

Bug reports, ideas and pull requests are welcome, in English or German. Start with
[docs/REPOSITORY.md](docs/REPOSITORY.md). Never attach real tenders, offers or client
data.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Offers are set in Noto Sans by Google, which is built into the program under the Apache License 2.0.
