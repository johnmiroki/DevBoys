wit_bindgen::generate!({ world: "tool-plugin", path: "../../wit" });

use std::io::Cursor;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use exports::devboys::plugin::tool::{
    CliCommand, CliOption, CliOutput, CliResult, Detector, Guest, Icon, InputFile, OptionType, ToolError, ToolInfo,
};
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tools_graphic::color_blindness::{self, ColorBlindnessMode};

include!(concat!(env!("OUT_DIR"), "/strings.rs"));

struct Plugin;

/// `devtoys_api::BinaryInput` with the path variant replaced by a host file handle.
#[derive(Deserialize)]
#[serde(untagged)]
enum PluginInput {
    File { file: usize },
    Base64 { base64: String },
}

#[derive(Deserialize)]
struct SimulateRequest {
    input: PluginInput,
}

#[derive(Serialize)]
struct SimulateResponse {
    width: u32,
    height: u32,
    original: String,
    protanopia: String,
    tritanopia: String,
    deuteranopia: String,
}

impl Guest for Plugin {
    fn info() -> ToolInfo {
        let info = color_blindness::ENTRY.info;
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
        include_str!("../../../views/ColorBlindnessSimulator.json").into()
    }

    fn invoke(op: String, payload: String, files: Vec<InputFile>) -> Result<String, ToolError> {
        match op.as_str() {
            "simulate" => {
                let request: SimulateRequest =
                    serde_json::from_str(&payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
                let (bytes, name) = read_input(&request.input, &files)?;
                let response = simulate_sequentially(&bytes, name.as_deref()).map_err(ToolError::Failed)?;
                Ok(serde_json::to_string(&response).expect("response serializes"))
            }
            // The unchanged module, which runs the three simulations on `std::thread::scope` threads.
            "simulate-threaded" => {
                let payload: Value =
                    serde_json::from_str(&payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
                (color_blindness::ENTRY.invoke)("simulate", payload)
                    .map(|response| response.to_string())
                    .map_err(|error| ToolError::Failed(error.to_string()))
            }
            // Benchmark support: the time each phase of `simulate` takes inside the guest.
            "simulate-profile" => {
                let request: SimulateRequest =
                    serde_json::from_str(&payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
                let start = std::time::Instant::now();
                let (bytes, name) = read_input(&request.input, &files)?;
                let read = start.elapsed();
                let original = decode(&bytes, name.as_deref()).map_err(ToolError::Failed)?;
                let decoded = start.elapsed();
                let simulations =
                    ColorBlindnessMode::ALL.map(|mode| color_blindness::simulate_color_blindness(&original, mode));
                let simulated = start.elapsed();
                for image in std::iter::once(&original).chain(&simulations) {
                    let png = encode(image, ImageFormat::Png).map_err(ToolError::Failed)?;
                    std::hint::black_box(STANDARD.encode(png));
                }
                let encoded = start.elapsed();
                let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
                Ok(serde_json::json!({
                    "readMs": ms(read),
                    "decodeMs": ms(decoded - read),
                    "simulateMs": ms(simulated - decoded),
                    "encodeMs": ms(encoded - simulated),
                })
                .to_string())
            }
            _ => Err(ToolError::UnknownOperation(op)),
        }
    }

    fn cli_commands() -> Vec<CliCommand> {
        vec![CliCommand {
            name: "colorblindsimulator".into(),
            aliases: vec!["cbs".into()],
            about: "Description".into(),
            options: vec![
                CliOption {
                    long: "input".into(),
                    short: Some('i'),
                    help: "InputOptionDescription".into(),
                    kind: OptionType::InputFile,
                    default_value: None,
                    required: true,
                    multiple: false,
                },
                CliOption {
                    long: "outputDirectory".into(),
                    short: Some('o'),
                    help: "OutputDirectoryOptionDescription".into(),
                    kind: OptionType::OutputDirectory,
                    default_value: None,
                    required: false,
                    multiple: false,
                },
                CliOption {
                    long: "silent".into(),
                    short: Some('s'),
                    help: "SilentOptionDescription".into(),
                    kind: OptionType::Flag,
                    default_value: Some("false".into()),
                    required: false,
                    multiple: false,
                },
            ],
        }]
    }

    /// Returns `<stem>-<mode><extension>` outputs in the input's format, like `color_blindness::run`,
    /// for the host to write under `--outputDirectory`.
    fn run_cli(command: String, args: String, files: Vec<InputFile>) -> CliResult {
        let failure = |message: String| CliResult { exit_code: -1, stdout: String::new(), stderr: message, outputs: vec![] };
        if command != "colorblindsimulator" {
            return failure(format!("unknown command '{command}'"));
        }
        let Ok(args) = serde_json::from_str::<Value>(&args) else {
            return failure("invalid arguments".into());
        };
        let Some(index) = args["input"]["file"].as_u64() else {
            return failure("missing --input".into());
        };
        let Some(file) = files.get(index as usize) else {
            return failure("missing input file".into());
        };
        let name = file.name();
        let Ok(format) = ImageFormat::from_path(&name) else {
            return failure(format!("File '{name}' is not supported."));
        };
        let result = read_all(file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| decode(&bytes, Some(&name)))
            .and_then(|original| {
                let path = Path::new(&name);
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
                ColorBlindnessMode::ALL
                    .iter()
                    .map(|&mode| {
                        let simulated = color_blindness::simulate_color_blindness(&original, mode);
                        let bytes = encode(&simulated, format)?;
                        let mode_name = serde_json::to_value(mode).unwrap().as_str().unwrap().to_owned();
                        Ok(CliOutput { name: Some(format!("{stem}-{mode_name}{extension}")), bytes })
                    })
                    .collect::<Result<Vec<_>, String>>()
            });
        match result {
            Ok(outputs) => CliResult { exit_code: 0, stdout: String::new(), stderr: String::new(), outputs },
            Err(message) => failure(message),
        }
    }

    fn detectors() -> Vec<Detector> {
        vec![]
    }

    fn detect(_data_type: String, _text: String) -> bool {
        false
    }
}

fn read_input(input: &PluginInput, files: &[InputFile]) -> Result<(Vec<u8>, Option<String>), ToolError> {
    match input {
        PluginInput::File { file } => {
            let file = files
                .get(*file)
                .ok_or_else(|| ToolError::InvalidPayload(format!("no file {file}")))?;
            Ok((read_all(file).map_err(ToolError::Failed)?, Some(file.name())))
        }
        PluginInput::Base64 { base64 } => Ok((
            STANDARD.decode(base64).map_err(|e| ToolError::InvalidPayload(e.to_string()))?,
            None,
        )),
    }
}

fn read_all(file: &InputFile) -> Result<Vec<u8>, String> {
    const CHUNK: u32 = 4 << 20;
    let size = file.size();
    let mut bytes = Vec::with_capacity(size as usize);
    while (bytes.len() as u64) < size {
        let chunk = file.read(bytes.len() as u64, CHUNK)?;
        if chunk.is_empty() {
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// `tools_graphic::codec` is private, so its decode and encode are repeated here.
fn decode(bytes: &[u8], name: Option<&str>) -> Result<RgbaImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if reader.format().is_none() {
        let format = name
            .and_then(|name| ImageFormat::from_path(name).ok())
            .unwrap_or(ImageFormat::Tga);
        reader.set_format(format);
    }
    reader.decode().map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

fn encode(image: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let image = DynamicImage::ImageRgba8(image.clone());
    let image = if format == ImageFormat::Jpeg { DynamicImage::ImageRgb8(image.to_rgb8()) } else { image };
    let mut output = Cursor::new(Vec::new());
    image.write_to(&mut output, format).map_err(|e| e.to_string())?;
    Ok(output.into_inner())
}

/// What `color_blindness::simulate` computes, without its threads.
fn simulate_sequentially(bytes: &[u8], name: Option<&str>) -> Result<SimulateResponse, String> {
    let original = decode(bytes, name)?;
    let png = |image: &RgbaImage| encode(image, ImageFormat::Png).map(|bytes| STANDARD.encode(bytes));
    let [protanopia, tritanopia, deuteranopia] =
        ColorBlindnessMode::ALL.map(|mode| color_blindness::simulate_color_blindness(&original, mode));
    Ok(SimulateResponse {
        width: original.width(),
        height: original.height(),
        original: png(&original)?,
        protanopia: png(&protanopia)?,
        tritanopia: png(&tritanopia)?,
        deuteranopia: png(&deuteranopia)?,
    })
}

export!(Plugin);
