use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{
    BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, cli, data_types, unknown_operation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "Base64ImageEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0102}'),
        strings: "Base64ImageEncoderDecoder",
        accepted_data_types: &[
            data_types::BASE64_IMAGE,
            data_types::IMAGE,
            data_types::BASE64_IMAGE_FILE,
        ],
    },
    invoke,
};

/// File extensions the tool can encode, as in DevToys' `Base64ImageFileDataTypeDetector`.
pub const SUPPORTED_FILE_TYPES: &[&str] = &["bmp", "gif", "ico", "jpg", "jpeg", "png", "svg", "webp"];

/// Data URI prefix of each supported image type and the extension of its decoded file.
const DATA_URI_TYPES: &[(&str, &str)] = &[
    ("data:image/bmp;base64,", "bmp"),
    ("data:image/gif;base64,", "gif"),
    ("data:image/x-icon;base64,", "ico"),
    ("data:image/jpeg;base64,", "jpeg"),
    ("data:image/png;base64,", "png"),
    ("data:image/svg+xml;base64,", "svg"),
    ("data:image/webp;base64,", "webp"),
];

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
    /// Name of the file, used for its extension. Defaults to the name in `file.path`.
    pub file_name: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EncodeFileResponse {
    pub output: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeRequest {
    pub input: String,
}

/// What the image preview shows after the Base64 text changed.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DecodeResponse {
    /// A decoded image. `base64` is the normalized image data, to display as `data:{mimeType};base64,{base64}`.
    #[serde(rename_all = "camelCase")]
    Image {
        extension: &'static str,
        mime_type: &'static str,
        base64: String,
    },
    /// The text is empty or not valid Base64: the preview is cleared.
    Cleared,
    /// The text has no known image data URI prefix: the preview keeps what it shows.
    Unchanged,
}

pub fn encode_file(request: &EncodeFileRequest) -> ToolResult<EncodeFileResponse> {
    let file_name = match (&request.file_name, &request.file) {
        (Some(name), _) => name.clone(),
        (None, BinaryInput::Path { path }) => path.clone(),
        (None, BinaryInput::Base64 { .. }) => String::new(),
    };
    let bytes = request.file.read()?;
    let output = to_data_uri(&bytes, &extension_of(Path::new(&file_name)))
        .ok_or_else(|| ToolError::Failed(format!("unsupported image file type: '{file_name}'")))?;
    Ok(EncodeFileResponse { output })
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Encodes image bytes as a data URI, or `None` when the extension is not a supported image type.
pub fn to_data_uri(bytes: &[u8], extension: &str) -> Option<String> {
    let mime_type = match extension.to_ascii_lowercase().as_str() {
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        _ => return None,
    };
    Some(format!("data:{mime_type};base64,{}", STANDARD.encode(bytes)))
}

pub fn decode(input: &str) -> DecodeResponse {
    if input.trim().is_empty() {
        return DecodeResponse::Cleared;
    }
    let trimmed = input.trim();
    let Some(&(prefix, extension)) = DATA_URI_TYPES.iter().find(|(prefix, _)| {
        trimmed
            .as_bytes()
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
    }) else {
        return DecodeResponse::Unchanged;
    };
    match decode_base64(&trimmed[prefix.len()..]) {
        Some(bytes) => DecodeResponse::Image {
            extension,
            mime_type: &prefix["data:".len()..prefix.len() - ";base64,".len()],
            base64: STANDARD.encode(bytes),
        },
        None => DecodeResponse::Cleared,
    }
}

/// Decodes Base64 the way .NET `Convert.FromBase64String` does, ignoring white space.
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    let compact: String = data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    crate::DOTNET_BASE64.decode(compact).ok()
}

/// Encode an image file to Base64 or decode Base64 image data to a file.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Image file path to encode / text file path containing the Base64 to decode / Base64 text to decode.
    #[arg(short, long)]
    input: String,
    /// Path to the output file.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    if args.input == "-" {
        return Ok(decode_to_file(&cli::read_input_text("-")?, args.output_file.as_deref()));
    }
    let path = Path::new(&args.input);
    if !path.is_file() {
        return Ok(decode_to_file(&args.input, args.output_file.as_deref()));
    }
    let extension = extension_of(path);
    if SUPPORTED_FILE_TYPES.contains(&extension.as_str()) {
        let bytes = std::fs::read(path)?;
        let output = to_data_uri(&bytes, &extension).expect("supported extension");
        cli::write_output_text(&output, args.output_file.as_deref())?;
        return Ok(0);
    }
    let text = std::fs::read_to_string(path)?;
    Ok(decode_to_file(&text, args.output_file.as_deref()))
}

