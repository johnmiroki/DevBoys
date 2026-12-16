use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "UUIDGenerator",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0106}'),
        strings: "UUIDGenerator",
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

/// The UI labels are the resource keys `UuidVersionOne`, `UuidVersionFour` and `UuidVersionSeven`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum UuidVersion {
    #[value(name = "one", alias = "1")]
    One,
    #[default]
    #[value(name = "four", alias = "4")]
    Four,
    #[value(name = "seven", alias = "7")]
    Seven,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    #[serde(default)]
    pub version: UuidVersion,
    pub hyphens: bool,
    pub uppercase: bool,
    pub count: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    /// One UUID per line.
    pub output: String,
}

pub fn generate(request: &GenerateRequest) -> GenerateResponse {
    let output = (0..request.count.max(1))
        .map(|_| generate_uuid(request.version, request.hyphens, request.uppercase))
        .collect::<Vec<_>>()
        .join("\n");
    GenerateResponse { output }
}

/// Version 1 uses a random node ID, as the original does instead of a MAC address.
pub fn generate_uuid(version: UuidVersion, hyphens: bool, uppercase: bool) -> String {
    let uuid = match version {
        UuidVersion::One => Uuid::now_v1(&rand::random::<[u8; 6]>()),
        UuidVersion::Four => Uuid::new_v4(),
        UuidVersion::Seven => Uuid::now_v7(),
    };
    let text = if hyphens {
        uuid.hyphenated().to_string()
    } else {
        uuid.simple().to_string()
    };
    if uppercase { text.to_ascii_uppercase() } else { text }
}

/// Generate UUIDs version 1, 4 (GUID) and 7.
#[derive(Debug, clap::Args)]
#[command(disable_help_flag = true)]
pub struct Args {
    /// The UUID version to generate.
    #[arg(short, long, value_enum, ignore_case = true, default_value_t)]
    version: UuidVersion,
    /// Whether the generated UUID should have hyphens or not.
    #[arg(short = 'h', long, num_args = 0..=1, default_value_t = true, default_missing_value = "true", action = clap::ArgAction::Set)]
    hyphens: bool,
    /// Whether the generated UUID should be in uppercase or not.
    #[arg(short, long, num_args = 0..=1, default_value_t = false, default_missing_value = "true", action = clap::ArgAction::Set)]
    uppercase: bool,
    /// Print help.
    #[arg(long, action = clap::ArgAction::Help)]
    help: Option<bool>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    println!("{}", generate_uuid(args.version, args.hyphens, args.uppercase));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn assert_uuid(uuid: &str, hyphens: bool, uppercase: bool, version: u8) {
        assert!(Uuid::parse_str(uuid).is_ok(), "{uuid}");
        assert_eq!(uuid.contains('-'), hyphens);
        assert_eq!(uuid.len(), if hyphens { 36 } else { 32 });
        let expected_case = if uppercase {
            uuid.to_ascii_uppercase()
        } else {
            uuid.to_ascii_lowercase()
        };
        assert_eq!(uuid, expected_case);
        let compact: Vec<char> = uuid.to_ascii_lowercase().chars().filter(|c| *c != '-').collect();
        assert_eq!(compact[12], char::from_digit(u32::from(version), 16).unwrap());
        assert!(matches!(compact[16], '8' | '9' | 'a' | 'b'));
    }

    #[test]
    fn generate_uuid_versions_and_formats() {
        for (version, number) in [(UuidVersion::One, 1), (UuidVersion::Four, 4), (UuidVersion::Seven, 7)] {
            for hyphens in [true, false] {
                for uppercase in [true, false] {
                    assert_uuid(&generate_uuid(version, hyphens, uppercase), hyphens, uppercase, number);
                }
            }
        }
    }

    #[test]
    fn generates_requested_count_with_minimum_of_one() {
        let response = invoke(
            "generate",
            serde_json::json!({"version": "seven", "hyphens": true, "uppercase": false, "count": 5}),
        )
        .unwrap();
        assert_eq!(response["output"].as_str().unwrap().lines().count(), 5);
        let response = generate(&GenerateRequest {
            version: UuidVersion::Four,
            hyphens: false,
            uppercase: false,
            count: 0,
        });
        assert_eq!(response.output.len(), 32);
    }

    #[derive(Debug, Parser)]
    struct TestCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_parses_original_option_names() {
        let cli = TestCli::try_parse_from(["uuid", "-h", "false", "-v", "Seven", "-u"]).unwrap();
        assert!(!cli.args.hyphens);
        assert!(cli.args.uppercase);
        assert_eq!(cli.args.version, UuidVersion::Seven);
        assert_uuid(
            &generate_uuid(cli.args.version, cli.args.hyphens, cli.args.uppercase),
            false,
            true,
            7,
        );
    }
}
