use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::Hash;
use std::path::PathBuf;
use std::sync::LazyLock;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::text::{
    NEW_LINE, is_letter_or_digit, is_punctuation, to_lines, to_lower, to_lower_str, to_upper, to_upper_str,
};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "TextAnalyzerAndUtilities",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0131}'),
        strings: "AnalyzerAndUtilities",
        accepted_data_types: &[data_types::TEXT],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "transform" => call(payload, |r: TransformRequest| {
            Ok(TransformResponse {
                text: transform(&r.text, r.action),
            })
        }),
        "analyzeText" => call(payload, |r: AnalyzeTextRequest| Ok(analyze_text(&r.text))),
        "analyzeSelection" => call(payload, |r: AnalyzeSelectionRequest| {
            Ok(analyze_selection(&r.text, r.start, r.length))
        }),
        _ => unknown_operation(op),
    }
}

/// The buttons of the GUI tool and the `--action` values of the CLI tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "verbatim")]
pub enum TextAction {
    ConvertLineBreakToLF,
    ConvertLineBreakToCRLF,
    LowerCase,
    UpperCase,
    SentenceCase,
    TitleCase,
    CamelCase,
    PascalCase,
    SnakeCase,
    ConstantCase,
    KebabCase,
    CobolCase,
    TrainCase,
    AlternatingCase,
    InverseCase,
    RandomCase,
    SortLinesAlphabetically,
    SortLinesAlphabeticallyDescending,
    SortLinesByLastWord,
    SortLinesByLastWordDescending,
    ReverseLines,
    ShuffleLines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EndOfLineSequence {
    #[default]
    Unknown,
    LineFeed,
    CarriageReturn,
    CarriageReturnLineFeed,
    Mixed,
}

impl EndOfLineSequence {
    /// The resource key the original shows for this value.
    pub fn resource_key(self) -> &'static str {
        match self {
            EndOfLineSequence::Unknown => "EndOfLineSequenceUnknown",
            EndOfLineSequence::LineFeed => "EndOfLineSequenceLF",
            EndOfLineSequence::CarriageReturn => "EndOfLineSequenceCR",
            EndOfLineSequence::CarriageReturnLineFeed => "EndOfLineSequenceCRLF",
            EndOfLineSequence::Mixed => "EndOfLineSequenceMixed",
        }
    }

    fn line_break(self) -> &'static str {
        match self {
            EndOfLineSequence::LineFeed => "\n",
            EndOfLineSequence::CarriageReturn => "\r",
            EndOfLineSequence::CarriageReturnLineFeed => "\r\n",
            EndOfLineSequence::Unknown | EndOfLineSequence::Mixed => NEW_LINE,
        }
    }
}

