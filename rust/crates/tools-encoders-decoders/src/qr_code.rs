use std::fmt::Write as _;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{
    BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, cli, data_types, unknown_operation,
};
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use qrcode::{Color, EcLevel, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "QRCodeEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E9EC}'),
        strings: "QRCodeEncoderDecoder",
        accepted_data_types: &[data_types::IMAGE, data_types::TEXT],
    },
    invoke,
};

pub const NO_QR_CODE_FOUND: &str = "NoQrCodeFound";
const NO_QR_CODE_FOUND_TEXT: &str = "No QR Code found in this image";

/// Image file extensions the CLI decodes, as in DevToys' `StaticImageFileDataTypeDetector`.
pub const STATIC_IMAGE_FILE_TYPES: &[&str] = &["bmp", "jpeg", "jpg", "pbm", "png", "tiff", "tga", "webp"];

const IMAGE_SIZE: u32 = 1024;
const QUIET_ZONE_MODULES: u32 = 2;

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "encode" => call(payload, |r: EncodeRequest| Ok(encode(&r.input))),
        "exportSvg" => call(payload, |r: EncodeRequest| export_svg(&r.input)),
        "decode" => call(payload, |r: DecodeRequest| decode(&r.file)),
        "preview" => call(payload, |r: DecodeRequest| preview(&r.file)),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeRequest {
    pub input: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EncodeResponse {
    /// Base64 PNG of the QR code, or `null` when the preview is cleared (empty or unencodable text).
    pub image: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportSvgResponse {
    pub svg: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeRequest {
    pub file: BinaryInput,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DecodeResponse {
    /// The decoded text, empty when no QR code was found.
    pub text: String,
    /// Resource key to show when no QR code was found.
    pub error: Option<&'static str>,
}

pub fn encode(input: &str) -> EncodeResponse {
    if input.trim().is_empty() {
        return EncodeResponse { image: None };
    }
    let image = generate_qr_code(input, EcLevel::L).ok().and_then(|image| {
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, ImageFormat::Png).ok()?;
        Some(STANDARD.encode(png.into_inner()))
    });
    EncodeResponse { image }
}

pub fn export_svg(input: &str) -> ToolResult<ExportSvgResponse> {
    generate_svg_qr_code(input)
        .map(|svg| ExportSvgResponse { svg })
        .map_err(|e| ToolError::Failed(e.to_string()))
}

pub fn decode(file: &BinaryInput) -> ToolResult<DecodeResponse> {
    let bytes = file.read()?;
    let image = image::load_from_memory(&bytes).map_err(|e| ToolError::Failed(e.to_string()))?;
    let text = read_qr_code(&image);
    let error = text.is_empty().then_some(NO_QR_CODE_FOUND);
    Ok(DecodeResponse { text, error })
}

/// The selected image file as PNG, for the image viewer to show any format the decoder reads.
pub fn preview(file: &BinaryInput) -> ToolResult<EncodeResponse> {
    let image = image::load_from_memory(&file.read()?).map_err(|e| ToolError::Failed(e.to_string()))?;
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|e| ToolError::Failed(e.to_string()))?;
    Ok(EncodeResponse {
        image: Some(STANDARD.encode(png.into_inner())),
    })
}

/// The QR code as a black on white 1024 x 1024 image with a 2 module quiet zone, laid out like ZXing does.
pub fn generate_qr_code(text: &str, ec_level: EcLevel) -> qrcode::types::QrResult<GrayImage> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), ec_level)?;
    let layout = Layout::new(code.width() as u32);
    let mut image = GrayImage::from_pixel(IMAGE_SIZE, IMAGE_SIZE, Luma([255]));
    for index in dark_modules(&code) {
        let (x, y) = layout.module_origin(index);
        for py in y..y + layout.multiple {
            for px in x..x + layout.multiple {
                image.put_pixel(px, py, Luma([0]));
            }
        }
    }
    Ok(image)
}

/// The QR code as SVG with error correction level M, as the original "Export as SVG" does.
pub fn generate_svg_qr_code(text: &str) -> qrcode::types::QrResult<String> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)?;
    let layout = Layout::new(code.width() as u32);
    let mut path = String::new();
    for index in dark_modules(&code) {
        let (x, y) = layout.module_origin(index);
        let m = layout.multiple;
        write!(path, "M{x} {y}h{m}v{m}h-{m}z").expect("writing to a string");
    }
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{IMAGE_SIZE}\" height=\"{IMAGE_SIZE}\" viewBox=\"0 0 {IMAGE_SIZE} {IMAGE_SIZE}\" shape-rendering=\"crispEdges\"><rect width=\"{IMAGE_SIZE}\" height=\"{IMAGE_SIZE}\" fill=\"#FFFFFF\"/><path fill=\"#000000\" d=\"{path}\"/></svg>"
    ))
}

