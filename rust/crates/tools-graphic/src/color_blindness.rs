use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Context;
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, data_types, unknown_operation};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::codec::{self, ImageFileFormat, SUPPORTED_FILE_TYPES};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ColorBlindnessSimulator",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0101}'),
        strings: "ColorBlindnessSimulator",
        accepted_data_types: &[data_types::IMAGE, data_types::STATIC_IMAGE_FILE],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "simulate" => call(payload, |r: SimulateRequest| simulate(&r)),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorBlindnessMode {
    Protanopia,
    Tritanopia,
    Deuteranopia,
}

impl ColorBlindnessMode {
    pub const ALL: [ColorBlindnessMode; 3] = [
        ColorBlindnessMode::Protanopia,
        ColorBlindnessMode::Tritanopia,
        ColorBlindnessMode::Deuteranopia,
    ];

    fn name(self) -> &'static str {
        match self {
            ColorBlindnessMode::Protanopia => "protanopia",
            ColorBlindnessMode::Tritanopia => "tritanopia",
            ColorBlindnessMode::Deuteranopia => "deuteranopia",
        }
    }

    fn parameters(self) -> &'static Brettel1997Parameters {
        match self {
            ColorBlindnessMode::Protanopia => &PROTANOPIA,
            ColorBlindnessMode::Tritanopia => &TRITANOPIA,
            ColorBlindnessMode::Deuteranopia => &DEUTERANOPIA,
        }
    }
}

/// Brettel 1997 parameters from libDaltonLens (http://daltonlens.org).
struct Brettel1997Parameters {
    /// rgbFromLms . projection1 . lmsFromRgb
    rgb_cvd_from_rgb_1: [f32; 9],
    /// rgbFromLms . projection2 . lmsFromRgb
    rgb_cvd_from_rgb_2: [f32; 9],
    /// normalInLms . lmsFromRgb: the side of this plane picks the projection.
    separation_plane_normal_in_rgb: [f32; 3],
}

const PROTANOPIA: Brettel1997Parameters = Brettel1997Parameters {
    rgb_cvd_from_rgb_1: [
        0.14980, 1.19548, -0.34528, 0.10764, 0.84864, 0.04372, 0.00384, -0.00540, 1.00156,
    ],
    rgb_cvd_from_rgb_2: [
        0.14570, 1.16172, -0.30742, 0.10816, 0.85291, 0.03892, 0.00386, -0.00524, 1.00139,
    ],
    separation_plane_normal_in_rgb: [0.00048, 0.00393, -0.00441],
};

const TRITANOPIA: Brettel1997Parameters = Brettel1997Parameters {
    rgb_cvd_from_rgb_1: [
        1.01277, 0.13548, -0.14826, -0.01243, 0.86812, 0.14431, 0.07589, 0.80500, 0.11911,
    ],
    rgb_cvd_from_rgb_2: [
        0.93678, 0.18979, -0.12657, 0.06154, 0.81526, 0.12320, -0.37562, 1.12767, 0.24796,
    ],
    separation_plane_normal_in_rgb: [0.03901, -0.02788, -0.01113],
};

const DEUTERANOPIA: Brettel1997Parameters = Brettel1997Parameters {
    rgb_cvd_from_rgb_1: [
        0.36477, 0.86381, -0.22858, 0.26294, 0.64245, 0.09462, -0.02006, 0.02728, 0.99278,
    ],
    rgb_cvd_from_rgb_2: [
        0.37298, 0.88166, -0.25464, 0.25954, 0.63506, 0.10540, -0.01980, 0.02784, 0.99196,
    ],
    separation_plane_normal_in_rgb: [-0.00281, -0.00611, 0.00892],
};

const SEVERITY: f32 = 1.0;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulateRequest {
    pub input: BinaryInput,
}

/// Every image is a base64 PNG, the original included, so the webview can show TGA, TIFF and PBM input.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulateResponse {
    pub width: u32,
    pub height: u32,
    pub original: String,
    pub protanopia: String,
    pub tritanopia: String,
    pub deuteranopia: String,
}

pub fn simulate(request: &SimulateRequest) -> ToolResult<SimulateResponse> {
    let path_hint = match &request.input {
        BinaryInput::Path { path } => Some(Path::new(path)),
        BinaryInput::Base64 { .. } => None,
    };
    let original = codec::decode(&request.input.read()?, path_hint).map_err(ToolError::Failed)?;
    let [protanopia, tritanopia, deuteranopia] = simulate_all(&original);
    let png = |image: &RgbaImage| codec::encode_png_base64(image).map_err(ToolError::Failed);
    Ok(SimulateResponse {
        width: original.width(),
        height: original.height(),
        original: png(&original)?,
        protanopia: png(&protanopia)?,
        tritanopia: png(&tritanopia)?,
        deuteranopia: png(&deuteranopia)?,
    })
}

