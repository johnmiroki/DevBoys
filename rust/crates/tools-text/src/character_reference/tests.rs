use std::collections::BTreeMap;

use super::*;

/// `html.entities.html5` of Python 3.13 (the WHATWG list), dumped as JSON: every name, with and without `;`.
const PYTHON_HTML5_ENTITIES: &str = include_str!("../../testdata/character_reference/html5-entities.json");

#[test]
fn entity_table_is_the_whatwg_list() {
    let expected: BTreeMap<String, String> = serde_json::from_str(PYTHON_HTML5_ENTITIES).unwrap();
    let rows = html_entities("");
    assert_eq!(rows.len(), expected.keys().filter(|name| name.ends_with(';')).count());
    let mut actual = BTreeMap::new();
    for row in &rows {
        let name = row.name.trim_start_matches('&');
        actual.insert(name.to_owned(), row.characters.clone());
        if row.legacy {
            actual.insert(name.trim_end_matches(';').to_owned(), row.characters.clone());
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn entity_rows_give_code_points_and_numeric_references() {
    let rows = html_entities("eacute");
    let eacute = rows.iter().find(|row| row.name == "&eacute;").unwrap();
    assert_eq!(
        eacute,
        &EntityRow {
            name: "&eacute;".into(),
            characters: "é".into(),
            code_points: "U+00E9".into(),
            decimal: "&#233;".into(),
            hex: "&#xE9;".into(),
            legacy: true,
        }
    );
    let ac_e = html_entities("&acE;")
        .into_iter()
        .find(|row| row.name == "&acE;")
        .unwrap();
    assert_eq!(ac_e.code_points, "U+223E U+0333");
    assert_eq!(ac_e.hex, "&#x223E;&#x333;");
    assert!(!ac_e.legacy);
}

#[test]
fn entity_search_by_character_and_code_point() {
    let names: Vec<String> = html_entities("&").into_iter().map(|row| row.name).collect();
    assert_eq!(names, ["&amp;", "&AMP;"]);
    let names: Vec<String> = html_entities("U+00A0").into_iter().map(|row| row.name).collect();
    assert_eq!(names, ["&nbsp;", "&NonBreakingSpace;"]);
    assert_eq!(html_entities("#8364")[0].name, "&euro;");
}

/// Octal and hexadecimal values as in the ascii(7) manual page; names from the Unicode Character Database
/// (NameAliases.txt for controls), checked with Python's `unicodedata.lookup`.
#[test]
fn ascii_rows_follow_ascii_7_and_unicode_names() {
    let rows = ascii("");
    assert_eq!(rows.len(), 128);
    let nul = &rows[0];
    assert_eq!(
        (
            nul.octal.as_str(),
            nul.hex.as_str(),
            nul.abbreviation.as_str(),
            nul.caret.as_str(),
            nul.name.as_str()
        ),
        ("000", "00", "NUL", "^@", "NULL")
    );
    assert_eq!(nul.character, "\u{2400}");
    let lf = &rows[10];
    assert_eq!(
        (lf.octal.as_str(), lf.escape.as_str(), lf.caret.as_str()),
        ("012", "\\n", "^J")
    );
    assert_eq!(lf.html, "&NewLine; &#10;");
    assert_eq!(rows[27].abbreviation, "ESC");
    assert_eq!(rows[31].name, "INFORMATION SEPARATOR ONE");
    assert_eq!(
        (rows[32].abbreviation.as_str(), rows[32].name.as_str()),
        ("SP", "SPACE")
    );
    assert_eq!(rows[35].name, "NUMBER SIGN");
    assert_eq!(rows[38].html, "&amp; &AMP; &#38;");
    assert_eq!(rows[65].binary, "01000001");
    assert_eq!(rows[96].name, "GRAVE ACCENT");
    assert_eq!((rows[126].octal.as_str(), rows[126].name.as_str()), ("176", "TILDE"));
    let del = &rows[127];
    assert_eq!(
        (del.octal.as_str(), del.caret.as_str(), del.name.as_str()),
        ("177", "^?", "DELETE")
    );
}

#[test]
fn ascii_search() {
    let found: Vec<u8> = ascii("~").into_iter().map(|row| row.decimal).collect();
    assert_eq!(found, [126]);
    let found: Vec<u8> = ascii("carriage").into_iter().map(|row| row.decimal).collect();
    assert_eq!(found, [13]);
    let found: Vec<u8> = ascii("0x7f").into_iter().map(|row| row.decimal).collect();
    assert_eq!(found, [127]);
    assert!(ascii("A").iter().any(|row| row.decimal == 65));
}

#[test]
fn invoke_returns_rows() {
    let response = invoke("ascii", serde_json::json!({"query": "~"})).unwrap();
    assert_eq!(response["rows"][0]["decimal"], 126);
    let response = invoke("htmlEntities", serde_json::json!({})).unwrap();
    assert_eq!(response["rows"].as_array().unwrap().len(), 2125);
}
