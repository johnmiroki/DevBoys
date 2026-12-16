use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "LoremIpsumGenerator",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0111}'),
        strings: "LoremIpsumGenerator",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "generate" => call(payload, |r: GenerateRequest| Ok(generate(&r))),
        _ => unknown_operation(op),
    }
}

const LOREM_IPSUM_START_TEXT: &str = "Lorem ipsum dolor sit amet";
const PARAGRAPH_SEPARATOR: &str = "\n\n";
const SENTENCE_MEDIUM: (usize, usize) = (3, 20);
const PARAGRAPH_MEDIUM: (usize, usize) = (3, 20);

/// Text corpora from NLipsum (MIT, see `assets/lipsums/LICENSE.MD`). The UI label of each is the
/// resource key `Lipsum` followed by the variant name, for example `LipsumChildHarold`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Corpus {
    #[value(name = "childharold")]
    ChildHarold,
    #[value(name = "decameron")]
    Decameron,
    #[value(name = "faust")]
    Faust,
    #[value(name = "inderfremde")]
    InDerFremde,
    #[value(name = "lebateauivre")]
    LeBateauIvre,
    #[value(name = "lemasque")]
    LeMasque,
    #[default]
    #[value(name = "loremipsum")]
    LoremIpsum,
    #[value(name = "nagyonfaj")]
    NagyonFaj,
    #[value(name = "omagyar")]
    Omagyar,
    #[value(name = "robinsonokruso")]
    RobinsonoKruso,
    #[value(name = "theraven")]
    TheRaven,
    #[value(name = "tierrayluna")]
    TierrayLuna,
}

impl Corpus {
    fn raw_xml(self) -> &'static str {
        match self {
            Corpus::ChildHarold => include_str!("../assets/lipsums/childharold.xml"),
            Corpus::Decameron => include_str!("../assets/lipsums/decameron.xml"),
            Corpus::Faust => include_str!("../assets/lipsums/faust.xml"),
            Corpus::InDerFremde => include_str!("../assets/lipsums/inderfremde.xml"),
            Corpus::LeBateauIvre => include_str!("../assets/lipsums/lebateauivre.xml"),
            Corpus::LeMasque => include_str!("../assets/lipsums/lemasque.xml"),
            Corpus::LoremIpsum => include_str!("../assets/lipsums/loremipsum.xml"),
            Corpus::NagyonFaj => include_str!("../assets/lipsums/nagyonfaj.xml"),
            Corpus::Omagyar => include_str!("../assets/lipsums/omagyar.xml"),
            Corpus::RobinsonoKruso => include_str!("../assets/lipsums/robinsonokruso.xml"),
            Corpus::TheRaven => include_str!("../assets/lipsums/theraven.xml"),
            Corpus::TierrayLuna => include_str!("../assets/lipsums/tierrayluna.xml"),
        }
    }

    pub fn text(self) -> String {
        text_from_raw_xml(self.raw_xml())
    }
}

/// The GUI offers words, sentences and paragraphs. The CLI also accepts characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    #[default]
    #[value(name = "paragraphs")]
    Paragraphs,
    #[value(name = "sentences")]
    Sentences,
    #[value(name = "words")]
    Words,
    #[value(name = "characters")]
    Characters,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    #[serde(default)]
    pub corpus: Corpus,
    #[serde(rename = "type", default)]
    pub feature: Feature,
    pub length: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    pub output: String,
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    let output = match usize::try_from(request.length) {
        Ok(length) if length > 0 => Generator::new(request.corpus).generate(length, request.feature),
        _ => String::new(),
    };
    GenerateResponse { output }
}

