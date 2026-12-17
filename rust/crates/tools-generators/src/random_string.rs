use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::password::{AMBIGUOUS_CHARACTERS, DIGITS, LOWERCASE_LETTERS, UPPERCASE_LETTERS};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "RandomStringGenerator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E88D}'),
        strings: "RandomStringGenerator",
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

/// Every printable ASCII character that is neither a letter, a digit nor a space.
pub const SYMBOLS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
pub const MAX_LENGTH: usize = 4096;
pub const MAX_COUNT: usize = 10_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Alphabet {
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub custom: String,
    pub exclude_ambiguous: bool,
}

impl Alphabet {
    /// The selected characters, each once, so a character listed twice is not drawn more often.
    pub fn characters(&self) -> Vec<char> {
        let mut characters: Vec<char> = Vec::new();
        let sets = [
            (self.uppercase, UPPERCASE_LETTERS),
            (self.lowercase, LOWERCASE_LETTERS),
            (self.digits, DIGITS),
            (self.symbols, SYMBOLS),
            (true, self.custom.as_str()),
        ];
        for c in sets
            .into_iter()
            .filter(|(enabled, _)| *enabled)
            .flat_map(|(_, set)| set.chars())
        {
            if !characters.contains(&c) && !(self.exclude_ambiguous && AMBIGUOUS_CHARACTERS.contains(c)) {
                characters.push(c);
            }
        }
        characters
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub length: i64,
    pub count: i64,
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub symbols: bool,
    #[serde(default)]
    pub custom: String,
    #[serde(default)]
    pub exclude_ambiguous: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    /// One string per line.
    pub output: String,
    /// `NoCharactersWarning` when the selection leaves no character to draw from.
    pub warning: Option<&'static str>,
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    let alphabet = Alphabet {
        uppercase: request.uppercase,
        lowercase: request.lowercase,
        digits: request.digits,
        symbols: request.symbols,
        custom: request.custom.clone(),
        exclude_ambiguous: request.exclude_ambiguous,
    };
    let characters = alphabet.characters();
    if characters.is_empty() {
        return GenerateResponse {
            output: String::new(),
            warning: Some("NoCharactersWarning"),
        };
    }
    let length = clamp(request.length, MAX_LENGTH);
    let output = (0..clamp(request.count, MAX_COUNT))
        .map(|_| random_string(&characters, length))
        .collect::<Vec<_>>()
        .join("\n");
    GenerateResponse { output, warning: None }
}

fn clamp(value: i64, max: usize) -> usize {
    usize::try_from(value).unwrap_or(0).clamp(1, max)
}

/// Draws each character uniformly with the thread-local CSPRNG (ChaCha12 seeded from the operating system).
pub fn random_string(characters: &[char], length: usize) -> String {
    let mut rng = rand::rng();
    (0..length)
        .map(|_| characters[rng.random_range(0..characters.len())])
        .collect()
}

/// Generate random strings from chosen character sets with a cryptographically secure generator.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Number of characters in each string (1 to 4096).
    #[arg(short, long, default_value_t = 16, value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=MAX_LENGTH as u64))]
    length: usize,
    /// Number of strings to generate, one per line (1 to 10000).
    #[arg(short = 'n', long, default_value_t = 1, value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..=MAX_COUNT as u64))]
    count: usize,
    /// Leave out uppercase letters (A-Z).
    #[arg(long, action = clap::ArgAction::SetTrue)]
    no_uppercase: bool,
    /// Leave out lowercase letters (a-z).
    #[arg(long, action = clap::ArgAction::SetTrue)]
    no_lowercase: bool,
    /// Leave out digits (0-9).
    #[arg(long, action = clap::ArgAction::SetTrue)]
    no_digits: bool,
    /// Include ASCII symbols (!"#$%&'()*+,-./:;<=>?@[\]^_`{|}~).
    #[arg(short, long, action = clap::ArgAction::SetTrue)]
    symbols: bool,
    /// Extra characters to draw from, in addition to the selected sets.
    #[arg(short, long, default_value = "", allow_hyphen_values = true)]
    custom: String,
    /// Leave out look-alike characters (O0Il1|).
    #[arg(short = 'a', long, action = clap::ArgAction::SetTrue)]
    exclude_ambiguous: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    match strings_from_args(&args) {
        Some(output) => {
            println!("{output}");
            Ok(0)
        }
        None => {
            eprintln!("No characters to generate from: select at least one character set or custom characters.");
            Ok(-1)
        }
    }
}

