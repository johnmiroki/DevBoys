//! A Model Context Protocol server over standard input and output (newline-delimited JSON-RPC 2.0).
//!
//! Every `devboys` command is one MCP tool, with an input schema built from its clap arguments. A call runs the
//! command line in a child process, so a tool that panics or exits cannot take the server down, and the tool sees
//! exactly the arguments a shell user would give it.

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::Context;
use clap::builder::ValueParser;
use clap::{Arg, ArgAction};
use serde_json::{Map, Value, json};

/// Newest first; an `initialize` asking for another version gets the newest.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Longer values go to the child in a temporary file when the argument accepts a path to a file: Windows limits a
/// command line to 32,767 characters.
const COMMAND_LINE_VALUE_LIMIT: usize = 8 * 1024;

const SMART_DETECTION_TOOL: &str = "smartDetection";

const INSTRUCTIONS: &str = "DevBoys runs developer utilities locally, without network access: formatters, \
encoders and decoders, converters, generators, hashing, testers and text tools. Call `smartDetection` with a \
piece of text to find which tools fit it. Options that take a file accept a path; use absolute paths. Inputs \
named `input` accept either the text itself or a path to a file containing it.";

pub fn serve(cli_prefix: Vec<OsString>, args: &McpArgs) -> anyhow::Result<()> {
    let program = std::env::current_exe().context("cannot locate the DevBoys executable")?;
    let server = Server::new(program, cli_prefix, args).map_err(anyhow::Error::msg)?;
    let mut stdout = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.context("cannot read standard input")?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_message(&line) {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// Which tools the server offers: all of them unless groups or tools are named. Some clients pass only the first
/// few dozen tools to the model, and every tool's schema takes room in the conversation.
#[derive(Debug, Default, Clone, clap::Args)]
pub struct McpArgs {
    /// Offer only the tools of these groups, comma-separated
    #[arg(long, value_delimiter = ',', value_enum)]
    pub groups: Vec<ToolGroup>,
    /// Offer only these tools, comma-separated command names (for example jwt,base64,JsonFormatter)
    #[arg(long, value_delimiter = ',')]
    pub tools: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ToolGroup {
    Converters,
    Encoders,
    Formatters,
    Generators,
    Graphic,
    Testers,
    Text,
}

impl ToolGroup {
    fn command_names(self) -> Vec<String> {
        use clap::Subcommand;
        let group = clap::Command::new("group");
        let group = match self {
            Self::Converters => tools_converters::Command::augment_subcommands(group),
            Self::Encoders => tools_encoders_decoders::Command::augment_subcommands(group),
            Self::Formatters => tools_formatters::Command::augment_subcommands(group),
            Self::Generators => tools_generators::Command::augment_subcommands(group),
            Self::Graphic => tools_graphic::Command::augment_subcommands(group),
            Self::Testers => tools_testers::Command::augment_subcommands(group),
            Self::Text => tools_text::Command::augment_subcommands(group),
        };
        group
            .get_subcommands()
            .map(|command| command.get_name().to_owned())
            .collect()
    }
}

pub struct Server {
    cli: clap::Command,
    program: PathBuf,
    cli_prefix: Vec<OsString>,
    offered: Option<Vec<String>>,
}

impl Server {
    /// `program` followed by `cli_prefix` must run the `devboys` command line.
    pub fn new(program: PathBuf, cli_prefix: Vec<OsString>, args: &McpArgs) -> Result<Self, String> {
        let cli = crate::command();
        let offered = if args.groups.is_empty() && args.tools.is_empty() {
            None
        } else {
            let mut offered: Vec<String> = args.groups.iter().flat_map(|group| group.command_names()).collect();
            for tool in &args.tools {
                let command = cli
                    .get_subcommands()
                    .find(|command| {
                        command.get_name().eq_ignore_ascii_case(tool)
                            || command.get_all_aliases().any(|alias| alias.eq_ignore_ascii_case(tool))
                    })
                    .ok_or_else(|| format!("Unknown tool '{tool}'. Run `devboys --help` for the command names."))?;
                offered.push(command.get_name().to_owned());
            }
            Some(offered)
        };
        Ok(Self {
            cli,
            program,
            cli_prefix,
            offered,
        })
    }

    /// Answers one JSON-RPC message; notifications get no answer.
    pub fn handle_message(&self, message: &str) -> Option<Value> {
        let request: Value = match serde_json::from_str(message) {
            Ok(request) => request,
            Err(error) => return Some(error_response(Value::Null, -32700, &format!("Parse error: {error}"))),
        };
        let id = request.get("id").cloned()?;
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            return Some(error_response(id, -32600, "Invalid request: no method"));
        };
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        Some(match self.handle_request(method, &params) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => error_response(id, code, &message),
        })
    }

    fn handle_request(&self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => Ok(initialize_result(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.tool_definitions() })),
            "tools/call" => self.call_tool(params),
            _ => Err((-32601, format!("Method not found: {method}"))),
        }
    }

    pub fn tool_definitions(&self) -> Vec<Value> {
        let mut tools = vec![smart_detection_definition()];
        tools.extend(self.tool_commands().map(tool_definition));
        tools
    }

    fn tool_commands(&self) -> impl Iterator<Item = &clap::Command> {
        self.cli
            .get_subcommands()
            .filter(|command| !matches!(command.get_name(), "mcp" | "help"))
            .filter(|command| {
                self.offered
                    .as_ref()
                    .is_none_or(|offered| offered.iter().any(|name| name == command.get_name()))
            })
    }

    fn call_tool(&self, params: &Value) -> Result<Value, (i64, String)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((-32602, "Invalid params: no tool name".to_owned()))?;
        let empty = Map::new();
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => &empty,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => return Err((-32602, "Invalid params: arguments must be an object".to_owned())),
        };
        if name == SMART_DETECTION_TOOL {
            return Ok(smart_detection(self, arguments));
        }
        let command = self
            .tool_commands()
            .find(|command| command.get_name() == name)
            .ok_or_else(|| (-32602, format!("Unknown tool: {name}")))?;
        Ok(match command_line(command, arguments) {
            Ok(command_line) => self.run(command.get_name(), command_line),
            Err(message) => tool_result(message, true),
        })
    }

    fn run(&self, command_name: &str, mut command_line: CommandLine) -> Value {
        let files = match TemporaryFiles::write(&command_line.long_values) {
            Ok(files) => files,
            Err(error) => {
                return tool_result(
                    format!("Cannot write a temporary file for a long argument: {error}"),
                    true,
                );
            }
        };
        for (long_value, path) in command_line.long_values.iter().zip(&files.paths) {
            let mut arg = OsString::from(format!("--{}=", long_value.option));
            arg.push(path);
            command_line.args[long_value.index] = arg;
        }
        let mut child = Command::new(&self.program);
        child
            .args(&self.cli_prefix)
            .arg(command_name)
            .args(&command_line.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            child.creation_flags(CREATE_NO_WINDOW);
        }
        let output = match child.output() {
            Ok(output) => output,
            Err(error) => return tool_result(format!("Cannot run {}: {error}", self.program.display()), true),
        };
        drop(files);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if output.status.success() {
            tool_result(stdout.into_owned(), false)
        } else {
            let text = [stderr.trim_end(), stdout.trim_end()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                format!("{command_name} exited with {}", output.status)
            } else {
                text
            };
            tool_result(text, true)
        }
    }
}

