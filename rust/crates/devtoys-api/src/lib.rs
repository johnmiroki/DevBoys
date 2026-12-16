pub mod cli;
pub mod data_types;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum ToolError {
    #[error("unknown tool '{0}'")]
    UnknownTool(String),
    #[error("unknown operation '{0}'")]
    UnknownOperation(String),
    #[error("invalid payload: {0}")]
    InvalidPayload(String),
    #[error("{0}")]
    Failed(String),
}

pub type ToolResult<T> = Result<T, ToolError>;

pub type InvokeFn = fn(&str, Value) -> ToolResult<Value>;

/// A glyph of one of the bundled icon fonts.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Icon {
    pub font: IconFont,
    pub glyph: char,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub enum IconFont {
    #[serde(rename = "DevToys-Tools-Icons")]
    DevToysTools,
    #[serde(rename = "FluentSystemIcons")]
    Fluent,
}

impl Icon {
    pub const fn tools(glyph: char) -> Self {
        Icon {
            font: IconFont::DevToysTools,
            glyph,
        }
    }

    pub const fn fluent(glyph: char) -> Self {
        Icon {
            font: IconFont::Fluent,
            glyph,
        }
    }
}

/// Static description of a GUI tool. Display texts are looked up by the UI in the
/// i18n namespace `strings` under the keys `ShortDisplayTitle`, `LongDisplayTitle`,
/// `Description` and `SearchKeywords`, as in the original resource files.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub id: &'static str,
    pub group: &'static str,
    pub icon: Icon,
    pub strings: &'static str,
    pub accepted_data_types: &'static [&'static str],
}

/// A tool group. Its display title is the key `DisplayTitle` in the i18n namespace `strings`.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupInfo {
    pub id: &'static str,
    pub icon: Icon,
    pub strings: &'static str,
}

pub struct ToolEntry {
    pub info: ToolInfo,
    pub invoke: InvokeFn,
}

/// Deserializes `payload` into the operation's request type, runs `operation` and serializes its response.
pub fn call<Request, Response>(
    payload: Value,
    operation: impl FnOnce(Request) -> ToolResult<Response>,
) -> ToolResult<Value>
where
    Request: DeserializeOwned,
    Response: Serialize,
{
    let request = serde_json::from_value(payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
    let response = operation(request)?;
    serde_json::to_value(response).map_err(|e| ToolError::Failed(e.to_string()))
}

pub fn unknown_operation(op: &str) -> ToolResult<Value> {
    Err(ToolError::UnknownOperation(op.to_owned()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum EncodingConversion {
    #[default]
    Encode,
    Decode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Indentation {
    #[default]
    TwoSpaces,
    FourSpaces,
    OneTab,
    Minified,
}

impl Indentation {
    pub fn unit(self) -> &'static str {
        match self {
            Indentation::TwoSpaces => "  ",
            Indentation::FourSpaces => "    ",
            Indentation::OneTab => "\t",
            Indentation::Minified => "",
        }
    }
}

/// Binary content sent by the UI: a file the user picked or dropped, or bytes from the clipboard.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(untagged)]
pub enum BinaryInput {
    Path { path: String },
    Base64 { base64: String },
}

impl BinaryInput {
    pub fn read(&self) -> ToolResult<Vec<u8>> {
        use base64::Engine;
        match self {
            BinaryInput::Path { path } => std::fs::read(path).map_err(|e| ToolError::Failed(format!("{path}: {e}"))),
            BinaryInput::Base64 { base64 } => base64::engine::general_purpose::STANDARD
                .decode(base64)
                .map_err(|e| ToolError::InvalidPayload(e.to_string())),
        }
    }
}