/// The three simulations in the order of [`ColorBlindnessMode::ALL`], computed in parallel as the original does.
pub fn simulate_all(image: &RgbaImage) -> [RgbaImage; 3] {
    std::thread::scope(|scope| {
        ColorBlindnessMode::ALL
            .map(|mode| scope.spawn(move || simulate_color_blindness(image, mode)))
            .map(|handle| handle.join().expect("simulation thread panicked"))
    })
}

pub fn simulate_color_blindness(image: &RgbaImage, mode: ColorBlindnessMode) -> RgbaImage {
    let parameters = mode.parameters();
    let mut output = image.clone();
    for pixel in output.pixels_mut() {
        *pixel = simulate_pixel(*pixel, parameters);
    }
    output
}

fn simulate_pixel(pixel: Rgba<u8>, parameters: &Brettel1997Parameters) -> Rgba<u8> {
    let Rgba([r, g, b, a]) = pixel;
    let linear_r = srgb_to_linear_rgb(r);
    let linear_g = srgb_to_linear_rgb(g);
    let linear_b = srgb_to_linear_rgb(b);

    let normal = &parameters.separation_plane_normal_in_rgb;
    let dot_with_separation_plane = linear_r * normal[0] + linear_g * normal[1] + linear_b * normal[2];
    let m = if dot_with_separation_plane >= 0.0 {
        &parameters.rgb_cvd_from_rgb_1
    } else {
        &parameters.rgb_cvd_from_rgb_2
    };

    let r_cvd = m[0] * linear_r + m[1] * linear_g + m[2] * linear_b;
    let g_cvd = m[3] * linear_r + m[4] * linear_g + m[5] * linear_b;
    let b_cvd = m[6] * linear_r + m[7] * linear_g + m[8] * linear_b;

    let r_cvd = r_cvd * SEVERITY + linear_r * (1.0 - SEVERITY);
    let g_cvd = g_cvd * SEVERITY + linear_g * (1.0 - SEVERITY);
    let b_cvd = b_cvd * SEVERITY + linear_b * (1.0 - SEVERITY);

    Rgba([
        linear_rgb_to_srgb(r_cvd),
        linear_rgb_to_srgb(g_cvd),
        linear_rgb_to_srgb(b_cvd),
        a,
    ])
}

fn srgb_to_linear_rgb(value: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let value = i as f32 / 255.0;
            if value < 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
    })[usize::from(value)]
}

/// The linear branch is computed in double precision and rounded, the other in single precision and truncated,
/// exactly as the original does.
fn linear_rgb_to_srgb(value: f32) -> u8 {
    if value <= 0.0 {
        return 0;
    }
    if value >= 1.0 {
        return 255;
    }
    if value < 0.0031308 {
        return (0.5 + (f64::from(value) * 12.92 * 255.0)) as u8;
    }
    (255.0 * (value.powf(1.0 / 2.4) * 1.055 - 0.055)) as u8
}

/// Simulate color blindness on a picture or screenshot.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Image file path to treat.
    #[arg(short, long)]
    input: PathBuf,
    /// Directory where the result should be persisted. By default, use input file's directory.
    #[arg(short = 'o', long = "outputDirectory")]
    output_directory: Option<PathBuf>,
    /// Hides the progress of the simulation.
    #[arg(short, long, num_args = 0..=1, default_value_t = false, default_missing_value = "true", action = clap::ArgAction::Set)]
    silent: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = std::path::absolute(&args.input)?;
    if !input.is_file() {
        eprintln!("File '{}' was not found.", input.display());
        return Ok(-1);
    }
    let Some(format) = ImageFileFormat::from_path(&input) else {
        eprintln!(
            "File '{}' is not supported. Only files of type {} are supported.",
            input.display(),
            SUPPORTED_FILE_TYPES.join(", ")
        );
        return Ok(-1);
    };
    for path in simulate_file(&input, format, args.output_directory.as_deref())? {
        println!("{}", path.display());
    }
    Ok(0)
}