fn initialize_result(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|requested| PROTOCOL_VERSIONS.contains(requested))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "devboys", "title": "DevBoys", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn smart_detection_definition() -> Value {
    json!({
        "name": SMART_DETECTION_TOOL,
        "title": "Smart detection",
        "description": "Find which DevBoys tools can handle a piece of text (JSON, JWT, Base64, a date, a cron \
            expression, a certificate...), most specific first, with the data type detected.",
        "inputSchema": {
            "type": "object",
            "properties": { "text": { "type": "string", "description": "The text to inspect" } },
            "required": ["text"],
            "additionalProperties": false,
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": false },
    })
}

/// The app tool each command runs, so smart detection can name the command to call.
const TOOL_COMMANDS: &[(&str, &str)] = &[
    ("AesEncryptorDecryptor", "aes"),
    ("AppIconGenerator", "appicon"),
    ("Base64FileEncoderDecoder", "base64file"),
    ("Base64ImageEncoderDecoder", "base64img"),
    ("Base64TextEncoderDecoder", "base64"),
    ("BitFlagCalculator", "bitflags"),
    ("ByteSizeConverter", "bytes"),
    ("BytesConverter", "textbytes"),
    ("CertificateDecoder", "certificate"),
    ("CharacterReference", "charref"),
    ("ChmodCalculator", "chmod"),
    ("ColorBlindnessSimulator", "colorblindsimulator"),
    ("ColorConverter", "colorconverter"),
    ("CronParser", "cronparser"),
    ("CssFormatter", "cssFormatter"),
    ("DateConverter", "date"),
    ("DateFormatBuilder", "dateformat"),
    ("DurationConverter", "duration"),
    ("EscapeUnescape", "escape"),
    ("GZipEncoderDecoder", "gzip"),
    ("HashAndChecksumGenerator", "checksum"),
    ("HtmlEncoderDecoder", "html"),
    ("HtmlFormatter", "htmlFormatter"),
    ("ImageConverter", "imageconverter"),
    ("ImageResizer", "imageresize"),
    ("IntegerRangeChecker", "intrange"),
    ("JSONPathTester", "jsonpathtester"),
    ("JavaScriptFormatter", "jsFormatter"),
    ("JsonDiff", "jsondiff"),
    ("JsonFormatter", "JsonFormatter"),
    ("JsonSchema", "jsonschema"),
    ("JsonTableConverter", "jsonToTable"),
    ("JsonToCodeTypes", "jsontypes"),
    ("JsonWebTokenEncoderDecoder", "jwt"),
    ("JsonYamlConverter", "jsonToYaml"),
    ("KeyPairGenerator", "keypair"),
    ("ListCompare", "listcompare"),
    ("LoremIpsumGenerator", "loremipsum"),
    ("MarkupConverter", "markup"),
    ("NumberBaseConverter", "numberbase"),
    ("PasswordGenerator", "password"),
    ("PasswordHasher", "passwordhash"),
    ("PathConverter", "path"),
    ("QRCodeEncoderDecoder", "qrcode"),
    ("RandomStringGenerator", "randomstring"),
    ("RegExTester", "regex"),
    ("SemVerTool", "semver"),
    ("SpExecuteSqlConverter", "spExecuteSql"),
    ("SqlFormatter", "sqlFormatter"),
    ("StackTraceFormatter", "stackTraceFormatter"),
    ("SubnetCalculator", "subnet"),
    ("TextAnalyzerAndUtilities", "textutilities"),
    ("TextCompare", "textcompare"),
    ("UUIDGenerator", "uuid"),
    ("UnicodeInspector", "unicode"),
    ("UrlEncoderDecoder", "url"),
    ("XMLTester", "xmltester"),
    ("XmlFormatter", "xmlFormatter"),
    ("YamlFormatter", "yamlFormatter"),
];

fn smart_detection(server: &Server, arguments: &Map<String, Value>) -> Value {
    let Some(text) = arguments.get("text").and_then(Value::as_str) else {
        return tool_result("Missing required argument: text".to_owned(), true);
    };
    let mut detected: Vec<Value> = Vec::new();
    for found in devtoys_core::detection::detect_text(text) {
        let command = TOOL_COMMANDS
            .iter()
            .find(|(tool, _)| *tool == found.tool_id)
            .map(|(_, command)| *command)
            .filter(|command| server.tool_commands().any(|candidate| candidate.get_name() == *command));
        if let Some(command) = command {
            detected.push(json!({ "tool": command, "dataType": found.data_type }));
        }
    }
    tool_result(Value::Array(detected).to_string(), false)
}

fn tool_arguments(command: &clap::Command) -> impl Iterator<Item = &Arg> {
    command
        .get_arguments()
        .filter(|arg| !matches!(arg.get_id().as_str(), "help" | "version"))
}

fn property_name(arg: &Arg) -> String {
    arg.get_long().map_or_else(|| arg.get_id().to_string(), str::to_owned)
}

fn is_flag(arg: &Arg) -> bool {
    matches!(arg.get_action(), ArgAction::SetTrue | ArgAction::SetFalse)
}

fn takes_many(arg: &Arg) -> bool {
    matches!(arg.get_action(), ArgAction::Append) || arg.get_num_args().is_some_and(|range| range.max_values() > 1)
}

fn writes_files(command: &clap::Command) -> bool {
    tool_arguments(command).any(|arg| property_name(arg).to_ascii_lowercase().starts_with("output"))
}

fn tool_definition(command: &clap::Command) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for arg in tool_arguments(command) {
        let name = property_name(arg);
        let mut schema = value_schema(arg);
        let description = arg
            .get_long_help()
            .or(arg.get_help())
            .map(ToString::to_string)
            .unwrap_or_default();
        if !description.is_empty() {
            schema.insert("description".to_owned(), Value::String(description));
        }
        let defaults: Vec<String> = arg
            .get_default_values()
            .iter()
            .map(|value| value.to_string_lossy().into_owned())
            .collect();
        if !is_flag(arg)
            && let Some(default) = defaults.first()
        {
            let default = if takes_many(arg) {
                Value::Array(defaults.iter().cloned().map(Value::String).collect())
            } else {
                typed_value(&schema, default)
            };
            schema.insert("default".to_owned(), default);
        }
        if arg.is_required_set() {
            required.push(Value::String(name.clone()));
        }
        properties.insert(name, Value::Object(schema));
    }
    let description = command
        .get_long_about()
        .or(command.get_about())
        .map(ToString::to_string)
        .unwrap_or_default();
    let aliases: Vec<&str> = command.get_all_aliases().collect();
    let description = if aliases.is_empty() {
        description
    } else {
        format!(
            "{description}. Command line: `devboys {}` (aliases: {})",
            command.get_name(),
            aliases.join(", ")
        )
    };
    json!({
        "name": command.get_name(),
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": { "readOnlyHint": !writes_files(command), "openWorldHint": false },
    })
}

