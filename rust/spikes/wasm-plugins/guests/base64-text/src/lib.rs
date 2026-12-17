wit_bindgen::generate!({ world: "tool-plugin", path: "../../wit" });

use devtoys_api::EncodingConversion;
use exports::devboys::plugin::tool::{
    CliCommand, CliOption, CliResult, Detector, Guest, Icon, InputFile, OptionType, ToolError, ToolInfo,
};
use serde_json::Value;
use tools_encoders_decoders::base64_text::{self, Base64Encoding};

include!(concat!(env!("OUT_DIR"), "/strings.rs"));

struct Plugin;

impl Guest for Plugin {
    fn info() -> ToolInfo {
        let info = base64_text::ENTRY.info;
        ToolInfo {
            id: info.id.into(),
            group: info.group.into(),
            icon: Icon { font: "DevToys-Tools-Icons".into(), glyph: info.icon.glyph.to_string() },
            strings: info.strings.into(),
            accepted_data_types: info.accepted_data_types.iter().map(|t| t.to_string()).collect(),
        }
    }

    fn strings(locale: String) -> Option<String> {
        bundled_strings(&locale).map(str::to_owned)
    }

    fn view() -> String {
        include_str!("../../../views/Base64TextEncoderDecoder.json").into()
    }

    fn invoke(op: String, payload: String, _files: Vec<InputFile>) -> Result<String, ToolError> {
        let payload: Value = serde_json::from_str(&payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
        (base64_text::ENTRY.invoke)(&op, payload)
            .map(|response| response.to_string())
            .map_err(|error| match error {
                devtoys_api::ToolError::UnknownOperation(op) => ToolError::UnknownOperation(op),
                devtoys_api::ToolError::InvalidPayload(message) => ToolError::InvalidPayload(message),
                other => ToolError::Failed(other.to_string()),
            })
    }

    fn cli_commands() -> Vec<CliCommand> {
        let choice = |long: &str, short, values: &[&str]| CliOption {
            long: long.into(),
            short: Some(short),
            help: format!("{}OptionDescription", capitalize(long)),
            kind: OptionType::Choice(values.iter().map(|v| v.to_string()).collect()),
            default_value: Some(values[0].into()),
            required: false,
            multiple: false,
        };
        vec![CliCommand {
            name: "base64".into(),
            aliases: vec!["b64".into()],
            about: "Description".into(),
            options: vec![
                CliOption {
                    long: "input".into(),
                    short: Some('i'),
                    help: "InputOptionDescription".into(),
                    kind: OptionType::TextOrFile,
                    default_value: None,
                    required: true,
                    multiple: false,
                },
                CliOption {
                    long: "outputFile".into(),
                    short: Some('o'),
                    help: "OutputFileOptionDescription".into(),
                    kind: OptionType::OutputFile,
                    default_value: None,
                    required: false,
                    multiple: false,
                },
                choice("conversion", 'c', &["encode", "decode"]),
                choice("encoding", 'e', &["utf8", "ascii"]),
            ],
        }]
    }

    /// The same behaviour as `base64_text::run`, which cannot be reused as is: it reads `--input`
    /// with `Path::is_file`, which is always false in the sandbox, so a path would be encoded as text.
    fn run_cli(command: String, args: String, _files: Vec<InputFile>) -> CliResult {
        let failure = |message: String| CliResult { exit_code: -1, stdout: String::new(), stderr: message, outputs: vec![] };
        if command != "base64" {
            return failure(format!("unknown command '{command}'"));
        }
        let Ok(args) = serde_json::from_str::<Value>(&args) else {
            return failure("invalid arguments".into());
        };
        let input = args["input"].as_str().unwrap_or_default();
        let encoding = match args["encoding"].as_str() {
            Some("ascii") => Base64Encoding::Ascii,
            _ => Base64Encoding::Utf8,
        };
        let conversion = match args["conversion"].as_str() {
            Some("decode") => EncodingConversion::Decode,
            _ => EncodingConversion::Encode,
        };
        let output = match conversion {
            EncodingConversion::Encode => base64_text::text_to_base64(input, encoding),
            EncodingConversion::Decode if !base64_text::is_base64_strict(input) => {
                return failure("Invalid Base64 text.".into());
            }
            EncodingConversion::Decode => base64_text::base64_to_text(input, encoding),
        };
        CliResult { exit_code: 0, stdout: output, stderr: String::new(), outputs: vec![] }
    }

    fn detectors() -> Vec<Detector> {
        vec![Detector { data_type: "Base64Text".into(), base: Some("Text".into()), pattern: None }]
    }

    fn detect(data_type: String, text: String) -> bool {
        data_type == "Base64Text"
            && text.trim().parse::<i64>().is_err()
            && !text.trim().is_empty()
            && base64_text::is_base64_strict(text.trim())
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

export!(Plugin);
