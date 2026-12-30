# OpenAVA

Native open-source software for *Ausschreibung, Vergabe und Abrechnung* (AVA),
written in Rust.

> Status: early development. There is no application to use yet. See [docs/PLAN.md](docs/PLAN.md).

What exists so far is the core: LVs with titles and positions, exact price calculation,
a catalogue of reusable texts with dated prices, DIN 276 cost groups and checks. A small
invented example shows it:

    cargo run -p openava-core --example demo

OpenAVA is an independent project. It is not affiliated with RIB Software; iTWO is
mentioned in the plan only as a benchmark for features.

## Contribute

Bug reports, ideas and pull requests are welcome, in English or German. Start with
[docs/REPOSITORY.md](docs/REPOSITORY.md). Never attach real tenders, offers or client
data.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