fn typed_value(schema: &Map<String, Value>, text: &str) -> Value {
    match schema.get("type").and_then(Value::as_str) {
        Some("integer") => text
            .parse::<i64>()
            .map_or_else(|_| Value::String(text.to_owned()), Value::from),
        Some("number") => text
            .parse::<f64>()
            .map_or_else(|_| Value::String(text.to_owned()), Value::from),
        Some("boolean") => text
            .parse::<bool>()
            .map_or_else(|_| Value::String(text.to_owned()), Value::from),
        _ => Value::String(text.to_owned()),
    }
}

fn value_schema(arg: &Arg) -> Map<String, Value> {
    if is_flag(arg) {
        return json_object(json!({ "type": "boolean" }));
    }
    let parser = arg.get_value_parser();
    let possible_values: Vec<Value> = arg
        .get_possible_values()
        .iter()
        .filter(|value| !value.is_hide_set())
        .map(|value| Value::String(value.get_name().to_owned()))
        .collect();
    let item = if parser.type_id() == ValueParser::bool().type_id() {
        json!({ "type": "boolean" })
    } else if !possible_values.is_empty() {
        json!({ "type": "string", "enum": possible_values })
    } else if is_integer_parser(parser) {
        json!({ "type": "integer" })
    } else if is_float_parser(parser) {
        json!({ "type": "number" })
    } else {
        json!({ "type": "string" })
    };
    if takes_many(arg) {
        json_object(json!({ "type": "array", "items": item }))
    } else {
        json_object(item)
    }
}

