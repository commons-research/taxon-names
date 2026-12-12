use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use taxon_names::{
    Details, ItemAnswer, NameAnswer, RANK_FIELD, Rank, Spellings, Taxon,
    wikidata_lookup::{self, FieldValues, Items, Qid},
};

type Values = BTreeMap<String, BTreeSet<String>>;

#[derive(Deserialize)]
struct Table {
    spelling: Vec<SpellingRow>,
    name: Vec<NameRow>,
    item: Vec<ItemRow>,
    details: Vec<DetailsRow>,
    names_reply: Vec<NamesReplyRow>,
    items_reply: Vec<ItemsReplyRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpellingRow {
    name: String,
    spellings: Vec<String>,
}

#[derive(Deserialize)]
struct NameRow {
    row: String,
    name: String,
    rank: RankOption,
    properties: Vec<String>,
    found: Vec<Found>,
    #[serde(flatten)]
    expected: NameExpected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Found {
    spelling: String,
    item: String,
    #[serde(default)]
    ranks: BTreeSet<String>,
    #[serde(default)]
    identifiers: Values,
}

#[derive(Deserialize)]
struct NameExpected {
    answer: String,
    item: Option<String>,
    taxon_name: Option<String>,
    taxon_rank: Option<String>,
    identifiers: Option<Values>,
    candidates: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemRow {
    row: String,
    item: String,
    rank: RankOption,
    properties: Vec<String>,
    found: String,
    #[serde(default)]
    ranks: BTreeSet<String>,
    #[serde(default)]
    identifiers: Values,
    answer: String,
    taxon_rank: Option<String>,
    taxon_identifiers: Option<Values>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DetailsRow {
    row: String,
    properties: Vec<String>,
    refused: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamesReplyRow {
    row: String,
    query: String,
    reply: String,
    recorded: String,
    user_agent: String,
    names: Vec<String>,
    rank: RankOption,
    properties: Vec<String>,
    answers: Vec<NameExpected>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemsReplyRow {
    row: String,
    query: String,
    reply: String,
    recorded: String,
    user_agent: String,
    items: Vec<String>,
    rank: RankOption,
    properties: Vec<String>,
    answers: Vec<ItemExpected>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemExpected {
    item: String,
    answer: String,
    taxon_rank: Option<String>,
    taxon_identifiers: Option<Values>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RankOption {
    Requested,
    Omitted,
}

impl From<RankOption> for Rank {
    fn from(option: RankOption) -> Self {
        match option {
            RankOption::Requested => Rank::Requested,
            RankOption::Omitted => Rank::Omitted,
        }
    }
}

fn table() -> Table {
    toml::from_str(include_str!("cases.toml")).expect("cases.toml is a valid case table")
}

fn qid(text: &str) -> Qid {
    text.parse().expect("the case table holds valid QIDs")
}

fn details(rank: RankOption, properties: &[String]) -> Details {
    Details::new(rank.into(), properties.iter().map(String::as_str))
        .expect("the case table requests valid properties")
}

fn field_values(ranks: &BTreeSet<String>, identifiers: &Values) -> FieldValues {
    let mut values = identifiers.clone();
    if !ranks.is_empty() {
        values.insert(RANK_FIELD.to_owned(), ranks.clone());
    }
    values
}

fn expected_name(expected: &NameExpected) -> NameAnswer {
    match expected.answer.as_str() {
        "matched" => NameAnswer::Matched(Taxon {
            item: qid(expected
                .item
                .as_deref()
                .expect("a matched row names its item")),
            name: expected
                .taxon_name
                .clone()
                .expect("a matched row names its taxon"),
            rank: expected.taxon_rank.clone(),
            identifiers: expected.identifiers.clone().unwrap_or_default(),
        }),
        "ambiguous" => NameAnswer::Ambiguous(
            expected
                .candidates
                .iter()
                .flatten()
                .map(|item| qid(item))
                .collect(),
        ),
        "unmatched" => NameAnswer::Unmatched,
        other => panic!("unknown name answer {other:?}"),
    }
}

fn expected_item(answer: &str, rank: Option<&String>, identifiers: Option<&Values>) -> ItemAnswer {
    match answer {
        "taxon" => ItemAnswer::Taxon {
            rank: rank.cloned(),
            identifiers: identifiers.cloned().unwrap_or_default(),
        },
        "not a taxon" => ItemAnswer::NotTaxon,
        "not found" => ItemAnswer::NotFound,
        other => panic!("unknown item answer {other:?}"),
    }
}

fn candidate_order(answer: &NameAnswer) -> Option<Vec<Qid>> {
    match answer {
        NameAnswer::Ambiguous(candidates) => Some(candidates.iter().copied().collect()),
        _ => None,
    }
}

fn read_fixture(path: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|error| panic!("cannot read {path}: {error}"))
}

#[test]
fn spelling_rows() {
    for row in table().spelling {
        let spellings = Spellings::new(&row.name);
        let spellings: Vec<&str> = spellings.iter().collect();
        assert_eq!(spellings, row.spellings, "spellings of {:?}", row.name);
    }
}

#[test]
fn name_rows() {
    for row in table().name {
        let mut answers = BTreeMap::<&str, Items>::new();
        for found in &row.found {
            answers.entry(found.spelling.as_str()).or_default().insert(
                qid(&found.item),
                field_values(&found.ranks, &found.identifiers),
            );
        }
        let answer =
            details(row.rank, &row.properties).decide(&Spellings::new(&row.name), &answers);
        let expected = expected_name(&row.expected);
        assert_eq!(answer, expected, "{}", row.row);
        assert_eq!(
            candidate_order(&answer),
            candidate_order(&expected),
            "{}",
            row.row
        );
    }
}

#[test]
fn item_rows() {
    for row in table().item {
        let found = match row.found.as_str() {
            "selected" => {
                wikidata_lookup::ItemAnswer::Selected(field_values(&row.ranks, &row.identifiers))
            }
            "outside" => wikidata_lookup::ItemAnswer::OutsideSelection,
            "absent" => wikidata_lookup::ItemAnswer::Unknown,
            other => panic!("unknown lookup answer {other:?}"),
        };
        assert_eq!(qid(&row.item).to_string(), row.item, "{}", row.row);
        assert_eq!(
            details(row.rank, &row.properties).decide_item(&found),
            expected_item(
                &row.answer,
                row.taxon_rank.as_ref(),
                row.taxon_identifiers.as_ref()
            ),
            "{}",
            row.row
        );
    }
}

#[test]
fn details_rows() {
    for row in table().details {
        let error = Details::new(Rank::Omitted, row.properties.iter().map(String::as_str))
            .expect_err(&row.row);
        assert_eq!(error.to_string(), row.refused, "{}", row.row);
    }
}

#[test]
fn names_reply_rows() {
    for row in table().names_reply {
        assert!(
            !row.recorded.is_empty() && !row.user_agent.is_empty(),
            "{}",
            row.row
        );
        let details = details(row.rank, &row.properties);
        let spellings: Vec<_> = row.names.iter().map(|name| Spellings::new(name)).collect();
        let lookup = details.names(&spellings);
        assert_eq!(lookup.query(), read_fixture(&row.query), "{}", row.row);
        let reply = serde_json::from_str(&read_fixture(&row.reply)).expect("a JSON reply");
        let answers = lookup
            .parse(&reply)
            .expect("the recorded reply passes the check");
        let expected: Vec<_> = row.answers.iter().map(expected_name).collect();
        assert_eq!(answers, expected, "{}", row.row);
    }
}

#[test]
fn items_reply_rows() {
    for row in table().items_reply {
        assert!(
            !row.recorded.is_empty() && !row.user_agent.is_empty(),
            "{}",
            row.row
        );
        let details = details(row.rank, &row.properties);
        let lookup = details.items(row.items.iter().map(|item| qid(item)));
        assert_eq!(lookup.query(), read_fixture(&row.query), "{}", row.row);
        let reply = serde_json::from_str(&read_fixture(&row.reply)).expect("a JSON reply");
        let answers = lookup
            .parse(&reply)
            .expect("the recorded reply passes the check");
        let expected: BTreeMap<_, _> = row
            .answers
            .iter()
            .map(|expected| {
                let answer = expected_item(
                    &expected.answer,
                    expected.taxon_rank.as_ref(),
                    expected.taxon_identifiers.as_ref(),
                );
                (qid(&expected.item), answer)
            })
            .collect();
        assert_eq!(answers, expected, "{}", row.row);
    }
}
