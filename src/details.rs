use crate::Spellings;
use std::collections::{BTreeMap, BTreeSet};
use wikidata_lookup::{FieldError, FieldValues, Fields, Items, Qid, ReplyError, ValueLookup};

/// The field under which lookup answers carry the English rank labels of an item.
pub const RANK_FIELD: &str = "rank";
const RANK_LABEL: &str = r#"?item wdt:P105/rdfs:label ?value . FILTER(LANG(?value) = "en")"#;
const NAME_SELECTION: &str = "?item wdt:P225 ?key";
const TAXON_SELECTION: &str = "?item wdt:P225 []";

/// Whether a program wants the rank of each taxon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rank {
    /// The English label of the taxon rank (`P105`), kept only when exactly one is stated.
    Requested,
    /// No rank is looked up or returned.
    #[default]
    Omitted,
}

/// The rank and identifier properties a program wants for each taxon.
#[derive(Clone, Debug)]
pub struct Details {
    rank: Rank,
    properties: BTreeSet<String>,
    fields: Fields,
}

/// A Wikidata taxon that a name denotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taxon {
    /// The Wikidata item.
    pub item: Qid,
    /// The smallest spelling in byte order among those that found the item.
    pub name: String,
    /// The rank, when requested and stated exactly once.
    pub rank: Option<String>,
    /// Every value of each requested property, keyed by property.
    pub identifiers: FieldValues,
}

/// Which taxon a name denotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameAnswer {
    /// The spellings of the name found exactly one item.
    Matched(Taxon),
    /// The spellings found several items, listed in identifier order.
    Ambiguous(BTreeSet<Qid>),
    /// No spelling found an item.
    Unmatched,
}

/// What an item identifier denotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemAnswer {
    /// The item has a taxon name (`P225`).
    Taxon {
        /// The rank, when requested and stated exactly once.
        rank: Option<String>,
        /// Every value of each requested property, keyed by property.
        identifiers: FieldValues,
    },
    /// The item exists without a taxon name.
    NotTaxon,
    /// Wikidata has no such item.
    NotFound,
}

/// A lookup of the taxa that names denote, sent by the program with its own client.
#[derive(Clone, Debug)]
pub struct NameLookup<'lookup> {
    details: &'lookup Details,
    spellings: &'lookup [Spellings<'lookup>],
    lookup: ValueLookup<'lookup>,
}

/// A lookup of what item identifiers denote, sent by the program with its own client.
#[derive(Clone, Debug)]
pub struct ItemLookup<'lookup> {
    details: &'lookup Details,
    lookup: wikidata_lookup::ItemLookup<'lookup>,
}