fn strings_from_args(args: &Args) -> Option<String> {
    let alphabet = Alphabet {
        uppercase: !args.no_uppercase,
        lowercase: !args.no_lowercase,
        digits: !args.no_digits,
        symbols: args.symbols,
        custom: args.custom.clone(),
        exclude_ambiguous: args.exclude_ambiguous,
    };
    let characters = alphabet.characters();
    if characters.is_empty() {
        return None;
    }
    Some(
        (0..args.count)
            .map(|_| random_string(&characters, args.length))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// Python `string.punctuation`.
    #[test]
    fn symbols_are_ascii_punctuation() {
        assert_eq!(SYMBOLS, r##"!"#$%&'()*+,-./:;<=>?@[\]^_`{|}~"##);
        assert_eq!(SYMBOLS.len(), 32);
    }

    #[test]
    fn alphabet_dedupes_and_excludes_ambiguous() {
        let alphabet = Alphabet {
            digits: true,
            custom: "aab0".into(),
            exclude_ambiguous: true,
            ..Alphabet::default()
        };
        assert_eq!(alphabet.characters(), "23456789ab".chars().collect::<Vec<_>>());
        let all = Alphabet {
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            ..Alphabet::default()
        };
        assert_eq!(all.characters().len(), 26 + 26 + 10 + 32);
    }

    #[test]
    fn strings_use_only_the_selected_characters() {
        let response = invoke(
            "generate",
            serde_json::json!({
                "length": 64, "count": 50, "uppercase": false, "lowercase": true, "digits": true,
                "symbols": false, "custom": "#", "excludeAmbiguous": true,
            }),
        )
        .unwrap();
        let output = response["output"].as_str().unwrap();
        assert_eq!(output.lines().count(), 50);
        assert!(output.lines().all(|line| line.chars().count() == 64));
        let allowed: Vec<char> = "abcdefghijkmnopqrstuvwxyz23456789#".chars().collect();
        assert!(output.chars().filter(|c| *c != '\n').all(|c| allowed.contains(&c)));
        assert!(output.contains('#'));
    }

    #[test]
    fn warns_when_nothing_is_selected() {
        let response = generate(&GenerateRequest {
            length: 10,
            count: 1,
            uppercase: false,
            lowercase: false,
            digits: false,
            symbols: false,
            custom: "O0".into(),
            exclude_ambiguous: true,
        });
        assert_eq!(
            response,
            GenerateResponse {
                output: String::new(),
                warning: Some("NoCharactersWarning")
            }
        );
    }

    /// 200 000 draws over 10 digits: each count's expected value is 20 000 with a standard deviation of
    /// about 134, so a 6-sigma band catches a biased draw without failing by chance.
    #[test]
    fn draws_are_uniform() {
        let characters: Vec<char> = DIGITS.chars().collect();
        let sample = random_string(&characters, 200_000);
        for digit in DIGITS.chars() {
            let count = sample.chars().filter(|c| *c == digit).count();
            assert!((19_200..=20_800).contains(&count), "{digit}: {count}");
        }
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_options() {
        let cli = TestCli::try_parse_from([
            "randomstring",
            "-l",
            "40",
            "-n",
            "3",
            "--no-uppercase",
            "--no-lowercase",
            "-c",
            "-_",
            "-a",
        ])
        .unwrap();
        let output = strings_from_args(&cli.args).unwrap();
        assert_eq!(output.lines().count(), 3);
        assert!(
            output
                .lines()
                .all(|line| line.len() == 40 && line.chars().all(|c| "23456789-_".contains(c)))
        );

        let cli = TestCli::try_parse_from(["randomstring", "--no-uppercase", "--no-lowercase", "--no-digits"]).unwrap();
        assert!(strings_from_args(&cli.args).is_none());
        assert!(TestCli::try_parse_from(["randomstring", "-l", "0"]).is_err());
    }
}