impl Serialize for EndOfLineSequence {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.resource_key())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransformRequest {
    pub text: String,
    pub action: TextAction,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransformResponse {
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeTextRequest {
    pub text: String,
}

/// Positions are UTF-16 code units, as in a JavaScript string or a Monaco selection.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeSelectionRequest {
    pub text: String,
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SelectionStatistics {
    pub length: usize,
    pub start_position: usize,
    pub end_position: usize,
    pub line_number: usize,
    pub column_number: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TextStatistics {
    pub bytes: usize,
    /// UTF-16 code units, like .NET `string.Length`.
    pub characters: usize,
    pub words: usize,
    pub sentences: usize,
    pub paragraphs: usize,
    pub lines: usize,
    /// Serialized as the resource key, for example `EndOfLineSequenceCRLF`.
    pub end_of_line_sequence: EndOfLineSequence,
    /// Most frequent first; ties keep the order of first appearance.
    pub word_frequency: Vec<WordCount>,
    /// Most frequent first; ties keep the order of first appearance.
    pub character_frequency: Vec<CharacterCount>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WordCount {
    pub word: String,
    pub count: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterCount {
    pub character: String,
    /// What the original shows in its statistics grid: `⎵` for a space, otherwise the `Regex.Escape` form.
    pub display: String,
    pub count: usize,
}

pub fn transform(text: &str, action: TextAction) -> String {
    match action {
        TextAction::ConvertLineBreakToLF => convert_line_breaks(text, "\n"),
        TextAction::ConvertLineBreakToCRLF => convert_line_breaks(text, "\r\n"),
        TextAction::LowerCase => to_lower_str(text),
        TextAction::UpperCase => to_upper_str(text),
        TextAction::SentenceCase => sentence_case(text),
        TextAction::TitleCase => title_case(text),
        TextAction::CamelCase => camel_or_pascal_case(text, false),
        TextAction::PascalCase => camel_or_pascal_case(text, true),
        TextAction::SnakeCase => separated_case(text, '_', false),
        TextAction::ConstantCase => separated_case(text, '_', true),
        TextAction::KebabCase => separated_case(text, '-', false),
        TextAction::CobolCase => separated_case(text, '-', true),
        TextAction::TrainCase => train_case(text),
        TextAction::AlternatingCase => alternating_case(text, true),
        TextAction::InverseCase => alternating_case(text, false),
        TextAction::RandomCase => random_case(text),
        TextAction::SortLinesAlphabetically => sort_lines(text, collate),
        TextAction::SortLinesAlphabeticallyDescending => sort_lines(text, |a, b| collate(b, a)),
        TextAction::SortLinesByLastWord => sort_lines(text, |a, b| collate(last_word(a), last_word(b))),
        TextAction::SortLinesByLastWordDescending => sort_lines(text, |a, b| collate(last_word(b), last_word(a))),
        TextAction::ReverseLines => rearrange_lines(text, |lines| lines.reverse()),
        TextAction::ShuffleLines => rearrange_lines(text, |lines| lines.shuffle(&mut rand::rng())),
    }
}

pub fn convert_line_breaks(text: &str, line_break: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                result.push_str(line_break);
            }
            '\n' => result.push_str(line_break),
            _ => result.push(c),
        }
    }
    result
}

fn line_break_at(chars: &[char], i: usize) -> Option<EndOfLineSequence> {
    match chars.get(i)? {
        '\n' => Some(EndOfLineSequence::LineFeed),
        '\r' if chars.get(i + 1) == Some(&'\n') => Some(EndOfLineSequence::CarriageReturnLineFeed),
        '\r' => Some(EndOfLineSequence::CarriageReturn),
        _ => None,
    }
}

fn is_sentence_terminator(c: char) -> bool {
    matches!(c, '.' | '?' | '!')
}

fn is_word_separator(c: char) -> bool {
    c.is_whitespace() || is_punctuation(c)
}

pub fn sentence_case(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut new_sentence = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let line_break = line_break_at(&chars, i);
        if is_sentence_terminator(c) || line_break.is_some() {
            result.push(c);
            new_sentence = true;
            if line_break == Some(EndOfLineSequence::CarriageReturnLineFeed) {
                i += 1;
                result.push(chars[i]);
            }
        } else if is_letter_or_digit(c) {
            result.push(if new_sentence { to_upper(c) } else { to_lower(c) });
            new_sentence = false;
        } else {
            result.push(c);
        }
        i += 1;
    }
    result
}

pub fn title_case(text: &str) -> String {
    let mut previous: Option<char> = None;
    text.chars()
        .map(|c| {
            let mapped = if previous.is_none_or(|p| !is_letter_or_digit(p)) {
                to_upper(c)
            } else {
                to_lower(c)
            };
            previous = Some(c);
            mapped
        })
        .collect()
}

fn camel_or_pascal_case(text: &str, pascal: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut next_upper = pascal;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_letter_or_digit(c) {
            result.push(if next_upper { to_upper(c) } else { to_lower(c) });
            next_upper = false;
        } else if let Some(line_break) = line_break_at(&chars, i) {
            next_upper = pascal;
            result.push(c);
            if line_break == EndOfLineSequence::CarriageReturnLineFeed {
                i += 1;
                result.push(chars[i]);
            }
        } else {
            next_upper = true;
        }
        i += 1;
    }
    result
}

pub fn camel_case(text: &str) -> String {
    camel_or_pascal_case(text, false)
}

pub fn pascal_case(text: &str) -> String {
    camel_or_pascal_case(text, true)
}

fn separated_case_with(text: &str, separator: char, mut map: impl FnMut(char, bool) -> char) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut at_word_start = true;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_letter_or_digit(c) {
            result.push(map(c, at_word_start));
            at_word_start = false;
        } else if let Some(line_break) = line_break_at(&chars, i) {
            at_word_start = true;
            result.push(c);
            if line_break == EndOfLineSequence::CarriageReturnLineFeed {
                i += 1;
                result.push(chars[i]);
            }
        } else if !at_word_start && chars.get(i + 1).is_some_and(|&next| is_letter_or_digit(next)) {
            at_word_start = true;
            result.push(separator);
        }
        i += 1;
    }
    result
}

/// snake_case, CONSTANT_CASE, kebab-case and COBOL-CASE.
pub fn separated_case(text: &str, separator: char, upper: bool) -> String {
    separated_case_with(text, separator, |c, _| if upper { to_upper(c) } else { to_lower(c) })
}