/// Writes `<name>-<mode><extension>` for each mode, in the input's format, and returns the paths.
fn simulate_file(
    input: &Path,
    format: ImageFileFormat,
    output_directory: Option<&Path>,
) -> anyhow::Result<Vec<PathBuf>> {
    let bytes = std::fs::read(input).with_context(|| format!("cannot read '{}'", input.display()))?;
    let original = codec::decode(&bytes, Some(input)).map_err(anyhow::Error::msg)?;
    let simulations = simulate_all(&original);

    let directory = match output_directory {
        Some(directory) => std::path::absolute(directory)?,
        None => input.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    std::fs::create_dir_all(&directory).with_context(|| format!("cannot create '{}'", directory.display()))?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let extension = input
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    ColorBlindnessMode::ALL
        .iter()
        .zip(&simulations)
        .map(|(mode, image)| {
            let path = directory.join(format!("{stem}-{}{extension}", mode.name()));
            let encoded = codec::encode(image, format).map_err(anyhow::Error::msg)?;
            std::fs::write(&path, encoded).with_context(|| format!("cannot write '{}'", path.display()))?;
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    fn pixel(mode: ColorBlindnessMode, rgba: [u8; 4]) -> [u8; 4] {
        simulate_pixel(Rgba(rgba), mode.parameters()).0
    }

    #[test]
    fn black_and_white_are_preserved() {
        for mode in ColorBlindnessMode::ALL {
            assert_eq!(pixel(mode, [0, 0, 0, 255]), [0, 0, 0, 255], "{mode:?}");
            let white = pixel(mode, [255, 255, 255, 255]);
            assert!(white.iter().all(|c| *c >= 253), "{mode:?} {white:?}");
        }
    }

    #[test]
    fn alpha_is_kept() {
        assert_eq!(pixel(ColorBlindnessMode::Tritanopia, [10, 200, 30, 77])[3], 77);
    }

    #[test]
    fn primary_colors_match_reference_values() {
        for (mode, input, expected) in [
            (ColorBlindnessMode::Protanopia, [255, 0, 0], [107, 92, 12]),
            (ColorBlindnessMode::Deuteranopia, [255, 0, 0], [164, 139, 0]),
            (ColorBlindnessMode::Tritanopia, [0, 0, 255], [0, 98, 136]),
            (ColorBlindnessMode::Protanopia, [30, 144, 255], [36, 143, 254]),
            (ColorBlindnessMode::Deuteranopia, [10, 200, 30], [188, 163, 47]),
            (ColorBlindnessMode::Tritanopia, [200, 120, 50], [204, 111, 123]),
        ] {
            let [r, g, b] = input;
            let [er, eg, eb] = expected;
            assert_eq!(pixel(mode, [r, g, b, 255]), [er, eg, eb, 255], "{mode:?} {input:?}");
        }
    }

    /// Expected values come from an independent single-precision reimplementation of
    /// ColorBlindnessSimulatorHelper.cs, covering the linear sRGB branch and the second projection plane.
    #[test]
    fn dark_and_saturated_colors_match_float32_reference() {
        for (mode, input, expected) in [
            (ColorBlindnessMode::Protanopia, [1, 2, 3], [2, 2, 3]),
            (ColorBlindnessMode::Deuteranopia, [0, 0, 1], [0, 0, 1]),
            (ColorBlindnessMode::Tritanopia, [255, 255, 0], [255, 238, 241]),
        ] {
            let [r, g, b] = input;
            let [er, eg, eb] = expected;
            assert_eq!(pixel(mode, [r, g, b, 9]), [er, eg, eb, 9], "{mode:?} {input:?}");
        }
    }

    #[test]
    fn srgb_conversions() {
        assert_eq!(srgb_to_linear_rgb(0), 0.0);
        assert_eq!(srgb_to_linear_rgb(255), 1.0);
        assert_eq!(linear_rgb_to_srgb(0.001), 3);
        assert_eq!(linear_rgb_to_srgb(0.5), 187);
        assert_eq!(linear_rgb_to_srgb(-1.0), 0);
        assert_eq!(linear_rgb_to_srgb(2.0), 255);
    }

    #[test]
    fn simulate_returns_four_pngs() {
        let png = codec::encode(&codec::sample_image(), ImageFileFormat::Png).unwrap();
        let response = invoke(
            "simulate",
            serde_json::json!({"input": {"base64": STANDARD.encode(png)}}),
        )
        .unwrap();
        assert_eq!(response["width"], 7);
        assert_eq!(response["height"], 5);
        for key in ["original", "protanopia", "tritanopia", "deuteranopia"] {
            let bytes = STANDARD.decode(response[key].as_str().unwrap()).unwrap();
            assert!(bytes.starts_with(b"\x89PNG"), "{key}");
        }
        let protanopia = codec::decode(
            &STANDARD.decode(response["protanopia"].as_str().unwrap()).unwrap(),
            None,
        );
        assert_eq!(
            protanopia.unwrap(),
            simulate_color_blindness(&codec::sample_image(), ColorBlindnessMode::Protanopia)
        );
    }

    #[test]
    fn simulate_reports_invalid_image() {
        let result = invoke(
            "simulate",
            serde_json::json!({"input": {"base64": STANDARD.encode(b"nope")}}),
        );
        assert!(matches!(result, Err(ToolError::Failed(_))));
    }

    #[test]
    fn cli_writes_one_file_per_mode_in_input_format() {
        let directory = std::env::temp_dir().join(format!("devtoys-cbs-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let input = directory.join("picture.tga");
        std::fs::write(
            &input,
            codec::encode(&codec::sample_image(), ImageFileFormat::Tga).unwrap(),
        )
        .unwrap();

        let output_directory = directory.join("out");
        let paths = simulate_file(&input, ImageFileFormat::Tga, Some(&output_directory)).unwrap();
        let names: Vec<_> = paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "picture-protanopia.tga",
                "picture-tritanopia.tga",
                "picture-deuteranopia.tga"
            ]
        );
        let written = codec::decode(&std::fs::read(&paths[2]).unwrap(), Some(&paths[2])).unwrap();
        assert_eq!(
            written,
            simulate_color_blindness(&codec::sample_image(), ColorBlindnessMode::Deuteranopia)
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