fn json_object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

macro_rules! parser_is_one_of {
    ($parser:expr, $($type:ty),+) => {
        $( $parser.type_id() == ValueParser::from(clap::value_parser!($type)).type_id() )||+
    };
}

fn is_integer_parser(parser: &ValueParser) -> bool {
    parser_is_one_of!(parser, u8, u16, u32, u64, i8, i16, i32, i64)
        || parser.type_id() == ValueParser::new(clap::builder::RangedU64ValueParser::<usize>::new()).type_id()
}

fn is_float_parser(parser: &ValueParser) -> bool {
    parser_is_one_of!(parser, f32, f64)
}

/// Arguments for the child command line. Each long value replaces `args[index]` with `--option=<file>`.
#[derive(Debug, Default, PartialEq)]
pub struct CommandLine {
    pub args: Vec<OsString>,
    pub long_values: Vec<LongValue>,
}

#[derive(Debug, PartialEq)]
pub struct LongValue {
    pub index: usize,
    pub option: String,
    pub text: String,
}

/// Files holding long argument values for one call, in a new private directory that is deleted when dropped.
struct TemporaryFiles {
    _directory: Option<tempfile::TempDir>,
    paths: Vec<PathBuf>,
}

impl TemporaryFiles {
    fn write(values: &[LongValue]) -> std::io::Result<Self> {
        if values.is_empty() {
            return Ok(Self {
                _directory: None,
                paths: Vec::new(),
            });
        }
        let mut builder = tempfile::Builder::new();
        builder.prefix("devboys-mcp-");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            builder.permissions(std::fs::Permissions::from_mode(0o700));
            options.mode(0o600);
        }
        let directory = builder.tempdir()?;
        let mut paths = Vec::new();
        for (number, value) in values.iter().enumerate() {
            let path = directory.path().join(format!("{}-{number}.txt", value.option));
            options.open(&path)?.write_all(value.text.as_bytes())?;
            paths.push(path);
        }
        Ok(Self {
            _directory: Some(directory),
            paths,
        })
    }
}

