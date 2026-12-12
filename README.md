# taxon-names

[![CI](https://github.com/commons-research/taxon-names/actions/workflows/rust.yml/badge.svg)](https://github.com/commons-research/taxon-names/actions/workflows/rust.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![docs.rs](https://img.shields.io/docsrs/taxon-names)](https://docs.rs/taxon-names)
[![crates.io](https://img.shields.io/crates/v/taxon-names.svg)](https://crates.io/crates/taxon-names)

The crates.io and docs.rs badges resolve after the first release.

`taxon-names` holds the rules for matching scientific names to Wikidata taxa. It takes and returns plain data.

A name is looked up as written, trimmed, and, when it holds more than one word, also capitalised. Spaces stay as written.

```rust
use taxon_names::Spellings;

let spellings = Spellings::new(" quercus robur ");
assert_eq!(
    spellings.iter().collect::<Vec<_>>(),
    ["quercus robur", "Quercus robur"]
);
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