/// The text of the root's `<text>` child. The bundled corpora use no entities other than the predefined ones.
pub fn text_from_raw_xml(raw_xml: &str) -> String {
    let Some(start) = raw_xml.find("<text>").map(|i| i + "<text>".len()) else {
        return String::new();
    };
    let end = raw_xml[start..].find("</text>").map_or(raw_xml.len(), |i| start + i);
    raw_xml[start..end]
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Port of NLipsum's generator as forked by DevToys, including its random ranges with an exclusive upper bound.
pub struct Generator {
    corpus: Option<Corpus>,
    text: String,
    words: Vec<String>,
}

impl Generator {
    pub fn new(corpus: Corpus) -> Self {
        let mut generator = Self::from_text(corpus.text());
        generator.corpus = Some(corpus);
        generator
    }

    pub fn from_text(text: String) -> Self {
        let words = text
            .split(char::is_whitespace)
            .filter(|w| !w.trim().is_empty())
            .map(str::to_owned)
            .collect();
        Self {
            corpus: None,
            text,
            words,
        }
    }

    pub fn from_raw_xml(raw_xml: &str) -> Self {
        Self::from_text(text_from_raw_xml(raw_xml))
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn prepared_words(&self) -> &[String] {
        &self.words
    }

    pub fn generate(&self, count: usize, feature: Feature) -> String {
        let result = match feature {
            Feature::Paragraphs => self
                .generate_paragraphs(count, PARAGRAPH_MEDIUM, SENTENCE_MEDIUM)
                .concat(),
            Feature::Sentences => joined_with_trailing_space(self.generate_sentences(count, SENTENCE_MEDIUM)),
            Feature::Words => joined_with_trailing_space(self.generate_words(count)),
            Feature::Characters => self.generate_characters(count),
        };
        let result =
            if self.corpus == Some(Corpus::LoremIpsum) && matches!(feature, Feature::Sentences | Feature::Paragraphs) {
                apply_start_words(LOREM_IPSUM_START_TEXT, &result)
            } else {
                result
            };
        result.trim().to_owned()
    }

    /// The first `count` characters of the corpus, capped one below its length as in the original.
    pub fn generate_characters(&self, count: usize) -> String {
        let length = self.text.chars().count();
        let count = if count >= length {
            length.saturating_sub(1)
        } else {
            count
        };
        self.text.chars().take(count).collect()
    }

    pub fn generate_paragraphs(&self, count: usize, sentences: (usize, usize), words: (usize, usize)) -> Vec<String> {
        (0..count)
            .map(|_| {
                let sentence_count = random_int(sentences.0, sentences.1);
                format!(
                    "{}{PARAGRAPH_SEPARATOR}",
                    self.generate_sentences(sentence_count, words).join(" ")
                )
            })
            .collect()
    }

    pub fn generate_sentences(&self, count: usize, words: (usize, usize)) -> Vec<String> {
        (0..count)
            .map(|_| {
                capitalize(&format!(
                    "{}.",
                    self.generate_words(random_int(words.0, words.1)).join(" ")
                ))
            })
            .collect()
    }

    pub fn generate_words(&self, count: usize) -> Vec<String> {
        (0..count)
            .map(|_| {
                self.words
                    .get(random_int(0, self.words.len().saturating_sub(1)))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }
}

/// .NET's `Random.Next(min, max)`: `max` is exclusive and an empty range yields `min`.
fn random_int(min: usize, max: usize) -> usize {
    if max <= min { min } else { rand::random_range(min..max) }
}

fn joined_with_trailing_space(items: Vec<String>) -> String {
    items.into_iter().map(|item| item + " ").collect()
}

/// As the original, only capitalizes results longer than one character.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if text.chars().nth(1).is_some() => first.to_uppercase().chain(chars).collect(),
        _ => text.to_owned(),
    }
}

/// Replaces the first space-separated tokens of `original_text` by those of `start_text`.
fn apply_start_words(start_text: &str, original_text: &str) -> String {
    let start_tokens: Vec<&str> = start_text.split(' ').filter(|t| !t.is_empty()).collect();
    let end_tokens: Vec<&str> = original_text.split(' ').filter(|t| !t.is_empty()).collect();
    let words_needed = start_tokens.len().min(end_tokens.len());
    start_tokens[..words_needed]
        .iter()
        .chain(&end_tokens[words_needed..])
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Generate Lorem Ipsum (or similar) placeholder text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Text corpus to use.
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    corpus: Corpus,
    /// Whether words, sentences or paragraphs should be generated.
    #[arg(short = 't', long = "type", value_enum, ignore_case = true, default_value_t)]
    feature: Feature,
    /// Number of words, sentences or paragraphs to generate.
    #[arg(short, long, default_value_t = 1, allow_negative_numbers = true)]
    length: i64,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let Ok(length) = usize::try_from(args.length) else {
        return Ok(-1);
    };
    if length == 0 {
        return Ok(-1);
    }
    println!("{}", Generator::new(args.corpus).generate(length, args.feature));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW_TEXT: &str = "lorem ipsum dolor sit amet consetetur";

    #[test]
    fn load_xml() {
        let generator = Generator::from_raw_xml("<root><text>Lorem ipsum dolor sit amet</text></root>");
        assert_eq!(generator.text(), "Lorem ipsum dolor sit amet");
    }

    #[test]
    fn load_plain_text() {
        let generator = Generator::from_text("Lorem ipsum dolor sit amet".into());
        assert_eq!(generator.text(), "Lorem ipsum dolor sit amet");
    }

    #[test]
    fn default_corpus_contains_lorem_ipsum() {
        let generator = Generator::new(Corpus::LoremIpsum);
        assert_eq!(generator.text(), Corpus::LoremIpsum.text());
        assert!(
            generator
                .text()
                .trim_start()
                .starts_with("lorem ipsum dolor sit amet consetetur")
        );
    }

    #[test]
    fn prepare_words() {
        let generator = Generator::from_text(RAW_TEXT.into());
        assert_eq!(
            generator.prepared_words(),
            ["lorem", "ipsum", "dolor", "sit", "amet", "consetetur"]
        );
    }

    #[test]
    fn generate_words() {
        let generator = Generator::from_text(RAW_TEXT.into());
        let words = generator.generate_words(4);
        assert_eq!(words.len(), 4);
        for word in words {
            assert!(RAW_TEXT.contains(&word));
        }
    }

    #[test]
    fn generate_sentences() {
        let generator = Generator::from_text(Corpus::LoremIpsum.text());
        let sentences = generator.generate_sentences(5, SENTENCE_MEDIUM);
        assert_eq!(sentences.len(), 5);
        assert!(sentences.iter().all(|s| !s.is_empty()));
    }

    #[test]
    fn sentence_capitalization_and_punctuation() {
        let generator = Generator::from_text("this".into());
        assert_eq!(generator.generate_sentences(1, (1, 1)), ["This."]);
    }

    #[test]
    fn generate_paragraphs() {
        let generator = Generator::from_text(Corpus::LoremIpsum.text());
        let paragraphs = generator.generate_paragraphs(5, PARAGRAPH_MEDIUM, SENTENCE_MEDIUM);
        assert_eq!(paragraphs.len(), 5);
        assert!(paragraphs.iter().all(|p| !p.is_empty()));
    }

    #[test]
    fn generate_characters() {
        let generator = Generator::from_text(RAW_TEXT.into());
        assert_eq!(generator.generate_characters(10), &RAW_TEXT[..10]);
    }

    #[test]
    fn remove_empty_elements() {
        let generator = Generator::from_text(" lorem\t\nipsum  \r\n xxx ".into());
        assert_eq!(generator.prepared_words(), ["lorem", "ipsum", "xxx"]);
    }

    #[test]
    fn every_corpus_has_words() {
        for corpus in <Corpus as clap::ValueEnum>::value_variants() {
            assert!(Generator::new(*corpus).prepared_words().len() > 20, "{corpus:?}");
        }
    }

    #[test]
    fn lorem_ipsum_sentences_and_paragraphs_start_with_lorem_ipsum() {
        let generator = Generator::new(Corpus::LoremIpsum);
        for feature in [Feature::Sentences, Feature::Paragraphs] {
            assert!(
                generator
                    .generate(2, feature)
                    .starts_with("Lorem ipsum dolor sit amet ")
            );
        }
    }

    #[test]
    fn output_shapes() {
        let generator = Generator::new(Corpus::TheRaven);
        let words = generator.generate(7, Feature::Words);
        assert_eq!(words.split(' ').count(), 7);
        let sentences = generator.generate(3, Feature::Sentences);
        assert_eq!(sentences.matches('.').count(), 3);
        assert!(sentences.ends_with('.'));
        let paragraphs = generator.generate(3, Feature::Paragraphs);
        assert_eq!(paragraphs.split(PARAGRAPH_SEPARATOR).count(), 3);
    }

    #[test]
    fn non_positive_length_gives_empty_output() {
        let response = invoke(
            "generate",
            serde_json::json!({"corpus": "faust", "type": "words", "length": 0}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": ""}));
    }

    #[test]
    fn invoke_generates_words() {
        let response = invoke(
            "generate",
            serde_json::json!({"corpus": "childHarold", "type": "words", "length": 3}),
        )
        .unwrap();
        assert_eq!(response["output"].as_str().unwrap().split(' ').count(), 3);
    }
}