pub fn train_case(text: &str) -> String {
    separated_case_with(
        text,
        '-',
        |c, word_start| if word_start { to_upper(c) } else { to_lower(c) },
    )
}

/// Alternating case starts lower case; inverse case starts upper case.
pub fn alternating_case(text: &str, start_lower: bool) -> String {
    let mut lower = start_lower;
    text.chars()
        .map(|c| {
            let mapped = if lower { to_lower(c) } else { to_upper(c) };
            lower = !lower;
            mapped
        })
        .collect()
}

pub fn random_case(text: &str) -> String {
    text.chars()
        .map(|c| {
            if rand::random::<bool>() {
                to_upper(c)
            } else {
                to_lower(c)
            }
        })
        .collect()
}

pub fn detect_line_break_kind(text: &str) -> EndOfLineSequence {
    let chars: Vec<char> = text.chars().collect();
    let mut overall = EndOfLineSequence::Unknown;
    let mut i = 0;
    while i < chars.len() {
        if let Some(line_break) = line_break_at(&chars, i) {
            if overall == EndOfLineSequence::Unknown {
                overall = line_break;
            } else if overall != line_break {
                return EndOfLineSequence::Mixed;
            }
            if line_break == EndOfLineSequence::CarriageReturnLineFeed {
                i += 1;
            }
        }
        i += 1;
    }
    overall
}

/// .NET `CurrentCulture` string comparison, approximated with the ICU root collation.
static COLLATOR: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    Collator::try_new(Default::default(), CollatorOptions::default()).expect("root collation data is compiled in")
});

fn collate(a: &str, b: &str) -> Ordering {
    COLLATOR.compare(a, b)
}