/// Arguments whose help says they take the text or a path to a file holding it.
fn accepts_file(arg: &Arg) -> bool {
    let help = arg
        .get_long_help()
        .or(arg.get_help())
        .map(|help| help.to_string().to_ascii_lowercase());
    !property_name(arg).to_ascii_lowercase().starts_with("output")
        && help.is_some_and(|help| help.contains("path to a file") || help.contains("path to the file"))
}

pub fn command_line(command: &clap::Command, arguments: &Map<String, Value>) -> Result<CommandLine, String> {
    let mut line = CommandLine::default();
    let mut positionals = Vec::new();
    for (key, value) in arguments {
        let arg = tool_arguments(command)
            .find(|arg| property_name(arg).eq_ignore_ascii_case(key))
            .ok_or_else(|| format!("Unknown argument '{key}' for {}", command.get_name()))?;
        let name = property_name(arg);
        let values: Vec<String> = match value {
            Value::Null => continue,
            Value::Bool(set) if is_flag(arg) => {
                let wanted_on = matches!(arg.get_action(), ArgAction::SetTrue);
                if *set == wanted_on {
                    line.args.push(format!("--{name}").into());
                }
                continue;
            }
            Value::Array(items) => items
                .iter()
                .map(|item| scalar_text(key, item))
                .collect::<Result<_, _>>()?,
            scalar => vec![scalar_text(key, scalar)?],
        };
        if values.len() > 1 && !takes_many(arg) {
            return Err(format!("Argument '{key}' takes one value"));
        }
        for text in values {
            if arg.get_long().is_none() {
                positionals.push(OsString::from(text));
            } else if text.len() > COMMAND_LINE_VALUE_LIMIT && accepts_file(arg) {
                line.long_values.push(LongValue {
                    index: line.args.len(),
                    option: name.clone(),
                    text,
                });
                line.args.push(OsString::new());
            } else {
                line.args.push(format!("--{name}={text}").into());
            }
        }
    }
    let missing: Vec<String> = tool_arguments(command)
        .filter(|arg| arg.is_required_set())
        .map(property_name)
        .filter(|name| !arguments.keys().any(|key| key.eq_ignore_ascii_case(name)))
        .collect();
    if !missing.is_empty() {
        return Err(format!("Missing required argument: {}", missing.join(", ")));
    }
    if !positionals.is_empty() {
        line.args.push("--".into());
        line.args.extend(positionals);
    }
    Ok(line)
}