fn dark_modules(code: &QrCode) -> impl Iterator<Item = usize> {
    code.to_colors()
        .into_iter()
        .enumerate()
        .filter(|(_, color)| *color == Color::Dark)
        .map(|(index, _)| index)
}

/// Module placement of ZXing's `QRCodeWriter.renderResult`: whole-pixel modules, centered.
struct Layout {
    modules: u32,
    multiple: u32,
    padding: u32,
}

impl Layout {
    fn new(modules: u32) -> Self {
        let with_quiet_zone = modules + QUIET_ZONE_MODULES * 2;
        let output = IMAGE_SIZE.max(with_quiet_zone);
        let multiple = output / with_quiet_zone;
        Layout {
            modules,
            multiple,
            padding: (output - modules * multiple) / 2,
        }
    }

    fn module_origin(&self, index: usize) -> (u32, u32) {
        let index = index as u32;
        (
            self.padding + index % self.modules * self.multiple,
            self.padding + index / self.modules * self.multiple,
        )
    }
}

/// Reads the first QR code of the image, also trying the inverted image. Returns an empty string when none is found.
pub fn read_qr_code(image: &DynamicImage) -> String {
    let rgba = image.to_rgba8();
    let (width, height) = (rgba.width() as usize, rgba.height() as usize);
    let luminance: Vec<u8> = rgba
        .pixels()
        .map(|p| {
            let [r, g, b, a] = p.0.map(u32::from);
            let gray = (r * 299 + g * 587 + b * 114) / 1000;
            (255 - a + gray * a / 255) as u8
        })
        .collect();
    [false, true]
        .into_iter()
        .find_map(|inverted| {
            let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
                let value = luminance[y * width + x];
                if inverted { 255 - value } else { value }
            });
            prepared.detect_grids().into_iter().find_map(|grid| {
                let mut bytes = Vec::new();
                grid.decode_to(&mut bytes).ok()?;
                Some(bytes_to_text(bytes))
            })
        })
        .filter(|text| !text.trim().is_empty())
        .unwrap_or_default()
}

fn bytes_to_text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect())
}

/// Read a QR code from an image file, or generate a QR code image from a text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Image file path containing a QR Code to decode / text file path containing the text to convert to a QR Code / text to convert.
    #[arg(short, long)]
    input: String,
    /// Path to the output file.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    if args.input == "-" {
        return Ok(encode_to_file(&cli::read_input_text("-")?, args.output_file.as_deref()));
    }
    let path = Path::new(&args.input);
    if !path.is_file() {
        return Ok(encode_to_file(&args.input, args.output_file.as_deref()));
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !STATIC_IMAGE_FILE_TYPES.contains(&extension.as_str()) {
        let text = std::fs::read_to_string(path)?;
        return Ok(encode_to_file(&text, args.output_file.as_deref()));
    }
    let image = image::open(path)?;
    let text = read_qr_code(&image);
    if text.is_empty() {
        eprintln!("{NO_QR_CODE_FOUND_TEXT}");
        return Ok(-1);
    }
    cli::write_output_text(&text, args.output_file.as_deref())?;
    Ok(0)
}

