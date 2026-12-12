use serde::Deserialize;
use taxon_names::Spellings;

#[derive(Deserialize)]
struct Table {
    spelling: Vec<SpellingRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpellingRow {
    name: String,
    spellings: Vec<String>,
}

fn table() -> Table {
    toml::from_str(include_str!("cases.toml")).expect("cases.toml is a valid case table")
}

#[test]
fn spelling_rows() {
    for row in table().spelling {
        let spellings = Spellings::new(&row.name);
        let spellings: Vec<&str> = spellings.iter().collect();
        assert_eq!(spellings, row.spellings, "spellings of {:?}", row.name);
    }
}