fn scalar_text(key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        Value::Bool(flag) => Ok(flag.to_string()),
        _ => Err(format!("Argument '{key}' must be a string, number or boolean")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// App tools whose output only makes sense on screen.
    const APP_ONLY_TOOLS: &[&str] = &["MarkdownPreview"];

    fn server() -> Server {
        Server::new(PathBuf::from("devboys"), Vec::new(), &McpArgs::default()).unwrap()
    }

    fn offered_names(args: &McpArgs) -> Vec<String> {
        Server::new(PathBuf::from("devboys"), Vec::new(), args)
            .unwrap()
            .tool_definitions()
            .into_iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn offers_only_the_groups_and_tools_asked_for() {
        let text = offered_names(&McpArgs {
            groups: vec![ToolGroup::Testers],
            tools: vec!["JWT".to_owned()],
        });
        assert_eq!(text[0], SMART_DETECTION_TOOL);
        assert!(text.contains(&"regex".to_owned()) && text.contains(&"jsonpathtester".to_owned()));
        assert!(text.contains(&"jwt".to_owned()));
        assert!(!text.contains(&"base64".to_owned()));

        let by_alias = offered_names(&McpArgs {
            groups: Vec::new(),
            tools: vec!["b64".to_owned()],
        });
        assert_eq!(by_alias, [SMART_DETECTION_TOOL, "base64"]);

        let unknown = Server::new(
            PathBuf::new(),
            Vec::new(),
            &McpArgs {
                groups: Vec::new(),
                tools: vec!["nope".to_owned()],
            },
        );
        assert!(unknown.is_err());
    }

    #[test]
    fn every_command_belongs_to_a_group() {
        let grouped: Vec<String> = [
            ToolGroup::Converters,
            ToolGroup::Encoders,
            ToolGroup::Formatters,
            ToolGroup::Generators,
            ToolGroup::Graphic,
            ToolGroup::Testers,
            ToolGroup::Text,
        ]
        .into_iter()
        .flat_map(ToolGroup::command_names)
        .collect();
        for command in server().tool_commands() {
            assert!(
                grouped.iter().any(|name| name == command.get_name()),
                "{}",
                command.get_name()
            );
        }
    }

    fn definition(name: &str) -> Value {
        server()
            .tool_definitions()
            .into_iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("no tool {name}"))
    }

    fn arguments(value: Value) -> Map<String, Value> {
        json_object(value)
    }

    fn subcommand(name: &str) -> clap::Command {
        crate::command().find_subcommand(name).unwrap().clone()
    }

    #[test]
    fn every_command_is_a_tool() {
        let names: Vec<Value> = server()
            .tool_definitions()
            .into_iter()
            .map(|tool| tool["name"].clone())
            .collect();
        for command in crate::command().get_subcommands() {
            let expected = !matches!(command.get_name(), "mcp" | "help");
            assert_eq!(
                names.contains(&json!(command.get_name())),
                expected,
                "{}",
                command.get_name()
            );
        }
        assert!(names.contains(&json!(SMART_DETECTION_TOOL)));
    }

    #[test]
    fn schemas_follow_the_clap_arguments() {
        let base64 = definition("base64");
        let schema = &base64["inputSchema"];
        assert_eq!(schema["required"], json!(["input"]));
        assert_eq!(schema["properties"]["conversion"]["enum"], json!(["encode", "decode"]));
        assert_eq!(schema["properties"]["conversion"]["default"], json!("encode"));
        assert_eq!(base64["annotations"]["readOnlyHint"], json!(false));
        assert_eq!(base64["annotations"]["openWorldHint"], json!(false));

        let list_compare = definition("listcompare");
        let case_sensitive = &list_compare["inputSchema"]["properties"]["casesensitive"];
        assert_eq!(case_sensitive["type"], json!("boolean"), "{list_compare:#}");
        assert_eq!(case_sensitive["default"], json!(false));
    }

    #[test]
    fn every_app_tool_has_a_command_or_is_app_only() {
        let server = server();
        for tool in devtoys_core::tools() {
            let id = tool.info.id;
            if APP_ONLY_TOOLS.contains(&id) {
                continue;
            }
            let command = TOOL_COMMANDS
                .iter()
                .find(|(tool, _)| *tool == id)
                .unwrap_or_else(|| panic!("{id} is missing from TOOL_COMMANDS"))
                .1;
            assert!(
                server.tool_commands().any(|candidate| candidate.get_name() == command),
                "{id} maps to {command}, which is not a command"
            );
        }
    }

    #[test]
    fn arguments_become_long_options() {
        let line = command_line(
            &subcommand("base64"),
            &arguments(json!({ "input": "-x", "conversion": "decode", "outputFile": null })),
        )
        .unwrap();
        assert_eq!(line.args, ["--input=-x", "--conversion=decode"]);
        assert!(line.long_values.is_empty());
    }

    #[test]
    fn flags_are_given_only_when_set() {
        let command = clap::Command::new("t").arg(Arg::new("pretty").long("pretty").action(ArgAction::SetTrue));
        assert_eq!(
            tool_definition(&command)["inputSchema"]["properties"]["pretty"]["type"],
            json!("boolean")
        );
        let on = command_line(&command, &arguments(json!({ "pretty": true }))).unwrap();
        assert_eq!(on.args, ["--pretty"]);
        let off = command_line(&command, &arguments(json!({ "pretty": false }))).unwrap();
        assert!(off.args.is_empty());
    }

    #[test]
    fn boolean_values_are_spelled_out() {
        let line = command_line(
            &subcommand("listcompare"),
            &arguments(json!({ "filea": "a.txt", "fileb": "b.txt", "casesensitive": true })),
        )
        .unwrap();
        assert!(
            line.args.contains(&OsString::from("--casesensitive=true")),
            "{:?}",
            line.args
        );
    }

    #[test]
    fn long_values_go_through_files() {
        let text = "a".repeat(COMMAND_LINE_VALUE_LIMIT + 1);
        let line = command_line(
            &subcommand("textcompare"),
            &arguments(json!({ "original": "short", "modified": text })),
        )
        .unwrap();
        assert_eq!(line.args[0], "--original=short");
        assert_eq!(
            line.long_values,
            [LongValue {
                index: 1,
                option: "modified".to_owned(),
                text: text.clone()
            }]
        );

        let files = TemporaryFiles::write(&line.long_values).unwrap();
        assert_eq!(std::fs::read_to_string(&files.paths[0]).unwrap(), text);
        let directory = files._directory.as_ref().unwrap().path().to_owned();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        drop(files);
        assert!(!directory.exists());
    }

    #[test]
    fn bad_arguments_are_reported() {
        let command = subcommand("base64");
        assert_eq!(
            command_line(&command, &arguments(json!({ "nope": 1, "input": "x" }))).unwrap_err(),
            "Unknown argument 'nope' for base64"
        );
        assert_eq!(
            command_line(&command, &Map::new()).unwrap_err(),
            "Missing required argument: input"
        );
        assert!(command_line(&command, &arguments(json!({ "input": { "a": 1 } }))).is_err());
    }

    #[test]
    fn protocol_errors_and_notifications() {
        let server = server();
        assert_eq!(
            server.handle_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            None
        );
        assert_eq!(server.handle_message("{").unwrap()["error"]["code"], json!(-32700));
        let unknown = server
            .handle_message(r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#)
            .unwrap();
        assert_eq!(unknown["error"]["code"], json!(-32601));
        let tool = server
            .handle_message(r#"{"jsonrpc":"2.0","id":"a","method":"tools/call","params":{"name":"nope"}}"#)
            .unwrap();
        assert_eq!(tool["id"], json!("a"));
        assert_eq!(tool["error"]["code"], json!(-32602));
    }

    #[test]
    fn negotiates_the_protocol_version() {
        let server = server();
        let answer = |version: &str| {
            let message =
                json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": version } });
            server.handle_message(&message.to_string()).unwrap()["result"]["protocolVersion"].clone()
        };
        assert_eq!(answer("2025-06-18"), json!("2025-06-18"));
        assert_eq!(answer("1999-01-01"), json!(PROTOCOL_VERSIONS[0]));
    }

    #[test]
    fn smart_detection_names_the_tool_to_call() {
        let result = smart_detection(&server(), &arguments(json!({ "text": "aGVsbG8gd29ybGQ=" })));
        let detected: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(detected[0]["tool"], json!("base64"));
        assert_eq!(detected[0]["dataType"], json!("Base64Text"));
    }
}
