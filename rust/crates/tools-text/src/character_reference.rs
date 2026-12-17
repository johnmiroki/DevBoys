use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "CharacterReference",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{EBE1}'),
        strings: "CharacterReference",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "ascii" => call(payload, |r: SearchRequest| Ok(Rows { rows: ascii(&r.query) })),
        "htmlEntities" => call(payload, |r: SearchRequest| {
            Ok(Rows {
                rows: html_entities(&r.query),
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchRequest {
    pub query: String,
}

#[derive(Debug, Serialize)]
pub struct Rows<T> {
    pub rows: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AsciiRow {
    pub decimal: u8,
    pub hex: String,
    pub octal: String,
    pub binary: String,
    /// The character itself, or its Unicode Control Picture (U+2400 block) for a control character.
    pub character: String,
    /// The ASCII abbreviation (`NUL`, `SP`, `DEL`) for control characters and space.
    pub abbreviation: String,
    /// Caret notation (`^@`, `^?`) of a control character.
    pub caret: String,
    /// The C escape sequence (`\n`) of the character, when C has one.
    pub escape: String,
    /// The Unicode name, or for a control character its Unicode name alias.
    pub name: String,
    /// The WHATWG named references of the character followed by its decimal numeric reference.
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityRow {
    pub name: String,
    pub characters: String,
    pub code_points: String,
    pub decimal: String,
    pub hex: String,
    /// Browsers also accept the entity without its final `;` (a legacy reference).
    pub legacy: bool,
}

const CONTROL_ABBREVIATIONS: [&str; 32] = [
    "NUL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "HT", "LF", "VT", "FF", "CR", "SO", "SI", "DLE",
    "DC1", "DC2", "DC3", "DC4", "NAK", "SYN", "ETB", "CAN", "EM", "SUB", "ESC", "FS", "GS", "RS", "US",
];

/// Unicode name aliases of type "control" (NameAliases.txt) for U+0000..U+001F.
const CONTROL_NAMES: [&str; 32] = [
    "NULL",
    "START OF HEADING",
    "START OF TEXT",
    "END OF TEXT",
    "END OF TRANSMISSION",
    "ENQUIRY",
    "ACKNOWLEDGE",
    "ALERT",
    "BACKSPACE",
    "CHARACTER TABULATION",
    "LINE FEED",
    "LINE TABULATION",
    "FORM FEED",
    "CARRIAGE RETURN",
    "SHIFT OUT",
    "SHIFT IN",
    "DATA LINK ESCAPE",
    "DEVICE CONTROL ONE",
    "DEVICE CONTROL TWO",
    "DEVICE CONTROL THREE",
    "DEVICE CONTROL FOUR",
    "NEGATIVE ACKNOWLEDGE",
    "SYNCHRONOUS IDLE",
    "END OF TRANSMISSION BLOCK",
    "CANCEL",
    "END OF MEDIUM",
    "SUBSTITUTE",
    "ESCAPE",
    "INFORMATION SEPARATOR FOUR",
    "INFORMATION SEPARATOR THREE",
    "INFORMATION SEPARATOR TWO",
    "INFORMATION SEPARATOR ONE",
];

/// Names of the printable ASCII characters U+0021..U+007E in the Unicode Character Database.
const PRINTABLE_NAMES: &str = include_str!("character_reference/printable_names.txt");

fn c_escape(code: u8) -> &'static str {
    match code {
        0 => "\\0",
        7 => "\\a",
        8 => "\\b",
        9 => "\\t",
        10 => "\\n",
        11 => "\\v",
        12 => "\\f",
        13 => "\\r",
        b'"' => "\\\"",
        b'\'' => "\\'",
        b'\\' => "\\\\",
        _ => "",
    }
}

/// Every named reference of the WHATWG list, as `(name with its ';', characters)`, ordered like the WHATWG table.
fn entities() -> Vec<(&'static str, String)> {
    let mut entities: Vec<(&'static str, String)> = web_atoms::NAMED_ENTITIES
        .entries()
        .filter(|(name, _)| name.ends_with(';'))
        .map(|(name, &(first, second))| {
            let characters = [first, second]
                .into_iter()
                .filter(|&c| c != 0)
                .filter_map(char::from_u32)
                .collect();
            (*name, characters)
        })
        .collect();
    entities.sort_by(|(a, _), (b, _)| a.to_lowercase().cmp(&b.to_lowercase()).then(b.cmp(a)));
    entities
}

fn is_legacy(name_with_semicolon: &str) -> bool {
    let name = &name_with_semicolon[..name_with_semicolon.len() - 1];
    web_atoms::NAMED_ENTITIES
        .get(name)
        .is_some_and(|&value| value != (0, 0))
}

fn all_ascii() -> Vec<AsciiRow> {
    let entities = entities();
    let mut printable = PRINTABLE_NAMES.lines();
    (0u8..=127)
        .map(|code| {
            let c = char::from(code);
            let control = code < 32 || code == 127;
            let (character, abbreviation, caret, name) = match code {
                0..=31 => (
                    char::from_u32(0x2400 + u32::from(code)).unwrap().to_string(),
                    CONTROL_ABBREVIATIONS[usize::from(code)].to_owned(),
                    format!("^{}", char::from(code + 64)),
                    CONTROL_NAMES[usize::from(code)].to_owned(),
                ),
                127 => (
                    "\u{2421}".to_owned(),
                    "DEL".to_owned(),
                    "^?".to_owned(),
                    "DELETE".to_owned(),
                ),
                32 => (" ".to_owned(), "SP".to_owned(), String::new(), "SPACE".to_owned()),
                _ => (
                    c.to_string(),
                    String::new(),
                    String::new(),
                    printable.next().unwrap_or_default().to_owned(),
                ),
            };
            let mut html: Vec<String> = entities
                .iter()
                .filter(|(_, characters)| characters.as_str() == c.to_string())
                .map(|(name, _)| format!("&{name}"))
                .collect();
            if !control || matches!(code, 9 | 10 | 13) {
                html.push(format!("&#{code};"));
            }
            AsciiRow {
                decimal: code,
                hex: format!("{code:02X}"),
                octal: format!("{code:03o}"),
                binary: format!("{code:08b}"),
                character,
                abbreviation,
                caret,
                escape: c_escape(code).to_owned(),
                name,
                html: html.join(" "),
            }
        })
        .collect()
}

fn single_char(query: &str) -> Option<char> {
    let mut chars = query.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// A one-character query that is not a letter or digit finds that character; any other query is matched,
/// ignoring case, against every column.
pub fn ascii(query: &str) -> Vec<AsciiRow> {
    let rows = all_ascii();
    match single_char(query).filter(|c| !c.is_alphanumeric()) {
        Some(c) => rows.into_iter().filter(|row| row.decimal as u32 == c as u32).collect(),
        None if query.trim().is_empty() => rows,
        None => {
            let needle = query.trim().to_lowercase();
            rows.into_iter()
                .filter(|row| {
                    [
                        row.decimal.to_string(),
                        row.hex.to_lowercase(),
                        format!("0x{}", row.hex.to_lowercase()),
                        row.octal.clone(),
                        row.abbreviation.to_lowercase(),
                        row.caret.to_lowercase(),
                        row.name.to_lowercase(),
                        row.html.to_lowercase(),
                        row.character.clone(),
                    ]
                    .iter()
                    .any(|field| field.contains(&needle))
                })
                .collect()
        }
    }
}

/// A one-character query that is not a letter or digit finds the entities of that character; any other query
/// matches entity names ignoring case and `&`/`;`, code points (`U+00E9`, `e9`) and numeric references.
pub fn html_entities(query: &str) -> Vec<EntityRow> {
    let by_char = single_char(query).filter(|c| !c.is_alphanumeric());
    let needle = query
        .trim()
        .trim_start_matches('&')
        .trim_end_matches(';')
        .to_lowercase();
    entities()
        .into_iter()
        .filter(|(name, characters)| match by_char {
            Some(c) => characters.starts_with(c),
            None => {
                needle.is_empty() || name.to_lowercase().contains(&needle) || code_points_match(characters, &needle)
            }
        })
        .map(|(name, characters)| entity_row(name, characters))
        .collect()
}

fn code_points_match(characters: &str, needle: &str) -> bool {
    let needle = needle
        .trim_start_matches("u+")
        .trim_start_matches("#x")
        .trim_start_matches('#');
    characters.chars().any(|c| {
        let code = c as u32;
        format!("{code:04x}") == needle || format!("{code:x}") == needle || code.to_string() == needle
    })
}

fn entity_row(name: &str, characters: String) -> EntityRow {
    let codes: Vec<u32> = characters.chars().map(|c| c as u32).collect();
    EntityRow {
        name: format!("&{name}"),
        code_points: codes.iter().map(|c| format!("U+{c:04X}")).collect::<Vec<_>>().join(" "),
        decimal: codes.iter().map(|c| format!("&#{c};")).collect(),
        hex: codes.iter().map(|c| format!("&#x{c:X};")).collect(),
        legacy: is_legacy(name),
        characters,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Table {
    /// ASCII 0-127: decimal, hex, octal, binary, character, abbreviation, caret notation, C escape, name, HTML.
    #[value(name = "ascii")]
    Ascii,
    /// The WHATWG HTML named character references.
    #[value(name = "htmlEntities")]
    HtmlEntities,
}

/// Look up ASCII codes or HTML named entities and print the matching rows as a JSON array.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Which table to search.
    #[arg(short, long, value_enum, required = true)]
    table: Table,
    /// Text to search for: a character, a name, a number or a code point such as U+00E9. Lists the whole table
    /// when omitted.
    #[arg(short, long, default_value = "")]
    query: String,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let json = match args.table {
        Table::Ascii => serde_json::to_string(&ascii(&args.query))?,
        Table::HtmlEntities => serde_json::to_string(&html_entities(&args.query))?,
    };
    cli::write_output_text(&json, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests;