fn decode_to_file(input: &str, output_file: Option<&Path>) -> i32 {
    if input.trim().is_empty() {
        return -1;
    }
    let trimmed = input.trim();
    let data = trimmed.find(',').map_or(trimmed, |comma| &trimmed[comma + 1..]);
    let Some(bytes) = decode_base64(data) else {
        return -1;
    };
    let Some(output_file) = output_file else {
        eprintln!("--outputFile is required to decode an image.");
        return -1;
    };
    match cli::write_output_bytes(&bytes, output_file) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_data(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/Base64ImageEncoderDecoder")
            .join(name)
    }

    fn expected_base64() -> String {
        std::fs::read_to_string(test_data("Png_transparency_demonstration_1_base64.txt")).unwrap()
    }

    #[test]
    fn encode_image() {
        let path = test_data("PNG_transparency_demonstration_1.png");
        let response = encode_file(&EncodeFileRequest {
            file: BinaryInput::Path {
                path: path.to_string_lossy().into_owned(),
            },
            file_name: None,
        })
        .unwrap();
        assert_eq!(response.output, expected_base64());
    }

    #[test]
    fn encode_uses_file_name_for_base64_input() {
        let response = encode_file(&EncodeFileRequest {
            file: BinaryInput::Base64 { base64: "AAEC".into() },
            file_name: Some("picture.JPG".into()),
        })
        .unwrap();
        assert_eq!(response.output, "data:image/jpeg;base64,AAEC");
        let unsupported = encode_file(&EncodeFileRequest {
            file: BinaryInput::Base64 { base64: "AAEC".into() },
            file_name: Some("notes.txt".into()),
        });
        assert!(unsupported.is_err());
    }

    #[test]
    fn decode_image() {
        let png = std::fs::read(test_data("PNG_transparency_demonstration_1.png")).unwrap();
        let DecodeResponse::Image {
            extension,
            mime_type,
            base64,
        } = decode(&expected_base64())
        else {
            panic!("expected an image");
        };
        assert_eq!((extension, mime_type), ("png", "image/png"));
        assert_eq!(STANDARD.decode(base64).unwrap(), png);
    }

    #[test]
    fn decode_outcomes() {
        assert_eq!(decode("  "), DecodeResponse::Cleared);
        assert_eq!(decode("DATA:IMAGE/GIF;BASE64,not base64!"), DecodeResponse::Cleared);
        assert_eq!(decode("iVBORw0KGgo="), DecodeResponse::Unchanged);
        assert_eq!(
            decode("data:image/png;base64,QR=="),
            DecodeResponse::Image {
                extension: "png",
                mime_type: "image/png",
                base64: "QQ==".into()
            }
        );
        assert_eq!(
            decode(" data:image/svg+xml;base64,PHN2Zy8+\n"),
            DecodeResponse::Image {
                extension: "svg",
                mime_type: "image/svg+xml",
                base64: "PHN2Zy8+".into()
            }
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("decode", serde_json::json!({"input": "data:image/png;base64,AAEC"})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"kind": "image", "extension": "png", "mimeType": "image/png", "base64": "AAEC"})
        );
        let response = invoke("decode", serde_json::json!({"input": ""})).unwrap();
        assert_eq!(response, serde_json::json!({"kind": "cleared"}));
        let response = invoke("decode", serde_json::json!({"input": "AAEC"})).unwrap();
        assert_eq!(response, serde_json::json!({"kind": "unchanged"}));
        let response = invoke(
            "encodeFile",
            serde_json::json!({"file": {"base64": "AAEC"}, "fileName": "icon.ico"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "data:image/x-icon;base64,AAEC"}));
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("devtoys-base64img-{}-{name}", std::process::id()))
    }

    #[test]
    fn cli_encode_image() {
        let output = temp_path("encoded.txt");
        let code = run(Args {
            input: test_data("PNG_transparency_demonstration_1.png")
                .to_string_lossy()
                .into_owned(),
            output_file: Some(output.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        assert_eq!(std::fs::read_to_string(&output).unwrap(), expected_base64());
        std::fs::remove_file(output).unwrap();
    }

    #[test]
    fn cli_decode_image_from_text() {
        let output = temp_path("from-text.png");
        let code = run(Args {
            input: expected_base64(),
            output_file: Some(output.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        let png = std::fs::read(test_data("PNG_transparency_demonstration_1.png")).unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), png);
        std::fs::remove_file(output).unwrap();
    }

    #[test]
    fn cli_decode_image_from_file() {
        let output = temp_path("from-file.png");
        let code = run(Args {
            input: test_data("Png_transparency_demonstration_1_base64.txt")
                .to_string_lossy()
                .into_owned(),
            output_file: Some(output.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        let png = std::fs::read(test_data("PNG_transparency_demonstration_1.png")).unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), png);
        std::fs::remove_file(output).unwrap();
    }

    #[test]
    fn cli_decode_without_output_file_fails() {
        assert_eq!(
            run(Args {
                input: expected_base64(),
                output_file: None
            })
            .unwrap(),
            -1
        );
        assert_eq!(
            run(Args {
                input: "  ".into(),
                output_file: None
            })
            .unwrap(),
            -1
        );
    }
}
