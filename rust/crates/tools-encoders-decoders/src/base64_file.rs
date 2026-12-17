use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{
    BinaryInput, EncodingConversion, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "Base64FileEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F379}'),
        strings: "Base64FileEncoderDecoder",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "encodeFile" => call(payload, |r: EncodeFileRequest| encode_file(&r)),
        "decode" => call(payload, |r: DecodeRequest| Ok(decode(&r.input))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeFileRequest {
    pub file: BinaryInput,
    /// Name of the file, used for its type when the content does not reveal it. Defaults to the name in `file.path`.
    #[serde(default)]
    pub file_name: Option<String>,
    /// Writes a `data:<MIME type>;base64,` URI instead of bare Base64.
    #[serde(default)]
    pub data_uri: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EncodeFileResponse {
    pub output: String,
    pub mime_type: String,
    pub size: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeRequest {
    pub input: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DecodeResponse {
    /// The decoded file. `base64` is its normalized content, to save as a file named `file.{extension}`.
    #[serde(rename_all = "camelCase")]
    File {
        base64: String,
        mime_type: String,
        extension: String,
        size: usize,
    },
    Empty,
    /// The text is not Base64 or a Base64 data URI: the `InvalidBase64` string key.
    Invalid,
}

const OCTET_STREAM: &str = "application/octet-stream";

/// MIME types of common files `infer` cannot recognize from their content, with their extensions.
const KNOWN_TYPES: &[(&str, &str)] = &[
    ("txt", "text/plain"),
    ("csv", "text/csv"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("css", "text/css"),
    ("js", "text/javascript"),
    ("json", "application/json"),
    ("xml", "application/xml"),
    ("svg", "image/svg+xml"),
    ("md", "text/markdown"),
    ("yaml", "application/yaml"),
    ("yml", "application/yaml"),
    ("bin", OCTET_STREAM),
];

/// The MIME type and extension of `bytes`: from their content, then from the file name, then `text/plain` for
/// UTF-8 text and `application/octet-stream` for anything else.
pub fn detect_type(bytes: &[u8], file_name: Option<&str>) -> (String, String) {
    if let Some(kind) = infer::get(bytes) {
        return (kind.mime_type().to_owned(), kind.extension().to_owned());
    }
    let extension = file_name
        .and_then(|name| Path::new(name).extension())
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if let Some(&(extension, mime_type)) = extension
        .as_deref()
        .and_then(|wanted| KNOWN_TYPES.iter().find(|(known, _)| *known == wanted))
    {
        return (mime_type.to_owned(), extension.to_owned());
    }
    if std::str::from_utf8(bytes).is_ok() {
        return ("text/plain".to_owned(), "txt".to_owned());
    }
    (OCTET_STREAM.to_owned(), extension.unwrap_or_else(|| "bin".to_owned()))
}

fn extension_for_mime(mime_type: &str) -> Option<&'static str> {
    KNOWN_TYPES
        .iter()
        .find(|(_, known)| known.eq_ignore_ascii_case(mime_type))
        .map(|(extension, _)| *extension)
}

pub fn encode_file(request: &EncodeFileRequest) -> ToolResult<EncodeFileResponse> {
    let file_name = match (&request.file_name, &request.file) {
        (Some(name), _) => Some(name.as_str()),
        (None, BinaryInput::Path { path }) => Some(path.as_str()),
        (None, BinaryInput::Base64 { .. }) => None,
    };
    Ok(encode_bytes(&request.file.read()?, file_name, request.data_uri))
}

pub fn encode_bytes(bytes: &[u8], file_name: Option<&str>, data_uri: bool) -> EncodeFileResponse {
    let (mime_type, _) = detect_type(bytes, file_name);
    let base64 = STANDARD.encode(bytes);
    let output = if data_uri {
        format!("data:{mime_type};base64,{base64}")
    } else {
        base64
    };
    EncodeFileResponse {
        output,
        mime_type,
        size: bytes.len(),
    }
}

/// Splits a `data:` URI into its MIME type (empty when absent) and Base64 data; `None` for text without the prefix.
fn split_data_uri(text: &str) -> Option<(&str, &str)> {
    let prefix = text.get(..5).filter(|prefix| prefix.eq_ignore_ascii_case("data:"))?;
    let rest = &text[prefix.len()..];
    let (header, data) = rest.split_once(',')?;
    let mut parameters = header.split(';');
    let mime_type = parameters.next().unwrap_or_default();
    parameters
        .any(|parameter| parameter.eq_ignore_ascii_case("base64"))
        .then_some((mime_type.trim(), data))
}

/// Decodes Base64 or a Base64 data URI to bytes and reports the type of the content.
pub fn decode(input: &str) -> DecodeResponse {
    let text = input.trim();
    if text.is_empty() {
        return DecodeResponse::Empty;
    }
    let (declared_type, data) = split_data_uri(text).unwrap_or(("", text));
    let Some(bytes) = crate::byte_formats::parse_base64(data) else {
        return DecodeResponse::Invalid;
    };
    let (mut mime_type, mut extension) = detect_type(&bytes, None);
    if !declared_type.is_empty() && infer::get(&bytes).is_none() {
        mime_type = declared_type.to_ascii_lowercase();
        extension = extension_for_mime(&mime_type).unwrap_or("bin").to_owned();
    }
    DecodeResponse::File {
        base64: STANDARD.encode(&bytes),
        mime_type,
        extension,
        size: bytes.len(),
    }
}

/// Encode any file to Base64, or decode Base64 (or a Base64 data URI) back to a file.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// To encode: path of the file ('-' reads stdin). To decode: Base64 text, or a path to a file containing it.
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Required to decode; when encoding, prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Whether to encode a file to Base64 or decode Base64 to a file.
    #[arg(short, long, value_enum, default_value_t)]
    conversion: EncodingConversion,
    /// When encoding, write a data URI with the detected MIME type (data:<type>;base64,...).
    #[arg(long = "dataUri")]
    data_uri: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    match args.conversion {
        EncodingConversion::Encode => {
            if args.input != "-" && !Path::new(&args.input).is_file() {
                eprintln!("Input file not found: {}", args.input);
                return Ok(-1);
            }
            let bytes = cli::read_input_bytes(&args.input)?;
            let response = encode_bytes(&bytes, Some(&args.input), args.data_uri);
            cli::write_output_text(&response.output, args.output_file.as_deref())?;
            Ok(0)
        }
        EncodingConversion::Decode => {
            let Some(output_file) = args.output_file else {
                eprintln!("--outputFile is required to decode a file.");
                return Ok(-1);
            };
            match decode(&cli::read_input_text(&args.input)?) {
                DecodeResponse::File { base64, .. } => {
                    cli::write_output_bytes(&STANDARD.decode(base64)?, &output_file)?;
                    Ok(0)
                }
                DecodeResponse::Empty | DecodeResponse::Invalid => {
                    eprintln!("Invalid Base64 text.");
                    Ok(-1)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first bytes of a PDF (`%PDF-1.7` and a binary comment) and of a ZIP local file header (`PK\x03\x04`).
    const PDF: &[u8] = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n";
    const ZIP: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x00";

    #[test]
    fn detects_types_from_content_then_name() {
        assert_eq!(detect_type(PDF, None), ("application/pdf".into(), "pdf".into()));
        assert_eq!(
            detect_type(ZIP, Some("x.bin")),
            ("application/zip".into(), "zip".into())
        );
        assert_eq!(
            detect_type(b"{\"a\":1}", Some("C:\\data\\a.JSON")),
            ("application/json".into(), "json".into())
        );
        assert_eq!(detect_type(b"hello", None), ("text/plain".into(), "txt".into()));
        assert_eq!(
            detect_type(&[0xff, 0xfe, 0x00], None),
            (OCTET_STREAM.into(), "bin".into())
        );
    }

    /// `printf '%%PDF-1.7\n%%\xe2\xe3\xcf\xd3\n' | base64` gives `JVBERi0xLjcKJeLjz9MK`.
    #[test]
    fn encodes_any_file_with_its_type_and_size() {
        let response = encode_file(&EncodeFileRequest {
            file: BinaryInput::Base64 {
                base64: STANDARD.encode(PDF),
            },
            file_name: Some("report.pdf".into()),
            data_uri: true,
        })
        .unwrap();
        assert_eq!(
            response,
            EncodeFileResponse {
                output: "data:application/pdf;base64,JVBERi0xLjcKJeLjz9MK".into(),
                mime_type: "application/pdf".into(),
                size: 15,
            }
        );
    }

    #[test]
    fn decodes_base64_and_data_uris() {
        assert_eq!(
            decode(" JVBERi0xLjcKJeLjz9MK \n"),
            DecodeResponse::File {
                base64: "JVBERi0xLjcKJeLjz9MK".into(),
                mime_type: "application/pdf".into(),
                extension: "pdf".into(),
                size: 15,
            }
        );
        assert_eq!(
            decode("data:application/json;charset=utf-8;base64,eyJhIjoxfQ=="),
            DecodeResponse::File {
                base64: "eyJhIjoxfQ==".into(),
                mime_type: "application/json".into(),
                extension: "json".into(),
                size: 7,
            }
        );
        assert_eq!(decode("   "), DecodeResponse::Empty);
        assert_eq!(decode("not base64!"), DecodeResponse::Invalid);
        assert_eq!(decode("data:text/plain,hello"), DecodeResponse::Invalid);
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("decode", serde_json::json!({"input": "UEsDBBQAAAAIAA=="})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"kind": "file", "base64": "UEsDBBQAAAAIAA==", "mimeType": "application/zip", "extension": "zip", "size": 10})
        );
        let response = invoke(
            "encodeFile",
            serde_json::json!({"file": {"base64": "aGk="}, "fileName": "a.txt"}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "aGk=", "mimeType": "text/plain", "size": 2})
        );
    }

    #[test]
    fn cli_round_trips_a_binary_file() {
        let dir = std::env::temp_dir();
        let source = dir.join(format!("devtoys-b64file-{}-source.zip", std::process::id()));
        let encoded = dir.join(format!("devtoys-b64file-{}-encoded.txt", std::process::id()));
        let decoded = dir.join(format!("devtoys-b64file-{}-decoded.zip", std::process::id()));
        std::fs::write(&source, ZIP).unwrap();
        let encode = Args {
            input: source.to_string_lossy().into_owned(),
            output_file: Some(encoded.clone()),
            conversion: EncodingConversion::Encode,
            data_uri: false,
        };
        assert_eq!(run(encode).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(&encoded).unwrap(), "UEsDBBQAAAAIAA==");
        let decode = Args {
            input: encoded.to_string_lossy().into_owned(),
            output_file: Some(decoded.clone()),
            conversion: EncodingConversion::Decode,
            data_uri: false,
        };
        assert_eq!(run(decode).unwrap(), 0);
        assert_eq!(std::fs::read(&decoded).unwrap(), ZIP);
        for path in [source, encoded, decoded] {
            std::fs::remove_file(path).unwrap();
        }
    }
}