fn encode_to_file(input: &str, output_file: Option<&Path>) -> i32 {
    if input.trim().is_empty() {
        return -1;
    }
    let Some(output_file) = output_file else {
        eprintln!("--outputFile is required to generate a QR code.");
        return -1;
    };
    let is_svg = output_file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let written = if is_svg {
        generate_svg_qr_code(input).is_ok_and(|svg| std::fs::write(output_file, svg).is_ok())
    } else {
        generate_qr_code(input, EcLevel::L).is_ok_and(|image| image.save(output_file).is_ok())
    };
    if written { 0 } else { -1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_png(base64: &str) -> String {
        decode(&BinaryInput::Base64 { base64: base64.into() }).unwrap().text
    }

    #[test]
    fn generates_and_reads_back_qr_code() {
        for text in ["https://devtoys.app", "Hello World! é)à 😀", "12345678901234567890"] {
            let image = encode(text).image.expect("an image");
            assert_eq!(decode_png(&image), text);
        }
    }

    #[test]
    fn generated_image_has_original_layout() {
        let image = generate_qr_code("Hello", EcLevel::L).unwrap();
        assert_eq!(image.dimensions(), (1024, 1024));
        let layout = Layout::new(21);
        assert_eq!((layout.multiple, layout.padding), (40, 92));
        assert_eq!(image.get_pixel(92, 92).0, [0]);
        assert_eq!(image.get_pixel(91, 91).0, [255]);
    }

    #[test]
    fn empty_text_clears_the_image() {
        assert_eq!(encode("  "), EncodeResponse { image: None });
    }

    #[test]
    fn reads_inverted_qr_code() {
        let mut image = generate_qr_code("inverted", EcLevel::L).unwrap();
        image::imageops::invert(&mut image);
        assert_eq!(read_qr_code(&DynamicImage::ImageLuma8(image)), "inverted");
    }

    #[test]
    fn reports_missing_qr_code() {
        let blank = GrayImage::from_pixel(64, 64, Luma([255]));
        let mut png = Cursor::new(Vec::new());
        blank.write_to(&mut png, ImageFormat::Png).unwrap();
        let response = decode(&BinaryInput::Base64 {
            base64: STANDARD.encode(png.into_inner()),
        })
        .unwrap();
        assert_eq!(
            response,
            DecodeResponse {
                text: String::new(),
                error: Some(NO_QR_CODE_FOUND)
            }
        );
    }

    #[test]
    fn previews_image_files_as_png() {
        let image = DynamicImage::ImageLuma8(generate_qr_code("preview", EcLevel::L).unwrap());
        let mut bmp = Cursor::new(Vec::new());
        image.write_to(&mut bmp, ImageFormat::Bmp).unwrap();
        let response = invoke(
            "preview",
            serde_json::json!({"file": {"base64": STANDARD.encode(bmp.into_inner())}}),
        )
        .unwrap();
        let png = STANDARD.decode(response["image"].as_str().unwrap()).unwrap();
        assert_eq!(image::guess_format(&png).unwrap(), ImageFormat::Png);
        assert_eq!(decode_png(response["image"].as_str().unwrap()), "preview");
    }

    #[test]
    fn exports_svg() {
        let svg = export_svg("Hello").unwrap().svg;
        assert!(svg.contains("<svg") && svg.contains("width=\"1024\""));
        assert!(svg.contains("M92 92h"));
    }

    #[test]
    fn invoke_round_trips_json() {
        let encoded = invoke("encode", serde_json::json!({"input": "DevToys"})).unwrap();
        let image = encoded["image"].as_str().unwrap().to_owned();
        let decoded = invoke("decode", serde_json::json!({"file": {"base64": image}})).unwrap();
        assert_eq!(decoded, serde_json::json!({"text": "DevToys", "error": null}));
        assert_eq!(
            invoke("encode", serde_json::json!({"input": ""})).unwrap(),
            serde_json::json!({"image": null})
        );
        let svg = invoke("exportSvg", serde_json::json!({"input": "DevToys"})).unwrap();
        assert!(svg["svg"].as_str().unwrap().starts_with("<?xml"));
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("devtoys-qrcode-{}-{name}", std::process::id()))
    }

    #[test]
    fn cli_encodes_then_decodes() {
        let png = temp_path("code.png");
        let code = run(Args {
            input: "DevToys".into(),
            output_file: Some(png.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        let text = temp_path("decoded.txt");
        let code = run(Args {
            input: png.to_string_lossy().into_owned(),
            output_file: Some(text.clone()),
        })
        .unwrap();
        assert_eq!(code, 0);
        assert_eq!(std::fs::read_to_string(&text).unwrap(), "DevToys");

        let svg = temp_path("code.svg");
        assert_eq!(
            run(Args {
                input: "DevToys".into(),
                output_file: Some(svg.clone()),
            })
            .unwrap(),
            0
        );
        assert!(std::fs::read_to_string(&svg).unwrap().contains("<svg"));
        for file in [png, text, svg] {
            std::fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn cli_encode_without_output_file_fails() {
        assert_eq!(
            run(Args {
                input: "DevToys".into(),
                output_file: None
            })
            .unwrap(),
            -1
        );
        assert_eq!(
            run(Args {
                input: " ".into(),
                output_file: None
            })
            .unwrap(),
            -1
        );
    }
}
