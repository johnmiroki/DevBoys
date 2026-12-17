use std::sync::LazyLock;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "PasswordGenerator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E8C9}'),
        strings: "PasswordGenerator",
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

/// KeePass's "look-alike" set: characters easy to confuse with one another in many fonts.
pub const AMBIGUOUS_CHARACTERS: &str = "O0Il1|";

/// The EFF large word list for five dice (7776 words), by the Electronic Frontier Foundation,
/// CC BY 3.0 US, <https://www.eff.org/dice>. Each line is the dice roll, a tab and the word.
const EFF_LARGE_WORDLIST: &str = include_str!("../assets/eff_large_wordlist.txt");

static EFF_WORDS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    EFF_LARGE_WORDLIST
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(_, word)| word))
        .collect()
});

pub fn eff_words() -> &'static [&'static str] {
    &EFF_WORDS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum PasswordMode {
    /// Random characters from the selected sets.
    #[default]
    Characters,
    /// Random words from the EFF large word list.
    Passphrase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Capitalization {
    /// all words in lowercase.
    #[default]
    Lowercase,
    /// First letter of each word in uppercase.
    FirstLetter,
    /// ALL WORDS IN UPPERCASE.
    Uppercase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassphraseOptions {
    pub word_count: usize,
    pub separator: String,
    pub capitalization: Capitalization,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        PassphraseOptions {
            word_count: DEFAULT_WORD_COUNT,
            separator: DEFAULT_SEPARATOR.to_owned(),
            capitalization: Capitalization::default(),
        }
    }
}

pub const DEFAULT_WORD_COUNT: usize = 6;
pub const MAX_WORD_COUNT: usize = 64;
pub const DEFAULT_SEPARATOR: &str = "-";

/// `(/<[`{|` and `\` are left out on purpose by the original: they may not be suitable in a password.
pub const NON_ALPHANUMERIC: &str = "!\"#$%&')*+,-.:;=>?@]^_}~";
pub const LOWERCASE_LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
pub const UPPERCASE_LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const DIGITS: &str = "0123456789";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterSets {
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub special_characters: bool,
}

impl CharacterSets {
    fn any(self) -> bool {
        self.uppercase || self.lowercase || self.digits || self.special_characters
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub length: i64,
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub special_characters: bool,
    #[serde(default)]
    pub excluded_characters: String,
    pub count: i64,
    #[serde(default)]
    pub exclude_ambiguous: bool,
    #[serde(default)]
    pub mode: PasswordMode,
    #[serde(default = "default_word_count")]
    pub word_count: i64,
    #[serde(default = "default_separator")]
    pub separator: String,
    #[serde(default)]
    pub capitalization: Capitalization,
}

fn default_word_count() -> i64 {
    DEFAULT_WORD_COUNT as i64
}

fn default_separator() -> String {
    DEFAULT_SEPARATOR.to_owned()
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    /// One password per line.
    pub output: String,
    /// `NoCharacterSetsWarning` when no character set is selected.
    pub warning: Option<&'static str>,
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    if request.mode == PasswordMode::Passphrase {
        let options = PassphraseOptions {
            word_count: word_count(request.word_count),
            separator: request.separator.clone(),
            capitalization: request.capitalization,
        };
        let output = (0..request.count.max(0))
            .map(|_| generate_passphrase(&options))
            .collect::<Vec<_>>()
            .join("\n");
        return GenerateResponse { output, warning: None };
    }
    let sets = CharacterSets {
        uppercase: request.uppercase,
        lowercase: request.lowercase,
        digits: request.digits,
        special_characters: request.special_characters,
    };
    if !sets.any() {
        return GenerateResponse {
            output: String::new(),
            warning: Some("NoCharacterSetsWarning"),
        };
    }
    let length = usize::try_from(request.length).unwrap_or(0);
    let excluded = excluded_characters(&request.excluded_characters, request.exclude_ambiguous);
    let output = (0..request.count.max(0))
        .map(|_| generate_password(length, sets, &excluded))
        .filter(|password| !password.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    GenerateResponse { output, warning: None }
}

/// Each character is drawn from the combined sets and inserted at a random position, as in the original.
pub fn generate_password(length: usize, sets: CharacterSets, excluded_characters: &str) -> String {
    let candidates: Vec<char> = [
        (sets.uppercase, UPPERCASE_LETTERS),
        (sets.lowercase, LOWERCASE_LETTERS),
        (sets.digits, DIGITS),
        (sets.special_characters, NON_ALPHANUMERIC),
    ]
    .into_iter()
    .filter(|(enabled, _)| *enabled)
    .flat_map(|(_, set)| set.chars())
    .filter(|c| !excluded_characters.contains(*c))
    .collect();
    if candidates.is_empty() {
        return String::new();
    }

    let mut password = Vec::with_capacity(length);
    for _ in 0..length {
        let position = rand::random_range(0..=password.len());
        password.insert(position, candidates[rand::random_range(0..candidates.len())]);
    }
    password.into_iter().collect()
}

fn word_count(requested: i64) -> usize {
    usize::try_from(requested).unwrap_or(0).clamp(1, MAX_WORD_COUNT)
}

fn excluded_characters(excluded: &str, exclude_ambiguous: bool) -> String {
    if exclude_ambiguous {
        format!("{excluded}{AMBIGUOUS_CHARACTERS}")
    } else {
        excluded.to_owned()
    }
}

/// Words are drawn uniformly from the 7776 words, about 12.9 bits of entropy each.
pub fn generate_passphrase(options: &PassphraseOptions) -> String {
    let words = eff_words();
    (0..options.word_count)
        .map(|_| capitalize(words[rand::random_range(0..words.len())], options.capitalization))
        .collect::<Vec<_>>()
        .join(&options.separator)
}

fn capitalize(word: &str, capitalization: Capitalization) -> String {
    match capitalization {
        Capitalization::Lowercase => word.to_owned(),
        Capitalization::Uppercase => word.to_uppercase(),
        Capitalization::FirstLetter => {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        }
    }
}

/// Generate random passwords.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The length of the password to generate.
    #[arg(short, long, default_value_t = 30, allow_negative_numbers = true)]
    length: i64,
    /// Whether the generated password can include uppercase characters (ABCDEFGHIJKLMNOPQRSTUVWXYZ).
    #[arg(short, long, num_args = 0..=1, default_value_t = true, default_missing_value = "true", action = clap::ArgAction::Set)]
    uppercase: bool,
    /// Whether the generated password can include lowercase characters (abcdefghijklmnopqrstuvwxyz).
    #[arg(short = 'm', long, num_args = 0..=1, default_value_t = true, default_missing_value = "true", action = clap::ArgAction::Set)]
    lowercase: bool,
    /// Whether the generated password can include digits characters (0123456789).
    #[arg(short, long, num_args = 0..=1, default_value_t = true, default_missing_value = "true", action = clap::ArgAction::Set)]
    digits: bool,
    /// Whether the generated password can include special characters (!"#$%&')*+,-.:;=>?@]^_}~).
    #[arg(short, long, num_args = 0..=1, default_value_t = true, default_missing_value = "true", action = clap::ArgAction::Set)]
    special: bool,
    /// A set of characters that should not be used to generate the password.
    #[arg(short, long, default_value = "")]
    excluded: String,
    /// Also leave out look-alike characters (O0Il1|).
    #[arg(short = 'a', long, action = clap::ArgAction::SetTrue)]
    exclude_ambiguous: bool,
    /// Generate random characters or a passphrase of random words from the EFF large word list.
    #[arg(long, value_enum, default_value_t)]
    mode: PasswordMode,
    /// Number of words in a passphrase (1 to 64).
    #[arg(short, long, default_value_t = DEFAULT_WORD_COUNT, value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=MAX_WORD_COUNT as u64))]
    words: usize,
    /// Text placed between the words of a passphrase.
    #[arg(long, default_value = DEFAULT_SEPARATOR, allow_hyphen_values = true)]
    separator: String,
    /// Letter case of the words of a passphrase.
    #[arg(long, value_enum, default_value_t)]
    capitalization: Capitalization,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    println!("{}", password_from_args(&args));
    Ok(0)
}

fn password_from_args(args: &Args) -> String {
    if args.mode == PasswordMode::Passphrase {
        return generate_passphrase(&PassphraseOptions {
            word_count: args.words,
            separator: args.separator.clone(),
            capitalization: args.capitalization,
        });
    }
    let sets = CharacterSets {
        uppercase: args.uppercase,
        lowercase: args.lowercase,
        digits: args.digits,
        special_characters: args.special,
    };
    let excluded = excluded_characters(&args.excluded, args.exclude_ambiguous);
    generate_password(usize::try_from(args.length).unwrap_or(0), sets, &excluded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn contains_any(password: &str, characters: &str) -> bool {
        password.chars().any(|c| characters.contains(c))
    }

    #[test]
    fn generate_password_respects_options() {
        let cases: [(usize, bool, bool, bool, bool, &str); 7] = [
            (1, true, false, false, false, ""),
            (1, false, true, false, false, ""),
            (1, false, false, true, false, ""),
            (1, false, false, false, true, ""),
            (500, true, true, true, true, ""),
            (500, true, true, true, true, "bcdefghijklmnopqrstuvwxyz"),
            (500, false, true, false, false, "bcdefghijklmnopqrstuvwxyz"),
        ];
        for (length, uppercase, lowercase, digits, special_characters, excluded) in cases {
            let sets = CharacterSets {
                uppercase,
                lowercase,
                digits,
                special_characters,
            };
            let password = generate_password(length, sets, excluded);
            assert_eq!(password.chars().count(), length);
            assert_eq!(contains_any(&password, UPPERCASE_LETTERS), uppercase);
            assert_eq!(contains_any(&password, LOWERCASE_LETTERS), lowercase);
            assert_eq!(contains_any(&password, DIGITS), digits);
            assert_eq!(contains_any(&password, NON_ALPHANUMERIC), special_characters);
            assert!(!contains_any(&password, excluded));
        }
    }

    #[test]
    fn everything_excluded_gives_empty_password() {
        let sets = CharacterSets {
            uppercase: false,
            lowercase: false,
            digits: true,
            special_characters: false,
        };
        assert_eq!(generate_password(10, sets, DIGITS), "");
    }

    #[test]
    fn generates_one_password_per_line() {
        let response = invoke(
            "generate",
            serde_json::json!({
                "length": 12, "uppercase": true, "lowercase": true, "digits": true,
                "specialCharacters": false, "excludedCharacters": "", "count": 3,
            }),
        )
        .unwrap();
        let output = response["output"].as_str().unwrap();
        assert_eq!(output.lines().count(), 3);
        assert!(output.lines().all(|line| line.len() == 12));
        assert!(response["warning"].is_null());
    }

    #[test]
    fn warns_without_character_sets() {
        let response = generate(&GenerateRequest {
            length: 30,
            uppercase: false,
            lowercase: false,
            digits: false,
            special_characters: false,
            excluded_characters: String::new(),
            count: 1,
            exclude_ambiguous: false,
            mode: PasswordMode::Characters,
            word_count: 6,
            separator: "-".into(),
            capitalization: Capitalization::Lowercase,
        });
        assert_eq!(
            response,
            GenerateResponse {
                output: String::new(),
                warning: Some("NoCharacterSetsWarning")
            }
        );
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_options_can_turn_sets_off() {
        let cli = TestCli::try_parse_from([
            "password",
            "-l",
            "40",
            "-u",
            "false",
            "--lowercase",
            "false",
            "-s",
            "false",
        ])
        .unwrap();
        let password = password_from_args(&cli.args);
        assert_eq!(password.len(), 40);
        assert!(password.chars().all(|c| c.is_ascii_digit()));

        let cli = TestCli::try_parse_from(["password", "-e", "abc", "-d"]).unwrap();
        assert_eq!(password_from_args(&cli.args).len(), 30);
    }

    /// The bundled file is the EFF list unchanged: SHA-256 of https://www.eff.org/files/2016/07/18/eff_large_wordlist.txt
    /// as downloaded, 7776 unique words for the dice rolls 11111 to 66666, from "abacus" to "zoom".
    #[test]
    fn bundled_word_list_is_the_eff_large_list() {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(EFF_LARGE_WORDLIST.as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "addd35536511597a02fa0a9ff1e5284677b8883b83e986e43f15a3db996b903e");
        let words = eff_words();
        assert_eq!(words.len(), 7776);
        assert_eq!(words.iter().collect::<std::collections::HashSet<_>>().len(), 7776);
        assert_eq!((words[0], words[7775]), ("abacus", "zoom"));
        let rolls: Vec<&str> = EFF_LARGE_WORDLIST.lines().map(|line| &line[..5]).collect();
        assert_eq!((rolls[0], rolls[7775]), ("11111", "66666"));
    }

    #[test]
    fn passphrase_uses_words_separator_and_capitalization() {
        let words: std::collections::HashSet<&str> = eff_words().iter().copied().collect();
        let passphrase = generate_passphrase(&PassphraseOptions {
            word_count: 8,
            separator: " + ".into(),
            capitalization: Capitalization::Lowercase,
        });
        let parts: Vec<&str> = passphrase.split(" + ").collect();
        assert_eq!(parts.len(), 8);
        assert!(parts.iter().all(|word| words.contains(word)));

        let passphrase = generate_passphrase(&PassphraseOptions {
            word_count: 5,
            separator: String::new(),
            capitalization: Capitalization::FirstLetter,
        });
        assert_eq!(passphrase.chars().filter(char::is_ascii_uppercase).count(), 5);

        let passphrase = generate_passphrase(&PassphraseOptions {
            capitalization: Capitalization::Uppercase,
            ..PassphraseOptions::default()
        });
        // Four of the words contain a hyphen themselves.
        let hyphenated_words = eff_words().iter().filter(|word| word.contains('-')).count();
        assert_eq!(hyphenated_words, 4);
        assert!(passphrase.matches('-').count() >= DEFAULT_WORD_COUNT - 1);
        assert!(!passphrase.chars().any(|c| c.is_ascii_lowercase()));
    }

    #[test]
    fn capitalize_first_letter_keeps_hyphenated_words() {
        assert_eq!(capitalize("t-shirt", Capitalization::FirstLetter), "T-shirt");
        assert_eq!(capitalize("yo-yo", Capitalization::Uppercase), "YO-YO");
    }

    #[test]
    fn exclude_ambiguous_leaves_out_look_alikes() {
        let response = invoke(
            "generate",
            serde_json::json!({
                "length": 500, "uppercase": true, "lowercase": true, "digits": true,
                "specialCharacters": true, "count": 4, "excludeAmbiguous": true,
            }),
        )
        .unwrap();
        let output = response["output"].as_str().unwrap();
        assert_eq!(output.lines().count(), 4);
        assert!(!contains_any(output, AMBIGUOUS_CHARACTERS));
    }

    #[test]
    fn gui_generates_passphrases() {
        let response = invoke(
            "generate",
            serde_json::json!({
                "length": 30, "uppercase": false, "lowercase": false, "digits": false,
                "specialCharacters": false, "count": 3, "mode": "passphrase", "wordCount": 4,
                "separator": ".", "capitalization": "firstLetter",
            }),
        )
        .unwrap();
        assert!(response["warning"].is_null());
        let output = response["output"].as_str().unwrap();
        assert_eq!(output.lines().count(), 3);
        for line in output.lines() {
            assert_eq!(line.split('.').count(), 4);
            assert!(
                line.split('.')
                    .all(|word| word.starts_with(|c: char| c.is_ascii_uppercase()))
            );
        }
    }

    #[test]
    fn cli_passphrase_and_ambiguous_options() {
        let cli = TestCli::try_parse_from([
            "password",
            "--mode",
            "passphrase",
            "-w",
            "3",
            "--separator",
            "_",
            "--capitalization",
            "uppercase",
        ])
        .unwrap();
        let passphrase = password_from_args(&cli.args);
        assert_eq!(passphrase.split('_').count(), 3);
        assert_eq!(passphrase, passphrase.to_uppercase());

        let cli = TestCli::try_parse_from(["password", "-l", "300", "-a"]).unwrap();
        let password = password_from_args(&cli.args);
        assert_eq!(password.len(), 300);
        assert!(!contains_any(&password, AMBIGUOUS_CHARACTERS));

        assert!(TestCli::try_parse_from(["password", "-w", "0"]).is_err());
    }
}
