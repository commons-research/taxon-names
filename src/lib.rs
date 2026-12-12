#![doc = include_str!("../README.md")]

mod details;

pub use details::{
    Details, ItemAnswer, ItemLookup, NameAnswer, NameLookup, RANK_FIELD, Rank, Taxon,
};
pub use wikidata_lookup;

/// The spellings under which a written taxon name is looked up, the trimmed name first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spellings<'name> {
    written: &'name str,
    capitalised: Option<String>,
}

impl<'name> Spellings<'name> {
    /// Trims `name` and, when it contains whitespace, adds its capitalised spelling if that differs.
    #[must_use]
    pub fn new(name: &'name str) -> Self {
        let written = name.trim();
        let mut characters = written.chars();
        let capitalised = characters
            .next()
            .filter(|_| written.contains(char::is_whitespace))
            .map(|first| {
                let mut capitalised = String::with_capacity(written.len());
                capitalised.extend(first.to_uppercase());
                capitalised.push_str(&characters.as_str().to_lowercase());
                capitalised
            })
            .filter(|capitalised| capitalised != written);
        Self {
            written,
            capitalised,
        }
    }

    /// Every spelling, the written one first.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.written).chain(self.capitalised.as_deref())
    }
}