impl Details {
    /// Requests the rank when `rank` says so, and every value of each of `properties`.
    ///
    /// # Errors
    ///
    /// Returns [`FieldError::Property`] for an identifier that is not `P` followed by digits,
    /// and [`FieldError::Duplicate`] for a property listed twice.
    pub fn new<'property>(
        rank: Rank,
        properties: impl IntoIterator<Item = &'property str>,
    ) -> Result<Self, FieldError> {
        let mut fields = Fields::default();
        if rank == Rank::Requested {
            fields.add_pattern(RANK_FIELD, RANK_LABEL)?;
        }
        let mut requested = BTreeSet::new();
        for property in properties {
            fields.add_property(property)?;
            requested.insert(property.to_owned());
        }
        Ok(Self {
            rank,
            properties: requested,
            fields,
        })
    }

    /// Decides which taxon a name denotes from the items found under each of its spellings.
    ///
    /// A spelling absent from `answers` found no item.
    #[must_use]
    pub fn decide(&self, spellings: &Spellings<'_>, answers: &BTreeMap<&str, Items>) -> NameAnswer {
        let mut names = BTreeMap::<Qid, &str>::new();
        for spelling in spellings.iter() {
            for &item in answers.get(spelling).into_iter().flat_map(Items::keys) {
                names
                    .entry(item)
                    .and_modify(|name| *name = (*name).min(spelling))
                    .or_insert(spelling);
            }
        }
        let mut candidates = names.into_iter();
        match (candidates.next(), candidates.next()) {
            (None, _) => NameAnswer::Unmatched,
            (Some((item, name)), None) => {
                let (rank, identifiers) = self.facts(
                    spellings
                        .iter()
                        .filter_map(|spelling| answers.get(spelling)?.get(&item)),
                );
                NameAnswer::Matched(Taxon {
                    item,
                    name: name.to_owned(),
                    rank,
                    identifiers,
                })
            }
            (Some((first, _)), Some((second, _))) => NameAnswer::Ambiguous(
                [first, second]
                    .into_iter()
                    .chain(candidates.map(|(item, _)| item))
                    .collect(),
            ),
        }
    }

    /// Decides what an item identifier denotes from its lookup answer.
    #[must_use]
    pub fn decide_item(&self, answer: &wikidata_lookup::ItemAnswer) -> ItemAnswer {
        match answer {
            wikidata_lookup::ItemAnswer::Selected(values) => {
                let (rank, identifiers) = self.facts(std::iter::once(values));
                ItemAnswer::Taxon { rank, identifiers }
            }
            wikidata_lookup::ItemAnswer::OutsideSelection => ItemAnswer::NotTaxon,
            wikidata_lookup::ItemAnswer::Unknown => ItemAnswer::NotFound,
        }
    }

    /// Prepares the lookup of every spelling in `spellings`.
    #[must_use]
    pub fn names<'lookup>(
        &'lookup self,
        spellings: &'lookup [Spellings<'lookup>],
    ) -> NameLookup<'lookup> {
        let keys = spellings.iter().flat_map(Spellings::iter);
        NameLookup {
            details: self,
            spellings,
            lookup: ValueLookup::new(keys, NAME_SELECTION, &self.fields),
        }
    }

    /// Prepares the lookup of `items`.
    #[must_use]
    pub fn items(&self, items: impl IntoIterator<Item = Qid>) -> ItemLookup<'_> {
        ItemLookup {
            details: self,
            lookup: wikidata_lookup::ItemLookup::new(items, TAXON_SELECTION, &self.fields),
        }
    }

    fn facts<'values>(
        &self,
        found: impl Iterator<Item = &'values FieldValues>,
    ) -> (Option<String>, FieldValues) {
        let mut ranks = BTreeSet::new();
        let mut identifiers = FieldValues::new();
        for values in found {
            for (field, field_values) in values {
                if field == RANK_FIELD {
                    if self.rank == Rank::Requested {
                        ranks.extend(field_values);
                    }
                } else if self.properties.contains(field) {
                    identifiers
                        .entry(field.clone())
                        .or_default()
                        .extend(field_values.iter().cloned());
                }
            }
        }
        let mut ranks = ranks.into_iter();
        let rank = match (ranks.next(), ranks.next()) {
            (Some(rank), None) => Some(rank.clone()),
            _ => None,
        };
        (rank, identifiers)
    }
}

impl NameLookup<'_> {
    /// The SPARQL query to send. Wikidata answers it in the SPARQL JSON results format.
    #[must_use]
    pub fn query(&self) -> &str {
        self.lookup.query()
    }

    /// Reads the reply to [`Self::query`], with one answer per name in the order given.
    ///
    /// # Errors
    ///
    /// Returns a [`ReplyError`] when the reply fails `wikidata-lookup`'s check, so no answer of
    /// an incomplete or inconsistent reply is used.
    pub fn parse(&self, reply: &serde_json::Value) -> Result<Vec<NameAnswer>, ReplyError> {
        let answers = self.lookup.parse(reply)?;
        Ok(self
            .spellings
            .iter()
            .map(|spellings| self.details.decide(spellings, &answers))
            .collect())
    }
}

impl ItemLookup<'_> {
    /// The SPARQL query to send. Wikidata answers it in the SPARQL JSON results format.
    #[must_use]
    pub fn query(&self) -> &str {
        self.lookup.query()
    }

    /// Reads the reply to [`Self::query`], with an answer for every requested item.
    ///
    /// # Errors
    ///
    /// Returns a [`ReplyError`] when the reply fails `wikidata-lookup`'s check, so no answer of
    /// an incomplete or inconsistent reply is used.
    pub fn parse(
        &self,
        reply: &serde_json::Value,
    ) -> Result<BTreeMap<Qid, ItemAnswer>, ReplyError> {
        Ok(self
            .lookup
            .parse(reply)?
            .into_iter()
            .map(|(item, answer)| (item, self.details.decide_item(&answer)))
            .collect())
    }
}
