use std::path::{Path, PathBuf};

use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, data_types, unknown_operation};
use image::RgbaImage;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::codec::{self, ImageFileFormat, SvgSize};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ImageResizer",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F66D}'),
        strings: "ImageResizer",
        accepted_data_types: &[data_types::IMAGE, data_types::STATIC_IMAGE_FILE],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "process" => call(payload, |r: ProcessRequest| process(&r)),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum ResizeFilter {
    #[value(name = "nearest")]
    Nearest,
    #[value(name = "bilinear")]
    Bilinear,
    #[value(name = "bicubic")]
    Bicubic,
    #[value(name = "gaussian")]
    Gaussian,
    #[default]
    #[value(name = "lanczos3")]
    Lanczos3,
}

impl ResizeFilter {
    fn filter_type(self) -> FilterType {
        match self {
            ResizeFilter::Nearest => FilterType::Nearest,
            ResizeFilter::Bilinear => FilterType::Triangle,
            ResizeFilter::Bicubic => FilterType::CatmullRom,
            ResizeFilter::Gaussian => FilterType::Gaussian,
            ResizeFilter::Lanczos3 => FilterType::Lanczos3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResizeMode {
    #[default]
    None,
    Percentage,
    Dimensions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResizeOptions {
    #[serde(default)]
    pub crop: Option<CropRect>,
    #[serde(default)]
    pub mode: ResizeMode,
    #[serde(default = "full_percentage")]
    pub percentage: f64,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// With both sides given the image is fitted inside them; with one side the other follows.
    #[serde(default = "keep")]
    pub keep_aspect_ratio: bool,
    #[serde(default)]
    pub filter: ResizeFilter,
}

impl Default for ResizeOptions {
    fn default() -> Self {
        ResizeOptions {
            crop: None,
            mode: ResizeMode::None,
            percentage: 100.0,
            width: None,
            height: None,
            keep_aspect_ratio: true,
            filter: ResizeFilter::default(),
        }
    }
}

fn full_percentage() -> f64 {
    100.0
}

fn keep() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRequest {
    pub input: BinaryInput,
    #[serde(default)]
    pub svg_size: SvgSize,
    #[serde(flatten)]
    pub options: ResizeOptions,
    #[serde(default)]
    pub format: ImageFileFormat,
    /// Writes the result in `format` to this file; without it a PNG preview is returned.
    #[serde(default)]
    pub output_path: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcessResponse {
    pub source_width: u32,
    pub source_height: u32,
    pub width: u32,
    pub height: u32,
    pub preview: Option<String>,
    pub output_path: Option<String>,
}

pub fn process(request: &ProcessRequest) -> ToolResult<ProcessResponse> {
    let path_hint = match &request.input {
        BinaryInput::Path { path } => Some(Path::new(path)),
        BinaryInput::Base64 { .. } => None,
    };
    let source =
        codec::decode_with_svg_size(&request.input.read()?, path_hint, request.svg_size).map_err(ToolError::Failed)?;
    let result = transform(&source, &request.options)?;
    let (preview, output_path) = match &request.output_path {
        Some(path) => {
            let bytes = codec::encode(&result, request.format).map_err(ToolError::Failed)?;
            std::fs::write(path, bytes).map_err(|e| ToolError::Failed(format!("{path}: {e}")))?;
            (None, Some(path.clone()))
        }
        None => {
            let png = codec::encode(&result, ImageFileFormat::Png).map_err(ToolError::Failed)?;
            (Some(STANDARD.encode(png)), None)
        }
    };
    Ok(ProcessResponse {
        source_width: source.width(),
        source_height: source.height(),
        width: result.width(),
        height: result.height(),
        preview,
        output_path,
    })
}

/// Crops first, then resizes the cropped area.
pub fn transform(source: &RgbaImage, options: &ResizeOptions) -> ToolResult<RgbaImage> {
    let cropped = match options.crop {
        Some(crop) => {
            let fits = crop.width > 0
                && crop.height > 0
                && crop
                    .x
                    .checked_add(crop.width)
                    .is_some_and(|right| right <= source.width())
                && crop
                    .y
                    .checked_add(crop.height)
                    .is_some_and(|bottom| bottom <= source.height());
            if !fits {
                return Err(ToolError::Failed("CropOutsideImage".into()));
            }
            image::imageops::crop_imm(source, crop.x, crop.y, crop.width, crop.height).to_image()
        }
        None => source.clone(),
    };
    let (width, height) = target_size(cropped.width(), cropped.height(), options)?;
    Ok(codec::resize(&cropped, width, height, options.filter.filter_type()))
}

pub fn target_size(width: u32, height: u32, options: &ResizeOptions) -> ToolResult<(u32, u32)> {
    let scaled = |side: u32, factor: f64| (side as f64 * factor).round().max(1.0) as u32;
    let size = match options.mode {
        ResizeMode::None => (width, height),
        ResizeMode::Percentage => {
            if !(options.percentage.is_finite() && options.percentage > 0.0) {
                return Err(ToolError::Failed("InvalidSize".into()));
            }
            let factor = options.percentage / 100.0;
            (scaled(width, factor), scaled(height, factor))
        }
        ResizeMode::Dimensions => {
            let requested_width = options.width.filter(|&w| w > 0);
            let requested_height = options.height.filter(|&h| h > 0);
            match (requested_width, requested_height, options.keep_aspect_ratio) {
                (None, None, _) => (width, height),
                (Some(w), Some(h), false) => (w, h),
                (Some(w), Some(h), true) => {
                    let factor = (w as f64 / width as f64).min(h as f64 / height as f64);
                    (scaled(width, factor).min(w), scaled(height, factor).min(h))
                }
                (Some(w), None, true) => (w, scaled(height, w as f64 / width as f64)),
                (None, Some(h), true) => (scaled(width, h as f64 / height as f64), h),
                (Some(w), None, false) => (w, height),
                (None, Some(h), false) => (width, h),
            }
        }
    };
    codec::check_dimensions(size.0, size.1).map_err(|_| ToolError::Failed("InvalidSize".into()))?;
    Ok(size)
}

/// Crop and/or resize one image file and write the result; prints the written path.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Absolute path of the image file (BMP, ICO, JPEG, PBM, PNG, SVG, TGA, TIFF, WebP) to crop or resize.
    #[arg(short, long, required = true)]
    input: PathBuf,
    /// Absolute path of the file to write.
    #[arg(short, long, required = true)]
    output: PathBuf,
    /// Output format. Defaults to the output file's extension, or PNG when it is not a supported one.
    #[arg(short = 't', long = "type", value_enum, ignore_case = true)]
    format: Option<ImageFileFormat>,
    /// Left edge of the crop rectangle, in pixels of the source image. Used only with --cropWidth and --cropHeight.
    #[arg(long = "cropX", default_value_t = 0)]
    crop_x: u32,
    /// Top edge of the crop rectangle, in pixels of the source image. Used only with --cropWidth and --cropHeight.
    #[arg(long = "cropY", default_value_t = 0)]
    crop_y: u32,
    /// Width of the crop rectangle in pixels. Cropping happens before resizing.
    #[arg(long = "cropWidth", requires = "crop_height", value_parser = clap::value_parser!(u32).range(1..))]
    crop_width: Option<u32>,
    /// Height of the crop rectangle in pixels.
    #[arg(long = "cropHeight", requires = "crop_width", value_parser = clap::value_parser!(u32).range(1..))]
    crop_height: Option<u32>,
    /// Scale both sides by this percentage, for example 50 or 200.
    #[arg(short = 'p', long = "percentage", conflicts_with_all = ["width", "height"])]
    percentage: Option<f64>,
    /// Target width in pixels. Alone, the height follows the aspect ratio.
    #[arg(short = 'w', long = "width", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    width: Option<u32>,
    /// Target height in pixels. Alone, the width follows the aspect ratio. With --width, the image is fitted inside
    /// both unless --stretch is given.
    #[arg(short = 'H', long = "height", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    height: Option<u32>,
    /// Ignore the aspect ratio: use --width and --height as given, and keep the source size for a missing side.
    #[arg(long = "stretch", action = clap::ArgAction::SetTrue)]
    stretch: bool,
    /// Resampling filter.
    #[arg(
        short = 'f',
        long = "filter",
        value_enum,
        ignore_case = true,
        default_value = "lanczos3"
    )]
    filter: ResizeFilter,
    /// Width in pixels to rasterize an SVG input at before cropping and resizing.
    #[arg(long = "svgWidth", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    svg_width: Option<u32>,
    /// Height in pixels to rasterize an SVG input at before cropping and resizing.
    #[arg(long = "svgHeight", value_parser = clap::value_parser!(u32).range(1..=codec::MAX_DIMENSION as i64))]
    svg_height: Option<u32>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    match run_args(&args) {
        Ok(()) => {
            println!("{}", args.output.display());
            Ok(0)
        }
        Err(error) => {
            eprintln!("{error:#}");
            Ok(-1)
        }
    }
}

fn run_args(args: &Args) -> anyhow::Result<()> {
    let mode = if args.percentage.is_some() {
        ResizeMode::Percentage
    } else if args.width.is_some() || args.height.is_some() {
        ResizeMode::Dimensions
    } else {
        ResizeMode::None
    };
    let options = ResizeOptions {
        crop: args.crop_width.zip(args.crop_height).map(|(width, height)| CropRect {
            x: args.crop_x,
            y: args.crop_y,
            width,
            height,
        }),
        mode,
        percentage: args.percentage.unwrap_or(100.0),
        width: args.width,
        height: args.height,
        keep_aspect_ratio: !args.stretch,
        filter: args.filter,
    };
    let bytes = std::fs::read(&args.input).with_context(|| format!("cannot read '{}'", args.input.display()))?;
    let svg_size = SvgSize {
        width: args.svg_width,
        height: args.svg_height,
        ..SvgSize::default()
    };
    let source = codec::decode_with_svg_size(&bytes, Some(&args.input), svg_size).map_err(anyhow::Error::msg)?;
    let result = transform(&source, &options).map_err(|error| anyhow::anyhow!(cli_message(&error)))?;
    let format = args
        .format
        .or_else(|| ImageFileFormat::from_path(&args.output))
        .unwrap_or_default();
    let encoded = codec::encode(&result, format).map_err(anyhow::Error::msg)?;
    std::fs::write(&args.output, encoded).with_context(|| format!("cannot write '{}'", args.output.display()))
}

fn cli_message(error: &ToolError) -> String {
    match error.to_string().as_str() {
        "CropOutsideImage" => "The crop rectangle must lie inside the image.".into(),
        "InvalidSize" => format!(
            "The resulting size must be between 1 and {} pixels.",
            codec::MAX_DIMENSION
        ),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn quadrants() -> RgbaImage {
        RgbaImage::from_fn(8, 4, |x, y| match (x < 4, y < 2) {
            (true, true) => Rgba([255, 0, 0, 255]),
            (false, true) => Rgba([0, 255, 0, 255]),
            (true, false) => Rgba([0, 0, 255, 255]),
            (false, false) => Rgba([255, 255, 255, 255]),
        })
    }

    fn dimensions(width: Option<u32>, height: Option<u32>, keep_aspect_ratio: bool) -> ResizeOptions {
        ResizeOptions {
            mode: ResizeMode::Dimensions,
            width,
            height,
            keep_aspect_ratio,
            ..ResizeOptions::default()
        }
    }

    #[test]
    fn target_sizes() {
        let percent = |percentage| ResizeOptions {
            mode: ResizeMode::Percentage,
            percentage,
            ..ResizeOptions::default()
        };
        assert_eq!(target_size(800, 600, &percent(50.0)).unwrap(), (400, 300));
        assert_eq!(target_size(3, 3, &percent(10.0)).unwrap(), (1, 1));
        assert!(target_size(800, 600, &percent(0.0)).is_err());
        assert_eq!(
            target_size(800, 600, &dimensions(Some(400), None, true)).unwrap(),
            (400, 300)
        );
        assert_eq!(
            target_size(800, 600, &dimensions(None, Some(150), true)).unwrap(),
            (200, 150)
        );
        assert_eq!(
            target_size(800, 600, &dimensions(Some(100), Some(100), true)).unwrap(),
            (100, 75)
        );
        assert_eq!(
            target_size(800, 600, &dimensions(Some(100), Some(100), false)).unwrap(),
            (100, 100)
        );
        assert_eq!(
            target_size(800, 600, &dimensions(Some(100), None, false)).unwrap(),
            (100, 600)
        );
        assert_eq!(target_size(800, 600, &ResizeOptions::default()).unwrap(), (800, 600));
    }

    #[test]
    fn crops_then_resizes() {
        let options = ResizeOptions {
            crop: Some(CropRect {
                x: 4,
                y: 0,
                width: 4,
                height: 4,
            }),
            ..dimensions(Some(2), None, true)
        };
        let options = ResizeOptions {
            filter: ResizeFilter::Nearest,
            ..options
        };
        let result = transform(&quadrants(), &options).unwrap();
        assert_eq!(result.dimensions(), (2, 2));
        assert_eq!(result.get_pixel(0, 0), &Rgba([0, 255, 0, 255]));
        assert_eq!(result.get_pixel(1, 1), &Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn crop_must_be_inside_the_image() {
        for crop in [
            CropRect {
                x: 5,
                y: 0,
                width: 4,
                height: 4,
            },
            CropRect {
                x: 0,
                y: 0,
                width: 0,
                height: 4,
            },
            CropRect {
                x: u32::MAX,
                y: 0,
                width: 1,
                height: 1,
            },
        ] {
            let options = ResizeOptions {
                crop: Some(crop),
                ..ResizeOptions::default()
            };
            assert_eq!(
                transform(&quadrants(), &options).unwrap_err().to_string(),
                "CropOutsideImage"
            );
        }
    }

    #[test]
    fn process_returns_a_preview_or_writes_the_format() {
        let base64 = STANDARD.encode(codec::encode(&quadrants(), ImageFileFormat::Png).unwrap());
        let response = invoke(
            "process",
            serde_json::json!({"input": {"base64": base64}, "mode": "percentage", "percentage": 50}),
        )
        .unwrap();
        assert_eq!(response["width"], 4);
        assert_eq!(response["height"], 2);
        assert_eq!(response["sourceWidth"], 8);
        let preview = STANDARD.decode(response["preview"].as_str().unwrap()).unwrap();
        assert_eq!(codec::decode(&preview, None).unwrap().dimensions(), (4, 2));

        let path = std::env::temp_dir().join(format!("devtoys-imgresize-{}.jpeg", std::process::id()));
        let response = invoke(
            "process",
            serde_json::json!({
                "input": {"base64": base64},
                "crop": {"x": 0, "y": 0, "width": 4, "height": 2},
                "format": "jpeg",
                "outputPath": path.to_string_lossy(),
            }),
        )
        .unwrap();
        assert!(response["preview"].is_null());
        assert!(std::fs::read(&path).unwrap().starts_with(&[0xFF, 0xD8]));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn svg_inputs_are_rasterized_first() {
        let svg =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5"/></svg>"#;
        let response = invoke(
            "process",
            serde_json::json!({"input": {"base64": STANDARD.encode(svg)}, "svgSize": {"width": 100}}),
        )
        .unwrap();
        assert_eq!(
            (response["width"].as_u64(), response["height"].as_u64()),
            (Some(100), Some(50))
        );
    }
}
