# taxon-names

[![CI](https://github.com/commons-research/taxon-names/actions/workflows/rust.yml/badge.svg)](https://github.com/commons-research/taxon-names/actions/workflows/rust.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![docs.rs](https://img.shields.io/docsrs/taxon-names)](https://docs.rs/taxon-names)
[![crates.io](https://img.shields.io/crates/v/taxon-names.svg)](https://crates.io/crates/taxon-names)

The crates.io and docs.rs badges resolve after the first release.

`taxon-names` decides which Wikidata taxon a scientific name denotes. It takes and returns plain data, and the program sends the queries with its own client.

A name is looked up as written, trimmed, and, when it holds more than one word, also capitalised. Spaces stay as written. The items found under its spellings are pooled: one item is a match, several are ambiguous, and none leaves the name unmatched.

```rust
use std::collections::BTreeMap;
use taxon_names::{Details, NameAnswer, RANK_FIELD, Rank, Spellings, wikidata_lookup::Items};

let details = Details::new(Rank::Requested, ["P10585"])?;
let spellings = Spellings::new("quercus robur");
assert_eq!(spellings.iter().collect::<Vec<_>>(), ["quercus robur", "Quercus robur"]);

// Answers come from `details.names(..)` and its reply, or from a program's own snapshot.
let oak = Items::from([("Q165145".parse()?, BTreeMap::from([
    (RANK_FIELD.to_owned(), ["species".to_owned()].into()),
    ("P10585".to_owned(), ["4R5YN".to_owned()].into()),
]))]);
let answers = BTreeMap::from([("Quercus robur", oak)]);

let NameAnswer::Matched(taxon) = details.decide(&spellings, &answers) else {
    panic!("one item is a match");
};
assert_eq!((taxon.name.as_str(), taxon.rank.as_deref()), ("Quercus robur", Some("species")));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The rank is the English label of `P105`, kept only when exactly one is stated. Every value of each requested property is kept. [`Details::items`] looks up item identifiers, which answer a taxon, an item without a taxon name, or an unknown item. Every answer of the crate is a row of [`tests/cases.toml`](tests/cases.toml).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
