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
    let output = (0..request.count.max(0))
        .map(|_| generate_password(length, sets, &request.excluded_characters))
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
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    println!("{}", password_from_args(&args));
    Ok(0)
}

fn password_from_args(args: &Args) -> String {
    let sets = CharacterSets {
        uppercase: args.uppercase,
        lowercase: args.lowercase,
        digits: args.digits,
        special_characters: args.special,
    };
    generate_password(usize::try_from(args.length).unwrap_or(0), sets, &args.excluded)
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
}