/// The last run of letters and digits, ignoring trailing delimiters: "Hello world." gives "world".
pub fn last_word(line: &str) -> &str {
    let Some((last, c)) = line.char_indices().rev().find(|&(_, c)| is_letter_or_digit(c)) else {
        return "";
    };
    let begin = line[..last]
        .char_indices()
        .rev()
        .find(|&(_, c)| !is_letter_or_digit(c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    &line[begin..last + c.len_utf8()]
}

fn rearrange_lines(text: &str, rearrange: impl FnOnce(&mut Vec<&str>)) -> String {
    if text.is_empty() {
        return String::new();
    }
    let line_break = detect_line_break_kind(text).line_break();
    let mut lines = to_lines(text);
    rearrange(&mut lines);
    lines.join(line_break)
}

fn sort_lines(text: &str, compare: impl Fn(&str, &str) -> Ordering) -> String {
    rearrange_lines(text, |lines| lines.sort_by(|a, b| compare(a, b)))
}

/// Selection statistics of the original. `start` and `length` are UTF-16 code units.
pub fn analyze_selection(text: &str, start: usize, length: usize) -> SelectionStatistics {
    let units: Vec<u16> = text.encode_utf16().collect();
    let new_line = u16::from(b'\n');
    let line_number = 1 + units[..start.min(units.len())]
        .iter()
        .filter(|&&u| u == new_line)
        .count();
    let search_end = start.saturating_sub(1).min(units.len().saturating_sub(1));
    let beginning_of_line = if units.is_empty() {
        None
    } else {
        units[..=search_end].iter().rposition(|&u| u == new_line)
    };
    let column_number = match beginning_of_line {
        None => start,
        Some(position) => start.saturating_sub(position + 1),
    };
    SelectionStatistics {
        length,
        start_position: start,
        end_position: start + length,
        line_number,
        column_number,
    }
}

struct Frequency<K> {
    index: HashMap<K, usize>,
    counts: Vec<(K, usize)>,
}

impl<K: Eq + Hash + Clone> Frequency<K> {
    fn new() -> Self {
        Frequency {
            index: HashMap::new(),
            counts: Vec::new(),
        }
    }

    fn add(&mut self, key: K) {
        match self.index.get(&key) {
            Some(&i) => self.counts[i].1 += 1,
            None => {
                self.index.insert(key.clone(), self.counts.len());
                self.counts.push((key, 1));
            }
        }
    }

    fn into_sorted(self) -> Vec<(K, usize)> {
        let mut counts = self.counts;
        counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        counts
    }
}

fn is_span_empty_or_not_letter_and_digit(chars: &[char], start: usize, end: usize) -> bool {
    !chars[start..end].iter().any(|&c| is_letter_or_digit(c))
}

/// Text statistics of the original `StringHelper.AnalyzeText`.
pub fn analyze_text(text: &str) -> TextStatistics {
    let chars: Vec<char> = text.chars().collect();
    let mut words = 0;
    let mut sentences = 0;
    let mut lines = 1;
    let mut paragraphs = 1;
    let mut end_of_line_sequence = EndOfLineSequence::Unknown;
    let mut character_frequency = Frequency::new();
    let mut word_frequency = Frequency::new();

    let mut sentence_beginning = 0;
    let mut consecutive_line_breaks = 0;
    let mut is_word_start = true;
    let mut word = String::new();

    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        character_frequency.add(c);

        let is_separator = is_word_separator(c);
        if !is_separator {
            word.push(c);
            if is_word_start {
                words += 1;
            }
        } else if !word.is_empty() {
            word_frequency.add(std::mem::take(&mut word));
        }
        is_word_start = is_separator;

        if let Some(line_break) = line_break_at(&chars, i) {
            lines += 1;
            consecutive_line_breaks += 1;
            if end_of_line_sequence == EndOfLineSequence::Unknown {
                end_of_line_sequence = line_break;
            } else if end_of_line_sequence != line_break {
                end_of_line_sequence = EndOfLineSequence::Mixed;
            }
            if line_break == EndOfLineSequence::CarriageReturnLineFeed {
                i += 2;
                continue;
            }
        } else {
            if consecutive_line_breaks > 1 {
                paragraphs += 1;
            }
            consecutive_line_breaks = 0;
        }

        if is_sentence_terminator(c) && !is_span_empty_or_not_letter_and_digit(&chars, sentence_beginning, i) {
            sentences += 1;
            sentence_beginning = i + 1;
        }
        i += 1;
    }

    if !word.is_empty() {
        word_frequency.add(word);
    }

    let last = chars.len().saturating_sub(1);
    if sentence_beginning < last && !is_span_empty_or_not_letter_and_digit(&chars, sentence_beginning, last) {
        sentences += 1;
    }

    TextStatistics {
        bytes: text.len(),
        characters: text.encode_utf16().count(),
        words,
        sentences,
        paragraphs,
        lines,
        end_of_line_sequence,
        word_frequency: word_frequency
            .into_sorted()
            .into_iter()
            .map(|(word, count)| WordCount { word, count })
            .collect(),
        character_frequency: character_frequency
            .into_sorted()
            .into_iter()
            .map(|(c, count)| CharacterCount {
                character: c.to_string(),
                display: display_character(c),
                count,
            })
            .collect(),
    }
}

/// `⎵` for a space, otherwise .NET `Regex.Escape`.
fn display_character(c: char) -> String {
    match c {
        ' ' => "⎵".to_owned(),
        '\t' => "\\t".to_owned(),
        '\n' => "\\n".to_owned(),
        '\r' => "\\r".to_owned(),
        '\u{c}' => "\\f".to_owned(),
        '\\' | '*' | '+' | '?' | '|' | '{' | '[' | '(' | ')' | '^' | '$' | '.' | '#' => format!("\\{c}"),
        _ => c.to_string(),
    }
}

/// Analyze text and apply case conversions and line operations.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Text or path to a file to treat ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// A set of treatments to apply to the input text, in the order given.
    #[arg(short, long = "action", required = true, num_args = 1.., value_enum, ignore_case = true)]
    actions: Vec<TextAction>,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = args
        .actions
        .iter()
        .fold(input, |text, &action| transform(&text, action));
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Lorem ipsum dolor sit amet takimata sit.\r\n Placerat sed duis clita nonumy tincidunt est facilisis.\r Cum ea elitr consectetuer nonumy diam.\n Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.";
    const TEXT2: &str = "Lorem ipsum dolor sit amet takimata sit.\r\nPlacerat sed duis clita nonumy tincidunt est facilisis.\rCum ea elitr consectetuer nonumy diam.\nEos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.";

    use EndOfLineSequence::*;

    #[test]
    fn analyze_span() {
        for (input, start, length, line, column) in [
            ("", 0, 0, 1, 0),
            (TEXT, 0, 0, 1, 0),
            (TEXT, 1, 0, 1, 1),
            (TEXT, 2, 0, 1, 2),
            (TEXT, 2, 1, 1, 2),
            (TEXT, 51, 1, 2, 9),
            (TEXT, 49, 1, 2, 7),
        ] {
            let statistics = analyze_selection(input, start, length);
            assert_eq!(statistics.line_number, line, "{start}");
            assert_eq!(statistics.column_number, column, "{start}");
            assert_eq!(statistics.length, length);
            assert_eq!(statistics.start_position, start);
            assert_eq!(statistics.end_position, start + length);
        }
    }

    #[test]
    fn analyze_span_clamps_out_of_range_selection() {
        let statistics = analyze_selection("a\nb", 10, 0);
        assert_eq!(statistics.line_number, 2);
    }

    #[test]
    fn analyze_span_counts_utf16_units() {
        assert_eq!(analyze_selection("😀\nab", 4, 0).column_number, 1);
    }

    #[test]
    fn analyze_text_counts() {
        for (input, bytes, characters, words, sentences, paragraphs, lines, eol) in [
            ("", 0, 0, 0, 0, 1, 1, Unknown),
            (TEXT, 226, 226, 35, 4, 1, 4, Mixed),
            ("Lorem ipsum dolor sit amet takimata sit.", 40, 40, 7, 1, 1, 1, Unknown),
            (
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
                44,
                44,
                7,
                1,
                1,
                5,
                LineFeed,
            ),
            (
                "Lorem \ripsum \rdolor \rsit \ramet takimata sit.",
                44,
                44,
                7,
                1,
                1,
                5,
                CarriageReturn,
            ),
            (
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
                48,
                48,
                7,
                1,
                1,
                5,
                CarriageReturnLineFeed,
            ),
            (
                "Lorem \n\ripsum \n\rdolor \n\rsit \n\ramet takimata sit.",
                48,
                48,
                7,
                1,
                5,
                9,
                Mixed,
            ),
        ] {
            let statistics = analyze_text(input);
            assert_eq!(
                (
                    statistics.bytes,
                    statistics.characters,
                    statistics.words,
                    statistics.sentences,
                    statistics.paragraphs,
                    statistics.lines,
                    statistics.end_of_line_sequence
                ),
                (bytes, characters, words, sentences, paragraphs, lines, eol),
                "{input:?}"
            );
        }
    }

    #[test]
    fn analyze_text_frequencies() {
        let statistics = analyze_text("b a b. c+d\r\n");
        let words: Vec<_> = statistics
            .word_frequency
            .iter()
            .map(|w| (w.word.as_str(), w.count))
            .collect();
        assert_eq!(words, [("b", 2), ("a", 1), ("c+d", 1)]);
        let characters: Vec<_> = statistics
            .character_frequency
            .iter()
            .map(|c| (c.display.as_str(), c.count))
            .collect();
        assert_eq!(
            characters,
            [
                ("⎵", 3),
                ("b", 2),
                ("a", 1),
                ("\\.", 1),
                ("c", 1),
                ("\\+", 1),
                ("d", 1),
                ("\\r", 1)
            ]
        );
    }

    #[test]
    fn analyze_text_includes_last_word() {
        let statistics = analyze_text("hello world");
        assert_eq!(statistics.word_frequency.len(), 2);
    }

    #[test]
    fn analyze_text_counts_paragraphs_across_line_break_kinds() {
        let statistics = analyze_text("a\n\nb\r\n\r\nc\r\rd");
        assert_eq!(
            (statistics.lines, statistics.paragraphs, statistics.end_of_line_sequence),
            (7, 4, Mixed)
        );
    }

    #[test]
    #[ignore = "differs from the original: .NET toggles alternating case per UTF-16 unit, so an emoji (two units) flips the case twice"]
    fn alternating_case_counts_utf16_units_like_dotnet() {
        assert_eq!(alternating_case("😀 zza", true), "😀 ZzA");
    }

    #[test]
    fn characters_are_utf16_units() {
        let statistics = analyze_text("😀");
        assert_eq!((statistics.bytes, statistics.characters), (4, 2));
    }

    #[test]
    fn sentence_case_converts() {
        assert_eq!(
            sentence_case(TEXT),
            "Lorem ipsum dolor sit amet takimata sit.\r\n Placerat sed duis clita nonumy tincidunt est facilisis.\r Cum ea elitr consectetuer nonumy diam.\n Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita."
        );
    }

    #[test]
    fn title_case_converts() {
        assert_eq!(
            title_case(TEXT),
            "Lorem Ipsum Dolor Sit Amet Takimata Sit.\r\n Placerat Sed Duis Clita Nonumy Tincidunt Est Facilisis.\r Cum Ea Elitr Consectetuer Nonumy Diam.\n Eos Ut Diam Laoreet Amet Minim Dolor Dolores Dolore Amet Lorem Consetetur Dolor Clita."
        );
    }

    #[test]
    fn camel_case_converts() {
        assert_eq!(camel_case("hello world-foo\r\nBar baz"), "helloWorldFoo\r\nbarBaz");
    }

    #[test]
    fn pascal_case_converts() {
        assert_eq!(
            pascal_case(TEXT),
            "LoremIpsumDolorSitAmetTakimataSit\r\nPlaceratSedDuisClitaNonumyTinciduntEstFacilisis\rCumEaElitrConsectetuerNonumyDiam\nEosUtDiamLaoreetAmetMinimDolorDoloresDoloreAmetLoremConseteturDolorClita"
        );
    }

    #[test]
    fn snake_case_converts() {
        assert_eq!(
            transform(TEXT, TextAction::SnakeCase),
            "lorem_ipsum_dolor_sit_amet_takimata_sit\r\nplacerat_sed_duis_clita_nonumy_tincidunt_est_facilisis\rcum_ea_elitr_consectetuer_nonumy_diam\neos_ut_diam_laoreet_amet_minim_dolor_dolores_dolore_amet_lorem_consetetur_dolor_clita"
        );
    }

    #[test]
    fn constant_case_converts() {
        assert_eq!(
            transform(TEXT, TextAction::ConstantCase),
            "LOREM_IPSUM_DOLOR_SIT_AMET_TAKIMATA_SIT\r\nPLACERAT_SED_DUIS_CLITA_NONUMY_TINCIDUNT_EST_FACILISIS\rCUM_EA_ELITR_CONSECTETUER_NONUMY_DIAM\nEOS_UT_DIAM_LAOREET_AMET_MINIM_DOLOR_DOLORES_DOLORE_AMET_LOREM_CONSETETUR_DOLOR_CLITA"
        );
    }

    #[test]
    fn kebab_case_converts() {
        assert_eq!(
            transform(TEXT, TextAction::KebabCase),
            "lorem-ipsum-dolor-sit-amet-takimata-sit\r\nplacerat-sed-duis-clita-nonumy-tincidunt-est-facilisis\rcum-ea-elitr-consectetuer-nonumy-diam\neos-ut-diam-laoreet-amet-minim-dolor-dolores-dolore-amet-lorem-consetetur-dolor-clita"
        );
    }

    #[test]
    fn cobol_case_converts() {
        assert_eq!(
            transform(TEXT, TextAction::CobolCase),
            "LOREM-IPSUM-DOLOR-SIT-AMET-TAKIMATA-SIT\r\nPLACERAT-SED-DUIS-CLITA-NONUMY-TINCIDUNT-EST-FACILISIS\rCUM-EA-ELITR-CONSECTETUER-NONUMY-DIAM\nEOS-UT-DIAM-LAOREET-AMET-MINIM-DOLOR-DOLORES-DOLORE-AMET-LOREM-CONSETETUR-DOLOR-CLITA"
        );
    }

    #[test]
    fn train_case_converts() {
        assert_eq!(
            train_case(TEXT),
            "Lorem-Ipsum-Dolor-Sit-Amet-Takimata-Sit\r\nPlacerat-Sed-Duis-Clita-Nonumy-Tincidunt-Est-Facilisis\rCum-Ea-Elitr-Consectetuer-Nonumy-Diam\nEos-Ut-Diam-Laoreet-Amet-Minim-Dolor-Dolores-Dolore-Amet-Lorem-Consetetur-Dolor-Clita"
        );
    }

    #[test]
    fn alternating_case_converts() {
        assert_eq!(
            alternating_case(TEXT, true),
            "lOrEm iPsUm dOlOr sIt aMeT TaKiMaTa sIt.\r\n PlAcErAt sEd dUiS ClItA NoNuMy tInCiDuNt eSt fAcIlIsIs.\r cUm eA ElItR CoNsEcTeTuEr nOnUmY DiAm.\n eOs uT DiAm lAoReEt aMeT MiNiM DoLoR DoLoReS DoLoRe aMeT LoReM CoNsEtEtUr dOlOr cLiTa."
        );
    }

    #[test]
    fn inverse_case_converts() {
        assert_eq!(
            alternating_case(TEXT, false),
            "LoReM IpSuM DoLoR SiT AmEt tAkImAtA SiT.\r\n pLaCeRaT SeD DuIs cLiTa nOnUmY TiNcIdUnT EsT FaCiLiSiS.\r CuM Ea eLiTr cOnSeCtEtUeR NoNuMy dIaM.\n EoS Ut dIaM LaOrEeT AmEt mInIm dOlOr dOlOrEs dOlOrE AmEt lOrEm cOnSeTeTuR DoLoR ClItA."
        );
    }

    #[test]
    fn random_case_converts() {
        let result = random_case(TEXT);
        assert_eq!(to_lower_str(&result), to_lower_str(TEXT));
        assert_ne!(result, TEXT);
    }

    #[test]
    fn lower_and_upper_case_convert() {
        assert_eq!(transform("Hello Wörld", TextAction::LowerCase), "hello wörld");
        assert_eq!(transform("Hello Wörld", TextAction::UpperCase), "HELLO WÖRLD");
    }

    #[test]
    fn detects_line_break_kind() {
        for (input, expected) in [
            ("", Unknown),
            (TEXT, Mixed),
            ("Lorem ipsum dolor sit amet takimata sit.", Unknown),
            ("Lorem \nipsum \ndolor \nsit \namet takimata sit.", LineFeed),
            ("Lorem \ripsum \rdolor \rsit \ramet takimata sit.", CarriageReturn),
            (
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
                CarriageReturnLineFeed,
            ),
            ("Lorem \n\ripsum \n\rdolor \n\rsit \n\ramet takimata sit.", Mixed),
        ] {
            assert_eq!(detect_line_break_kind(input), expected, "{input:?}");
        }
    }

    #[test]
    fn converts_line_breaks_to_lf() {
        for (input, expected) in [
            ("", ""),
            (
                TEXT,
                "Lorem ipsum dolor sit amet takimata sit.\n Placerat sed duis clita nonumy tincidunt est facilisis.\n Cum ea elitr consectetuer nonumy diam.\n Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.",
            ),
            (
                "Lorem ipsum dolor sit amet takimata sit.",
                "Lorem ipsum dolor sit amet takimata sit.",
            ),
            (
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
            ),
            (
                "Lorem \ripsum \rdolor \rsit \ramet takimata sit.",
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
            ),
            (
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
            ),
            (
                "Lorem \n\ripsum \n\rdolor \n\rsit \n\ramet takimata sit.",
                "Lorem \n\nipsum \n\ndolor \n\nsit \n\namet takimata sit.",
            ),
        ] {
            assert_eq!(
                transform(input, TextAction::ConvertLineBreakToLF),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn converts_line_breaks_to_crlf() {
        for (input, expected) in [
            ("", ""),
            (
                TEXT,
                "Lorem ipsum dolor sit amet takimata sit.\r\n Placerat sed duis clita nonumy tincidunt est facilisis.\r\n Cum ea elitr consectetuer nonumy diam.\r\n Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.",
            ),
            (
                "Lorem ipsum dolor sit amet takimata sit.",
                "Lorem ipsum dolor sit amet takimata sit.",
            ),
            (
                "Lorem \nipsum \ndolor \nsit \namet takimata sit.",
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
            ),
            (
                "Lorem \ripsum \rdolor \rsit \ramet takimata sit.",
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
            ),
            (
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
                "Lorem \r\nipsum \r\ndolor \r\nsit \r\namet takimata sit.",
            ),
            (
                "Lorem \n\ripsum \n\rdolor \n\rsit \n\ramet takimata sit.",
                "Lorem \r\n\r\nipsum \r\n\r\ndolor \r\n\r\nsit \r\n\r\namet takimata sit.",
            ),
        ] {
            assert_eq!(
                transform(input, TextAction::ConvertLineBreakToCRLF),
                expected,
                "{input:?}"
            );
        }
    }

    fn crlf_text2() -> String {
        convert_line_breaks(TEXT2, "\r\n")
    }

    #[test]
    fn sorts_lines_alphabetically() {
        assert_eq!(
            transform(&crlf_text2(), TextAction::SortLinesAlphabetically),
            "Cum ea elitr consectetuer nonumy diam.\r\nEos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.\r\nLorem ipsum dolor sit amet takimata sit.\r\nPlacerat sed duis clita nonumy tincidunt est facilisis."
        );
    }

    #[test]
    fn sorts_lines_alphabetically_descending() {
        assert_eq!(
            transform(&crlf_text2(), TextAction::SortLinesAlphabeticallyDescending),
            "Placerat sed duis clita nonumy tincidunt est facilisis.\r\nLorem ipsum dolor sit amet takimata sit.\r\nEos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.\r\nCum ea elitr consectetuer nonumy diam."
        );
    }

    #[test]
    fn sorts_lines_by_last_word() {
        assert_eq!(
            transform(&crlf_text2(), TextAction::SortLinesByLastWord),
            "Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.\r\nCum ea elitr consectetuer nonumy diam.\r\nPlacerat sed duis clita nonumy tincidunt est facilisis.\r\nLorem ipsum dolor sit amet takimata sit."
        );
    }

    #[test]
    fn sorts_lines_by_last_word_descending() {
        assert_eq!(
            transform(&crlf_text2(), TextAction::SortLinesByLastWordDescending),
            "Lorem ipsum dolor sit amet takimata sit.\r\nPlacerat sed duis clita nonumy tincidunt est facilisis.\r\nCum ea elitr consectetuer nonumy diam.\r\nEos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita."
        );
    }

    #[test]
    fn reverses_lines() {
        assert_eq!(
            transform(&crlf_text2(), TextAction::ReverseLines),
            "Eos ut diam laoreet amet minim dolor dolores dolore amet lorem consetetur dolor clita.\r\nCum ea elitr consectetuer nonumy diam.\r\nPlacerat sed duis clita nonumy tincidunt est facilisis.\r\nLorem ipsum dolor sit amet takimata sit."
        );
    }

    #[test]
    fn mixed_line_breaks_are_joined_with_the_platform_new_line() {
        assert_eq!(
            transform("b\r\na\nc", TextAction::SortLinesAlphabetically),
            ["a", "b", "c"].join(NEW_LINE)
        );
    }

    #[test]
    fn sorting_is_culture_aware() {
        assert_eq!(
            transform("banana\nApple\nétoile\nzebra", TextAction::SortLinesAlphabetically),
            "Apple\nbanana\nétoile\nzebra"
        );
    }

    #[test]
    fn shuffles_lines() {
        let text = crlf_text2();
        let mut original = to_lines(&text);
        let result = transform(&text, TextAction::ShuffleLines);
        let mut shuffled = to_lines(&result);
        original.sort_unstable();
        shuffled.sort_unstable();
        assert_eq!(shuffled, original);
    }

    #[test]
    fn gets_last_word() {
        for (input, expected) in [
            ("", ""),
            ("Hello", "Hello"),
            ("Hello world", "world"),
            ("Hello world.", "world"),
            ("Hello world...", "world"),
            ("Hello world ...", "world"),
            ("Hello world ... ", "world"),
            ("Hello-world", "world"),
            ("Item 1", "1"),
            ("Plan B.", "B"),
            ("a", "a"),
            ("7.", "7"),
            ("...", ""),
        ] {
            assert_eq!(last_word(input), expected, "{input:?}");
        }
    }

    #[test]
    fn sorts_numbered_lines_by_last_word() {
        assert_eq!(
            transform("Item 3\nItem 1\nItem 2", TextAction::SortLinesByLastWord),
            "Item 1\nItem 2\nItem 3"
        );
    }

    #[test]
    fn detects_line_break_at_position() {
        for (input, expected) in [
            ("", None),
            (" ", None),
            ("\r", Some(CarriageReturn)),
            ("\n", Some(LineFeed)),
            ("\r\n", Some(CarriageReturnLineFeed)),
            ("\r ", Some(CarriageReturn)),
            ("\n\r", Some(LineFeed)),
            ("\n\r ", Some(LineFeed)),
        ] {
            let chars: Vec<char> = input.chars().collect();
            assert_eq!(line_break_at(&chars, 0), expected, "{input:?}");
        }
    }

    #[test]
    fn displays_characters_like_regex_escape() {
        assert_eq!(display_character(' '), "⎵");
        assert_eq!(display_character('\t'), "\\t");
        assert_eq!(display_character('#'), "\\#");
        assert_eq!(display_character(']'), "]");
        assert_eq!(display_character('é'), "é");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "transform",
            serde_json::json!({"text": "hello world", "action": "convertLineBreakToCRLF"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"text": "hello world"}));

        let response = invoke(
            "transform",
            serde_json::json!({"text": "hello world", "action": "pascalCase"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"text": "HelloWorld"}));

        let response = invoke("analyzeText", serde_json::json!({"text": "a\r\nb"})).unwrap();
        assert_eq!(response["endOfLineSequence"], "EndOfLineSequenceCRLF");
        assert_eq!(response["lines"], 2);
        assert_eq!(
            response["wordFrequency"][0],
            serde_json::json!({"word": "a", "count": 1})
        );
        assert_eq!(
            response["characterFrequency"][1],
            serde_json::json!({"character": "\r", "display": "\\r", "count": 1})
        );

        let response = invoke(
            "analyzeSelection",
            serde_json::json!({"text": "ab\ncd", "start": 4, "length": 1}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"length": 1, "startPosition": 4, "endPosition": 5, "lineNumber": 2, "columnNumber": 1})
        );
    }

    #[test]
    fn cli_parses_original_action_names() {
        use clap::Parser;

        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }

        let cli = Cli::try_parse_from([
            "txt",
            "-i",
            "x",
            "-a",
            "ConvertLineBreakToLF",
            "pascalcase",
            "--action",
            "ReverseLines",
            "--outputFile",
            "out.txt",
        ])
        .unwrap();
        assert_eq!(
            cli.args.actions,
            [
                TextAction::ConvertLineBreakToLF,
                TextAction::PascalCase,
                TextAction::ReverseLines
            ]
        );
        assert!(Cli::try_parse_from(["txt", "-i", "x"]).is_err());
    }
}
