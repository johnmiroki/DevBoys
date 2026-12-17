use std::path::{Path, PathBuf};

use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::codec::{self, ImageFileFormat, SvgSize};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ImageConverter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0127}'),
        strings: "ImageConverter",
        accepted_data_types: &[
            data_types::IMAGE,
            data_types::STATIC_IMAGE_FILE,
            data_types::STATIC_IMAGE_FILES,
        ],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "fileInfo" => call(payload, |r: FileInfoRequest| file_info(&r)),
        "convert" => call(payload, |r: ConvertRequest| convert(&r)),
        "saveAll" => call(payload, |r: SaveAllRequest| save_all(&r)),
        _ => unknown_operation(op),
    }
}

const SIZE_UNITS: [&str; 5] = ["Bytes", "Kilobytes", "Megabytes", "Gigabytes", "Terabytes"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfoRequest {
    pub input: BinaryInput,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileInfoResponse {
    pub size: u64,
    pub display_size: DisplaySize,
}

/// Rendered by the UI with the `ImageConverter.FileSizeDisplay` format (`{0:0.##} {1}`), where `unit` is a
/// `GlobalStrings` key.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySize {
    pub value: f64,
    pub unit: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: BinaryInput,
    pub format: ImageFileFormat,
    /// Writes the result to this file instead of returning it.
    pub output_path: Option<String>,
    #[serde(flatten)]
    pub options: ConvertOptions,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConvertOptions {
    /// For ICO output: pack the standard sizes 16 to 256 into the file instead of one frame at the source size.
    pub ico_all_sizes: bool,
    pub svg_width: Option<u32>,
    pub svg_height: Option<u32>,
}

impl ConvertOptions {
    /// A multi-size icon from an SVG without an explicit size is rasterized at its largest frame.
    fn svg_size(&self, format: ImageFileFormat) -> SvgSize {
        let all_icon_sizes = format == ImageFileFormat::Ico && self.ico_all_sizes;
        SvgSize {
            width: self.svg_width,
            height: self.svg_height,
            longest_side: all_icon_sizes.then_some(256),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    /// The converted file, when no output path was given.
    pub base64: Option<String>,
    pub output_path: Option<String>,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAllRequest {
    pub items: Vec<SaveAllItem>,
    pub format: ImageFileFormat,
    pub output_directory: String,
    #[serde(flatten)]
    pub options: ConvertOptions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAllItem {
    pub input: BinaryInput,
    /// The input's file name, used to name the output `<stem>.<format>`.
    pub file_name: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveAllResponse {
    pub output_paths: Vec<String>,
}

pub fn file_info(request: &FileInfoRequest) -> ToolResult<FileInfoResponse> {
    let size = match &request.input {
        BinaryInput::Path { path } => std::fs::metadata(path)
            .map_err(|e| ToolError::Failed(format!("{path}: {e}")))?
            .len(),
        BinaryInput::Base64 { .. } => request.input.read()?.len() as u64,
    };
    Ok(FileInfoResponse {
        size,
        display_size: humanize_file_size(size),
    })
}

pub fn humanize_file_size(size: u64) -> DisplaySize {
    let mut value = size as f64;
    let mut order = 0;
    while value >= 1024.0 && order < SIZE_UNITS.len() - 1 {
        order += 1;
        value /= 1024.0;
    }
    DisplaySize {
        value: (value * 100.0).round() / 100.0,
        unit: SIZE_UNITS[order],
    }
}

pub fn convert(request: &ConvertRequest) -> ToolResult<ConvertResponse> {
    let bytes = convert_input(&request.input, request.format, &request.options)?;
    let size = bytes.len() as u64;
    match &request.output_path {
        Some(path) => {
            std::fs::write(path, &bytes).map_err(|e| ToolError::Failed(format!("{path}: {e}")))?;
            Ok(ConvertResponse {
                base64: None,
                output_path: Some(path.clone()),
                size,
            })
        }
        None => Ok(ConvertResponse {
            base64: Some(STANDARD.encode(bytes)),
            output_path: None,
            size,
        }),
    }
}

pub fn save_all(request: &SaveAllRequest) -> ToolResult<SaveAllResponse> {
    let directory = Path::new(&request.output_directory);
    let output_paths = request
        .items
        .iter()
        .map(|item| {
            let path = directory.join(output_file_name(Path::new(&item.file_name), request.format));
            let bytes = convert_input(&item.input, request.format, &request.options)?;
            std::fs::write(&path, bytes).map_err(|e| ToolError::Failed(format!("{}: {e}", path.display())))?;
            Ok(path.to_string_lossy().into_owned())
        })
        .collect::<ToolResult<_>>()?;
    Ok(SaveAllResponse { output_paths })
}

fn convert_input(input: &BinaryInput, format: ImageFileFormat, options: &ConvertOptions) -> ToolResult<Vec<u8>> {
    let path_hint = match input {
        BinaryInput::Path { path } => Some(Path::new(path)),
        BinaryInput::Base64 { .. } => None,
    };
    convert_bytes(&input.read()?, path_hint, format, options).map_err(ToolError::Failed)
}

fn convert_bytes(
    bytes: &[u8],
    path_hint: Option<&Path>,
    format: ImageFileFormat,
    options: &ConvertOptions,
) -> Result<Vec<u8>, String> {
    let image = codec::decode_with_svg_size(bytes, path_hint, options.svg_size(format))?;
    if format == ImageFileFormat::Ico && options.ico_all_sizes {
        return codec::encode_ico_sizes(&image, &codec::ICO_STANDARD_SIZES);
    }
    codec::encode(&image, format)
}

pub fn output_file_name(input: &Path, format: ImageFileFormat) -> String {
    format!(
        "{}.{}",
        input.file_stem().unwrap_or_default().to_string_lossy(),
        format.extension()
    )
}

/// Convert image files (BMP, ICO, JPEG, PBM, PNG, SVG, TGA, TIFF, WebP) to another format; prints the written paths.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Absolute paths of image files, or of directories whose images (not recursive) to convert.
    #[arg(short, long, num_args = 1.., required = true)]
    input: Vec<PathBuf>,
    /// The format to convert images to.
    #[arg(short = 't', long = "type", value_enum, ignore_case = true)]
    format: ImageFileFormat,
    /// Absolute path of the directory to write to, or of the output file when the input is a single file. Defaults
    /// to each input's directory.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// For ICO output, pack the sizes 16, 32, 48, 64, 128 and 256 into each file instead of one frame at the source
    /// size.
    #[arg(long = "icoAllSizes", action = clap::ArgAction::SetTrue)]
    ico_all_sizes: bool,
    /// Width in pixels to rasterize SVG inputs at. Alone, the height follows the SVG's aspect ratio.
    #[arg(long = "svgWidth", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    svg_width: Option<u32>,
    /// Height in pixels to rasterize SVG inputs at. Alone, the width follows the SVG's aspect ratio.
    #[arg(long = "svgHeight", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    svg_height: Option<u32>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let options = ConvertOptions {
        ico_all_sizes: args.ico_all_sizes,
        svg_width: args.svg_width,
        svg_height: args.svg_height,
    };
    match convert_paths(&args.input, args.format, args.output.as_deref(), &options) {
        Ok(written) => {
            for path in written {
                println!("{}", path.display());
            }
            Ok(0)
        }
        Err(error) => {
            eprintln!("{error:#}");
            Ok(-1)
        }
    }
}

/// Directories are scanned without recursion and files with an unsupported extension are skipped.
/// An output path that is not an existing directory is a file, allowed only for a single input file.
fn convert_paths(
    inputs: &[PathBuf],
    format: ImageFileFormat,
    output: Option<&Path>,
    options: &ConvertOptions,
) -> anyhow::Result<Vec<PathBuf>> {
    let output_file = output.filter(|path| !path.is_dir());
    if output_file.is_some() && (inputs.len() > 1 || inputs.iter().any(|input| input.is_dir())) {
        anyhow::bail!("Output must be a directory when passing more than one file as input.");
    }

    let mut written = Vec::new();
    for input in inputs {
        let files = if input.is_dir() {
            let mut files = std::fs::read_dir(input)
                .with_context(|| format!("cannot read '{}'", input.display()))?
                .map(|entry| entry.map(|e| e.path()))
                .collect::<std::io::Result<Vec<_>>>()?;
            files.retain(|path| path.is_file());
            files.sort();
            files
        } else {
            vec![input.clone()]
        };
        for file in files.into_iter().filter(|file| codec::is_input_file(file)) {
            let destination = match (output_file, output) {
                (Some(path), _) => path.to_path_buf(),
                (None, Some(directory)) => directory.join(output_file_name(&file, format)),
                (None, None) => file.with_file_name(output_file_name(&file, format)),
            };
            convert_file(&file, &destination, format, options)?;
            written.push(destination);
        }
    }
    Ok(written)
}

fn convert_file(input: &Path, output: &Path, format: ImageFileFormat, options: &ConvertOptions) -> anyhow::Result<()> {
    let bytes = std::fs::read(input).with_context(|| format!("cannot read '{}'", input.display()))?;
    let encoded = convert_bytes(&bytes, Some(input), format, options).map_err(anyhow::Error::msg)?;
    std::fs::write(output, encoded).with_context(|| format!("cannot write '{}'", output.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("devtoys-imgconv-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_sample(path: &Path, format: ImageFileFormat) {
        std::fs::write(path, codec::encode(&codec::sample_image(), format).unwrap()).unwrap();
    }

    fn sample_base64(format: ImageFileFormat) -> String {
        STANDARD.encode(codec::encode(&codec::sample_image(), format).unwrap())
    }

    #[test]
    fn humanizes_sizes_like_the_original() {
        assert_eq!(
            humanize_file_size(512),
            DisplaySize {
                value: 512.0,
                unit: "Bytes"
            }
        );
        assert_eq!(
            humanize_file_size(1536),
            DisplaySize {
                value: 1.5,
                unit: "Kilobytes"
            }
        );
        assert_eq!(
            humanize_file_size(5 * 1024 * 1024 + 123_456),
            DisplaySize {
                value: 5.12,
                unit: "Megabytes"
            }
        );
    }

    #[test]
    fn converts_to_base64() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": {"base64": sample_base64(ImageFileFormat::Png)}, "format": "webp"}),
        )
        .unwrap();
        let bytes = STANDARD.decode(response["base64"].as_str().unwrap()).unwrap();
        assert_eq!(&bytes[8..12], b"WEBP");
        assert_eq!(response["size"], bytes.len());
        assert!(response["outputPath"].is_null());
        assert_eq!(codec::decode(&bytes, None).unwrap(), codec::sample_image());
    }

    #[test]
    fn converts_to_output_path_and_reports_file_info() {
        let directory = TempDir::new("convert");
        let input = directory.0.join("source.bmp");
        write_sample(&input, ImageFileFormat::Bmp);
        let output = directory.0.join("result.jpeg");
        let response = convert(&ConvertRequest {
            input: BinaryInput::Path {
                path: input.to_string_lossy().into_owned(),
            },
            format: ImageFileFormat::Jpeg,
            output_path: Some(output.to_string_lossy().into_owned()),
            options: ConvertOptions::default(),
        })
        .unwrap();
        assert!(response.base64.is_none());
        let written = std::fs::read(&output).unwrap();
        assert!(written.starts_with(&[0xFF, 0xD8]));
        assert_eq!(response.size, written.len() as u64);

        let info = file_info(&FileInfoRequest {
            input: BinaryInput::Path {
                path: output.to_string_lossy().into_owned(),
            },
        })
        .unwrap();
        assert_eq!(info.size, written.len() as u64);
    }

    #[test]
    fn save_all_names_outputs_after_format() {
        let directory = TempDir::new("saveall");
        let response = save_all(&SaveAllRequest {
            items: vec![
                SaveAllItem {
                    input: BinaryInput::Base64 {
                        base64: sample_base64(ImageFileFormat::Png),
                    },
                    file_name: "first.png".into(),
                },
                SaveAllItem {
                    input: BinaryInput::Base64 {
                        base64: sample_base64(ImageFileFormat::Tiff),
                    },
                    file_name: "second.tiff".into(),
                },
            ],
            format: ImageFileFormat::Tga,
            output_directory: directory.0.to_string_lossy().into_owned(),
            options: ConvertOptions::default(),
        })
        .unwrap();
        let names: Vec<_> = response
            .output_paths
            .iter()
            .map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["first.tga", "second.tga"]);
        for path in &response.output_paths {
            assert_eq!(
                codec::decode(&std::fs::read(path).unwrap(), None).unwrap(),
                codec::sample_image()
            );
        }
    }

    #[test]
    fn convert_reports_invalid_image() {
        let result = invoke(
            "convert",
            serde_json::json!({"input": {"base64": "AAAA"}, "format": "png"}),
        );
        assert!(matches!(result, Err(ToolError::Failed(_))));
    }

    #[test]
    fn cli_converts_directory_next_to_inputs() {
        let directory = TempDir::new("dir");
        write_sample(&directory.0.join("a.png"), ImageFileFormat::Png);
        write_sample(&directory.0.join("b.jpg"), ImageFileFormat::Jpeg);
        std::fs::write(directory.0.join("notes.txt"), "not an image").unwrap();

        let written = convert_paths(
            std::slice::from_ref(&directory.0),
            ImageFileFormat::Bmp,
            None,
            &ConvertOptions::default(),
        )
        .unwrap();
        let names: Vec<_> = written
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.bmp", "b.bmp"]);
        assert!(!directory.0.join("notes.bmp").exists());
    }

    #[test]
    fn cli_single_file_can_target_a_file_or_a_directory() {
        let directory = TempDir::new("single");
        let input = directory.0.join("photo.webp");
        write_sample(&input, ImageFileFormat::Webp);

        let target = directory.0.join("renamed.pbm");
        convert_paths(
            std::slice::from_ref(&input),
            ImageFileFormat::Pbm,
            Some(&target),
            &ConvertOptions::default(),
        )
        .unwrap();
        assert!(std::fs::read(&target).unwrap().starts_with(b"P2"));

        let out = directory.0.join("out");
        std::fs::create_dir(&out).unwrap();
        let written = convert_paths(
            std::slice::from_ref(&input),
            ImageFileFormat::Png,
            Some(&out),
            &ConvertOptions::default(),
        )
        .unwrap();
        assert_eq!(written, [out.join("photo.png")]);
    }

    #[test]
    fn cli_rejects_file_output_for_many_inputs() {
        let directory = TempDir::new("many");
        let inputs = [directory.0.join("a.png"), directory.0.join("b.png")];
        for input in &inputs {
            write_sample(input, ImageFileFormat::Png);
        }
        let error = convert_paths(
            &inputs,
            ImageFileFormat::Bmp,
            Some(&directory.0.join("x.bmp")),
            &ConvertOptions::default(),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "Output must be a directory when passing more than one file as input."
        );
    }

    #[test]
    fn converts_svg_to_a_multi_size_icon() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 1"><rect width="2" height="1" fill="#00f"/></svg>"##;
        let response = invoke(
            "convert",
            serde_json::json!({"input": {"base64": STANDARD.encode(svg)}, "format": "ico", "icoAllSizes": true}),
        )
        .unwrap();
        let bytes = STANDARD.decode(response["base64"].as_str().unwrap()).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 6);
        let largest = codec::decode(&bytes, None).unwrap();
        assert_eq!(largest.dimensions(), (256, 256));
        assert_eq!(largest.get_pixel(128, 128), &image::Rgba([0, 0, 255, 255]));

        let response = invoke(
            "convert",
            serde_json::json!({"input": {"base64": STANDARD.encode(svg)}, "format": "png", "svgWidth": 300}),
        )
        .unwrap();
        let png = STANDARD.decode(response["base64"].as_str().unwrap()).unwrap();
        assert_eq!(codec::decode(&png, None).unwrap().dimensions(), (300, 150));
    }

    #[test]
    fn cli_picks_up_svg_files_in_directories() {
        let directory = TempDir::new("svgdir");
        std::fs::write(
            directory.0.join("logo.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#,
        )
        .unwrap();
        let options = ConvertOptions {
            ico_all_sizes: true,
            ..ConvertOptions::default()
        };
        let written = convert_paths(std::slice::from_ref(&directory.0), ImageFileFormat::Ico, None, &options).unwrap();
        assert_eq!(written, [directory.0.join("logo.ico")]);
    }
}
