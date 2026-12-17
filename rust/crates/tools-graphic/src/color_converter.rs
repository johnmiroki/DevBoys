//! This software includes material derived from CSS Color Module Level 4 (https://www.w3.org/TR/css-color-4/) and its
//! sample code: the color space conversion matrices and functions, and the CSS named colors.
//! Copyright © 2025 World Wide Web Consortium. https://www.w3.org/copyright/software-license-2023/

use devtoys_api::{Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ColorConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F2F6}'),
        strings: "ColorConverter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| convert(&r.input)),
        "contrast" => call(payload, |r: ContrastRequest| contrast(&r.foreground, &r.background)),
        _ => unknown_operation(op),
    }
}

const INVALID_COLOR: &str = "InvalidColor";

/// A color in sRGB with gamma-encoded components. Components are not clamped, so Lab, LCH, OKLab and OKLCH colors
/// outside the sRGB gamut keep their exact values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub rgb: [f64; 3],
    pub alpha: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub hex: String,
    pub hexa: String,
    pub rgb: String,
    pub rgba: String,
    pub hsl: String,
    pub hsla: String,
    pub hsv: String,
    pub hwb: String,
    pub cmyk: String,
    pub lab: String,
    pub lch: String,
    pub oklab: String,
    pub oklch: String,
    /// The CSS named color with exactly this value, if any.
    pub name: Option<String>,
    pub alpha: f64,
    /// True when the color lies outside sRGB; the sRGB-based formats then show it clipped to the gamut.
    pub out_of_gamut: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastRequest {
    pub foreground: String,
    pub background: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContrastResponse {
    pub ratio: f64,
    /// The ratio truncated to two decimals, as WCAG forbids rounding up to a threshold: `4.49:1`.
    pub ratio_text: String,
    pub aa_normal_text: bool,
    pub aa_large_text: bool,
    pub aaa_normal_text: bool,
    pub aaa_large_text: bool,
}

pub fn convert(input: &str) -> ToolResult<ConvertResponse> {
    let color = parse(input).ok_or_else(|| ToolError::Failed(INVALID_COLOR.into()))?;
    Ok(formats(color))
}

pub fn contrast(foreground: &str, background: &str) -> ToolResult<ContrastResponse> {
    let invalid = || ToolError::Failed(INVALID_COLOR.into());
    let foreground = parse(foreground).ok_or_else(invalid)?;
    let background = parse(background).ok_or_else(invalid)?;
    let ratio = contrast_ratio(foreground, background);
    let floating_point_slack = ratio + 1e-9;
    Ok(ContrastResponse {
        ratio,
        ratio_text: format!("{}:1", format_number((floating_point_slack * 100.0).floor() / 100.0, 2)),
        aa_normal_text: floating_point_slack >= 4.5,
        aa_large_text: floating_point_slack >= 3.0,
        aaa_normal_text: floating_point_slack >= 7.0,
        aaa_large_text: floating_point_slack >= 4.5,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Number(f64),
    Percent(f64),
    Degrees(f64),
    None,
}

pub fn parse(text: &str) -> Option<Color> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex(hex);
    }
    if text == "transparent" {
        return Some(Color {
            rgb: [0.0; 3],
            alpha: 0.0,
        });
    }
    if let Some(&(_, value)) = NAMED_COLORS.iter().find(|(name, _)| *name == text) {
        return Some(from_rgb24(value));
    }
    if let Some(color) = parse_hex(&text) {
        return Some(color);
    }
    parse_function(&text)
}

fn from_rgb24(value: u32) -> Color {
    Color {
        rgb: [value >> 16, value >> 8, value].map(|c| (c & 0xFF) as f64 / 255.0),
        alpha: 1.0,
    }
}

fn parse_hex(hex: &str) -> Option<Color> {
    let digits: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    let channels: Vec<u32> = match digits.len() {
        3 | 4 => digits.iter().map(|d| d * 17).collect(),
        6 | 8 => digits.chunks(2).map(|pair| pair[0] * 16 + pair[1]).collect(),
        _ => return None,
    };
    Some(Color {
        rgb: [channels[0], channels[1], channels[2]].map(|c| c as f64 / 255.0),
        alpha: channels.get(3).map_or(1.0, |&a| a as f64 / 255.0),
    })
}

fn parse_token(text: &str) -> Option<Token> {
    if text == "none" {
        return Some(Token::None);
    }
    let number = |digits: &str| digits.parse::<f64>().ok().filter(|value| value.is_finite());
    if let Some(value) = text.strip_suffix('%') {
        return number(value).map(Token::Percent);
    }
    for (unit, to_degrees) in [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ] {
        if let Some(value) = text.strip_suffix(unit) {
            return number(value).map(|value| Token::Degrees(value * to_degrees));
        }
    }
    number(text).map(Token::Number)
}

/// `name(a b c / alpha)`, `name(a, b, c, alpha)` and `name(a b c)`.
fn parse_function(text: &str) -> Option<Color> {
    let (name, rest) = text.split_once('(')?;
    let arguments = rest.trim_end().strip_suffix(')')?;
    let (components, alpha) = match arguments.split_once('/') {
        Some((components, alpha)) => (components, Some(alpha)),
        None => (arguments, None),
    };
    let tokenize = |text: &str| -> Option<Vec<Token>> {
        text.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(parse_token)
            .collect()
    };
    let mut components = tokenize(components)?;
    let count = if matches!(name.trim(), "cmyk" | "device-cmyk") {
        4
    } else {
        3
    };
    let alpha = match alpha {
        Some(alpha) => match tokenize(alpha)?.as_slice() {
            [alpha] => Some(*alpha),
            _ => return None,
        },
        None if components.len() == count + 1 => components.pop(),
        None => None,
    };
    if components.len() != count {
        return None;
    }
    let alpha = match alpha {
        None => 1.0,
        Some(token) => percent_or_number(token, 1.0)?.clamp(0.0, 1.0),
    };
    let rgb = match name.trim() {
        "rgb" | "rgba" => rgb_components(&components)?,
        "hsl" | "hsla" => {
            let [h, s, l] = hue_and_percentages(&components)?;
            hsl_to_rgb(h, s, l)
        }
        "hsv" | "hsva" | "hsb" | "hsba" => {
            let [h, s, v] = hue_and_percentages(&components)?;
            hsv_to_rgb(h, s, v)
        }
        "hwb" => {
            let [h, w, b] = hue_and_percentages(&components)?;
            hwb_to_rgb(h, w, b)
        }
        "lab" => {
            let lightness = percent_or_number(components[0], 100.0)?.clamp(0.0, 100.0);
            let a = percent_or_number(components[1], 125.0)?;
            let b = percent_or_number(components[2], 125.0)?;
            lab_to_srgb([lightness, a, b])
        }
        "lch" => {
            let lightness = percent_or_number(components[0], 100.0)?.clamp(0.0, 100.0);
            let chroma = percent_or_number(components[1], 150.0)?.max(0.0);
            lab_to_srgb(polar_to_rectangular(lightness, chroma, hue(components[2])?))
        }
        "oklab" => {
            let lightness = percent_or_number(components[0], 1.0)?.clamp(0.0, 1.0);
            let a = percent_or_number(components[1], 0.4)?;
            let b = percent_or_number(components[2], 0.4)?;
            oklab_to_srgb([lightness, a, b])
        }
        "oklch" => {
            let lightness = percent_or_number(components[0], 1.0)?.clamp(0.0, 1.0);
            let chroma = percent_or_number(components[1], 0.4)?.max(0.0);
            oklab_to_srgb(polar_to_rectangular(lightness, chroma, hue(components[2])?))
        }
        "cmyk" | "device-cmyk" => {
            let [c, m, y, k] = [0, 1, 2, 3].map(|i| percent_or_number(components[i], 1.0).map(|v| v.clamp(0.0, 1.0)));
            cmyk_to_rgb([c?, m?, y?, k?])
        }
        _ => return None,
    };
    Some(Color { rgb, alpha })
}

/// `none` is zero, as CSS treats a missing component when rendering.
fn percent_or_number(token: Token, reference: f64) -> Option<f64> {
    match token {
        Token::Number(value) => Some(value),
        Token::Percent(value) => Some(value / 100.0 * reference),
        Token::None => Some(0.0),
        Token::Degrees(_) => None,
    }
}

fn hue(token: Token) -> Option<f64> {
    match token {
        Token::Number(value) | Token::Degrees(value) => Some(value.rem_euclid(360.0)),
        Token::None => Some(0.0),
        Token::Percent(_) => None,
    }
}

fn rgb_components(components: &[Token]) -> Option<[f64; 3]> {
    let channel = |token| percent_or_number(token, 255.0).map(|value| (value / 255.0).clamp(0.0, 1.0));
    Some([
        channel(components[0])?,
        channel(components[1])?,
        channel(components[2])?,
    ])
}

fn hue_and_percentages(components: &[Token]) -> Option<[f64; 3]> {
    let percentage = |token| percent_or_number(token, 100.0).map(|value| value.clamp(0.0, 100.0));
    Some([
        hue(components[0])?,
        percentage(components[1])?,
        percentage(components[2])?,
    ])
}

/// CSS Color 4 § 7.1 `hslToRgb`, saturation and lightness in percent.
fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
    let (saturation, lightness) = (saturation / 100.0, lightness / 100.0);
    let f = |n: f64| {
        let k = (n + hue / 30.0) % 12.0;
        let a = saturation * lightness.min(1.0 - lightness);
        lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0)]
}

fn hsv_to_rgb(hue: f64, saturation: f64, value: f64) -> [f64; 3] {
    let (saturation, value) = (saturation / 100.0, value / 100.0);
    let f = |n: f64| {
        let k = (n + hue / 60.0) % 6.0;
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

/// CSS Color 4 § 8.1 `hwbToRgb`.
fn hwb_to_rgb(hue: f64, whiteness: f64, blackness: f64) -> [f64; 3] {
    let (whiteness, blackness) = (whiteness / 100.0, blackness / 100.0);
    if whiteness + blackness >= 1.0 {
        let gray = whiteness / (whiteness + blackness);
        return [gray; 3];
    }
    hsl_to_rgb(hue, 100.0, 50.0).map(|c| c * (1.0 - whiteness - blackness) + whiteness)
}

/// The naive conversion of CSS Color 5 `device-cmyk()` (no color profile).
fn cmyk_to_rgb([c, m, y, k]: [f64; 4]) -> [f64; 3] {
    [c, m, y].map(|v| 1.0 - (v * (1.0 - k) + k).min(1.0))
}

fn rgb_to_cmyk([r, g, b]: [f64; 3]) -> [f64; 4] {
    let k = 1.0 - r.max(g).max(b);
    if k >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let ink = |v: f64| (1.0 - v - k) / (1.0 - k);
    [ink(r), ink(g), ink(b), k]
}

/// CSS Color 4 § 7.2 `rgbToHsl`: hue in degrees, saturation and lightness in percent; hue 0 when achromatic.
fn rgb_to_hsl([r, g, b]: [f64; 3]) -> [f64; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (min + max) / 2.0;
    let d = max - min;
    let (mut hue, mut saturation) = (0.0, 0.0);
    if d != 0.0 {
        saturation = if lightness.abs() <= 1e-5 || (1.0 - lightness).abs() < 1e-5 {
            0.0
        } else {
            (max - lightness) / lightness.min(1.0 - lightness)
        };
        hue = rgb_hue([r, g, b], max, d);
    }
    if saturation < 0.0 {
        hue += 180.0;
        saturation = saturation.abs();
    }
    [hue.rem_euclid(360.0), saturation * 100.0, lightness * 100.0]
}

fn rgb_hue([r, g, b]: [f64; 3], max: f64, d: f64) -> f64 {
    let sector = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    sector * 60.0
}

fn rgb_to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let hue = if d == 0.0 { 0.0 } else { rgb_hue([r, g, b], max, d) };
    let saturation = if max == 0.0 { 0.0 } else { d / max };
    [hue.rem_euclid(360.0), saturation * 100.0, max * 100.0]
}

/// CSS Color 4 § 8.2 `rgbToHwb`.
fn rgb_to_hwb([r, g, b]: [f64; 3]) -> [f64; 3] {
    let max = r.max(g).max(b);
    let white = r.min(g).min(b);
    let black = 1.0 - max;
    let d = max - white;
    let hue = if d == 0.0 || white + black >= 1.0 - 1e-5 {
        0.0
    } else {
        rgb_hue([r, g, b], max, d)
    };
    [hue.rem_euclid(360.0), white * 100.0, black * 100.0]
}

type Matrix = [[f64; 3]; 3];

fn multiply(matrix: &Matrix, vector: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

// The matrices and white points below are those of the CSS Color 4 sample code (conversions.js).
const D50: [f64; 3] = [0.3457 / 0.3585, 1.0, (1.0 - 0.3457 - 0.3585) / 0.3585];

const LINEAR_SRGB_TO_XYZ: Matrix = [
    [506752.0 / 1228815.0, 87881.0 / 245763.0, 12673.0 / 70218.0],
    [87098.0 / 409605.0, 175762.0 / 245763.0, 12673.0 / 175545.0],
    [7918.0 / 409605.0, 87881.0 / 737289.0, 1001167.0 / 1053270.0],
];

const XYZ_TO_LINEAR_SRGB: Matrix = [
    [12831.0 / 3959.0, -329.0 / 214.0, -1974.0 / 3959.0],
    [-851781.0 / 878810.0, 1648619.0 / 878810.0, 36519.0 / 878810.0],
    [705.0 / 12673.0, -2585.0 / 12673.0, 705.0 / 667.0],
];

const D65_TO_D50: Matrix = [
    [1.0479297925449969, 0.022946870601609652, -0.05019226628920524],
    [0.02962780877005599, 0.9904344267538799, -0.017073799063418826],
    [-0.009243040646204504, 0.015055191490298152, 0.7518742814281371],
];

const D50_TO_D65: Matrix = [
    [0.955473421488075, -0.02309845494876471, 0.06325924320057072],
    [-0.0283697093338637, 1.0099953980813041, 0.021041441191917323],
    [0.012314014864481998, -0.020507649298898964, 1.330365926242124],
];

#[allow(clippy::excessive_precision, reason = "digits as published in the CSS sample code")]
const XYZ_TO_LMS: Matrix = [
    [0.8190224379967030, 0.3619062600528904, -0.1288737815209879],
    [0.0329836539323885, 0.9292868615863434, 0.0361446663506424],
    [0.0481771893596242, 0.2642395317527308, 0.6335478284694309],
];

#[allow(clippy::excessive_precision, reason = "digits as published in the CSS sample code")]
const LMS_TO_OKLAB: Matrix = [
    [0.2104542683093140, 0.7936177747023054, -0.0040720430116193],
    [1.9779985324311684, -2.4285922420485799, 0.4505937096174110],
    [0.0259040424655478, 0.7827717124575296, -0.8086757549230774],
];

#[allow(clippy::excessive_precision, reason = "digits as published in the CSS sample code")]
const LMS_TO_XYZ: Matrix = [
    [1.2268798758459243, -0.5578149944602171, 0.2813910456659647],
    [-0.0405757452148008, 1.1122868032803170, -0.0717110580655164],
    [-0.0763729366746601, -0.4214933324022432, 1.5869240198367816],
];

#[allow(clippy::excessive_precision, reason = "digits as published in the CSS sample code")]
const OKLAB_TO_LMS: Matrix = [
    [1.0000000000000000, 0.3963377773761749, 0.2158037573099136],
    [1.0000000000000000, -0.1055613458156586, -0.0638541728258133],
    [1.0000000000000000, -0.0894841775298119, -1.2914855480194092],
];

const LAB_EPSILON: f64 = 216.0 / 24389.0;
const LAB_KAPPA: f64 = 24389.0 / 27.0;

fn to_linear(rgb: [f64; 3]) -> [f64; 3] {
    rgb.map(|value| {
        let magnitude = value.abs();
        if magnitude <= 0.04045 {
            value / 12.92
        } else {
            value.signum() * ((magnitude + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn to_gamma(rgb: [f64; 3]) -> [f64; 3] {
    rgb.map(|value| {
        let magnitude = value.abs();
        if magnitude > 0.0031308 {
            value.signum() * (1.055 * magnitude.powf(1.0 / 2.4) - 0.055)
        } else {
            12.92 * value
        }
    })
}

fn srgb_to_lab(rgb: [f64; 3]) -> [f64; 3] {
    let xyz = multiply(&D65_TO_D50, multiply(&LINEAR_SRGB_TO_XYZ, to_linear(rgb)));
    let f = [0, 1, 2].map(|i| {
        let value = xyz[i] / D50[i];
        if value > LAB_EPSILON {
            value.cbrt()
        } else {
            (LAB_KAPPA * value + 16.0) / 116.0
        }
    });
    [116.0 * f[1] - 16.0, 500.0 * (f[0] - f[1]), 200.0 * (f[1] - f[2])]
}

fn lab_to_srgb([lightness, a, b]: [f64; 3]) -> [f64; 3] {
    let f1 = (lightness + 16.0) / 116.0;
    let f0 = f1 + a / 500.0;
    let f2 = f1 - b / 200.0;
    let cube_or_linear = |f: f64| {
        if f.powi(3) > LAB_EPSILON {
            f.powi(3)
        } else {
            (116.0 * f - 16.0) / LAB_KAPPA
        }
    };
    let y = if lightness > LAB_KAPPA * LAB_EPSILON {
        f1.powi(3)
    } else {
        lightness / LAB_KAPPA
    };
    let xyz = [cube_or_linear(f0) * D50[0], y * D50[1], cube_or_linear(f2) * D50[2]];
    to_gamma(multiply(&XYZ_TO_LINEAR_SRGB, multiply(&D50_TO_D65, xyz)))
}

fn srgb_to_oklab(rgb: [f64; 3]) -> [f64; 3] {
    let lms = multiply(&XYZ_TO_LMS, multiply(&LINEAR_SRGB_TO_XYZ, to_linear(rgb)));
    multiply(&LMS_TO_OKLAB, lms.map(f64::cbrt))
}

fn oklab_to_srgb(oklab: [f64; 3]) -> [f64; 3] {
    let lms = multiply(&OKLAB_TO_LMS, oklab).map(|value| value.powi(3));
    to_gamma(multiply(&XYZ_TO_LINEAR_SRGB, multiply(&LMS_TO_XYZ, lms)))
}

fn polar_to_rectangular(lightness: f64, chroma: f64, hue: f64) -> [f64; 3] {
    let radians = hue.to_radians();
    [lightness, chroma * radians.cos(), chroma * radians.sin()]
}

/// The hue is 0 below `epsilon` chroma, where CSS calls it powerless.
fn rectangular_to_polar([lightness, a, b]: [f64; 3], epsilon: f64) -> [f64; 3] {
    let chroma = a.hypot(b);
    let hue = if chroma <= epsilon {
        0.0
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    };
    [lightness, chroma, hue]
}

/// WCAG 2.2 "relative luminance": 0.2126 R + 0.7152 G + 0.0722 B of the linearized channels (threshold 0.04045).
fn relative_luminance(rgb: [f64; 3]) -> f64 {
    let [r, g, b] = to_linear(rgb);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn composite(top: Color, bottom: [f64; 3]) -> [f64; 3] {
    let clamped = top.rgb.map(|c| c.clamp(0.0, 1.0));
    [0, 1, 2].map(|i| clamped[i] * top.alpha + bottom[i] * (1.0 - top.alpha))
}

/// A translucent background is first composited over white, then the foreground over it.
pub fn contrast_ratio(foreground: Color, background: Color) -> f64 {
    let background = composite(background, [1.0; 3]);
    let foreground = composite(foreground, background);
    let (l1, l2) = (relative_luminance(foreground), relative_luminance(background));
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

fn format_number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" { "0".into() } else { text.into() }
}

const GAMUT_TOLERANCE: f64 = 0.0005;

pub fn formats(color: Color) -> ConvertResponse {
    let clipped = color.rgb.map(|c| c.clamp(0.0, 1.0));
    let bytes = clipped.map(|c| (c * 255.0).round() as u8);
    let alpha_byte = (color.alpha * 255.0).round() as u8;
    let alpha = format_number(color.alpha, 3);
    let slash_alpha = if color.alpha < 1.0 {
        format!(" / {alpha}")
    } else {
        String::new()
    };
    let n = format_number;
    let [r, g, b] = bytes;
    let [h, s, l] = rgb_to_hsl(clipped);
    let [hv, sv, v] = rgb_to_hsv(clipped);
    let [hw, w, bk] = rgb_to_hwb(clipped);
    let [c, m, y, k] = rgb_to_cmyk(clipped);
    let lab = srgb_to_lab(color.rgb);
    let lch = rectangular_to_polar(lab, 0.0015);
    let oklab = srgb_to_oklab(color.rgb);
    let oklch = rectangular_to_polar(oklab, 0.000004);
    let name = if color.alpha == 0.0 && bytes == [0, 0, 0] {
        Some("transparent".to_owned())
    } else if color.alpha == 1.0 {
        let value = (r as u32) << 16 | (g as u32) << 8 | b as u32;
        NAMED_COLORS
            .iter()
            .find(|(_, named)| *named == value)
            .map(|(name, _)| (*name).to_owned())
    } else {
        None
    };
    ConvertResponse {
        hex: format!("#{r:02x}{g:02x}{b:02x}"),
        hexa: format!("#{r:02x}{g:02x}{b:02x}{alpha_byte:02x}"),
        rgb: format!("rgb({r} {g} {b}{slash_alpha})"),
        rgba: format!("rgba({r}, {g}, {b}, {alpha})"),
        hsl: format!("hsl({} {}% {}%{slash_alpha})", n(h, 2), n(s, 2), n(l, 2)),
        hsla: format!("hsla({}, {}%, {}%, {alpha})", n(h, 2), n(s, 2), n(l, 2)),
        hsv: format!("hsv({} {}% {}%{slash_alpha})", n(hv, 2), n(sv, 2), n(v, 2)),
        hwb: format!("hwb({} {}% {}%{slash_alpha})", n(hw, 2), n(w, 2), n(bk, 2)),
        cmyk: format!(
            "device-cmyk({}% {}% {}% {}%{slash_alpha})",
            n(c * 100.0, 2),
            n(m * 100.0, 2),
            n(y * 100.0, 2),
            n(k * 100.0, 2)
        ),
        lab: format!("lab({} {} {}{slash_alpha})", n(lab[0], 2), n(lab[1], 2), n(lab[2], 2)),
        lch: format!("lch({} {} {}{slash_alpha})", n(lch[0], 2), n(lch[1], 2), n(lch[2], 2)),
        oklab: format!(
            "oklab({} {} {}{slash_alpha})",
            n(oklab[0], 4),
            n(oklab[1], 4),
            n(oklab[2], 4)
        ),
        oklch: format!(
            "oklch({} {} {}{slash_alpha})",
            n(oklch[0], 4),
            n(oklch[1], 4),
            n(oklch[2], 2)
        ),
        name,
        alpha: color.alpha,
        out_of_gamut: color
            .rgb
            .iter()
            .any(|&c| !(-GAMUT_TOLERANCE..=1.0 + GAMUT_TOLERANCE).contains(&c)),
    }
}

/// The 148 named colors of CSS Color Module Level 4, § 6.1 (https://www.w3.org/TR/css-color-4/#named-colors).
pub const NAMED_COLORS: [(&str, u32); 148] = [
    ("aliceblue", 0xF0F8FF),
    ("antiquewhite", 0xFAEBD7),
    ("aqua", 0x00FFFF),
    ("aquamarine", 0x7FFFD4),
    ("azure", 0xF0FFFF),
    ("beige", 0xF5F5DC),
    ("bisque", 0xFFE4C4),
    ("black", 0x000000),
    ("blanchedalmond", 0xFFEBCD),
    ("blue", 0x0000FF),
    ("blueviolet", 0x8A2BE2),
    ("brown", 0xA52A2A),
    ("burlywood", 0xDEB887),
    ("cadetblue", 0x5F9EA0),
    ("chartreuse", 0x7FFF00),
    ("chocolate", 0xD2691E),
    ("coral", 0xFF7F50),
    ("cornflowerblue", 0x6495ED),
    ("cornsilk", 0xFFF8DC),
    ("crimson", 0xDC143C),
    ("cyan", 0x00FFFF),
    ("darkblue", 0x00008B),
    ("darkcyan", 0x008B8B),
    ("darkgoldenrod", 0xB8860B),
    ("darkgray", 0xA9A9A9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xA9A9A9),
    ("darkkhaki", 0xBDB76B),
    ("darkmagenta", 0x8B008B),
    ("darkolivegreen", 0x556B2F),
    ("darkorange", 0xFF8C00),
    ("darkorchid", 0x9932CC),
    ("darkred", 0x8B0000),
    ("darksalmon", 0xE9967A),
    ("darkseagreen", 0x8FBC8F),
    ("darkslateblue", 0x483D8B),
    ("darkslategray", 0x2F4F4F),
    ("darkslategrey", 0x2F4F4F),
    ("darkturquoise", 0x00CED1),
    ("darkviolet", 0x9400D3),
    ("deeppink", 0xFF1493),
    ("deepskyblue", 0x00BFFF),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1E90FF),
    ("firebrick", 0xB22222),
    ("floralwhite", 0xFFFAF0),
    ("forestgreen", 0x228B22),
    ("fuchsia", 0xFF00FF),
    ("gainsboro", 0xDCDCDC),
    ("ghostwhite", 0xF8F8FF),
    ("gold", 0xFFD700),
    ("goldenrod", 0xDAA520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xADFF2F),
    ("grey", 0x808080),
    ("honeydew", 0xF0FFF0),
    ("hotpink", 0xFF69B4),
    ("indianred", 0xCD5C5C),
    ("indigo", 0x4B0082),
    ("ivory", 0xFFFFF0),
    ("khaki", 0xF0E68C),
    ("lavender", 0xE6E6FA),
    ("lavenderblush", 0xFFF0F5),
    ("lawngreen", 0x7CFC00),
    ("lemonchiffon", 0xFFFACD),
    ("lightblue", 0xADD8E6),
    ("lightcoral", 0xF08080),
    ("lightcyan", 0xE0FFFF),
    ("lightgoldenrodyellow", 0xFAFAD2),
    ("lightgray", 0xD3D3D3),
    ("lightgreen", 0x90EE90),
    ("lightgrey", 0xD3D3D3),
    ("lightpink", 0xFFB6C1),
    ("lightsalmon", 0xFFA07A),
    ("lightseagreen", 0x20B2AA),
    ("lightskyblue", 0x87CEFA),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xB0C4DE),
    ("lightyellow", 0xFFFFE0),
    ("lime", 0x00FF00),
    ("limegreen", 0x32CD32),
    ("linen", 0xFAF0E6),
    ("magenta", 0xFF00FF),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66CDAA),
    ("mediumblue", 0x0000CD),
    ("mediumorchid", 0xBA55D3),
    ("mediumpurple", 0x9370DB),
    ("mediumseagreen", 0x3CB371),
    ("mediumslateblue", 0x7B68EE),
    ("mediumspringgreen", 0x00FA9A),
    ("mediumturquoise", 0x48D1CC),
    ("mediumvioletred", 0xC71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xF5FFFA),
    ("mistyrose", 0xFFE4E1),
    ("moccasin", 0xFFE4B5),
    ("navajowhite", 0xFFDEAD),
    ("navy", 0x000080),
    ("oldlace", 0xFDF5E6),
    ("olive", 0x808000),
    ("olivedrab", 0x6B8E23),
    ("orange", 0xFFA500),
    ("orangered", 0xFF4500),
    ("orchid", 0xDA70D6),
    ("palegoldenrod", 0xEEE8AA),
    ("palegreen", 0x98FB98),
    ("paleturquoise", 0xAFEEEE),
    ("palevioletred", 0xDB7093),
    ("papayawhip", 0xFFEFD5),
    ("peachpuff", 0xFFDAB9),
    ("peru", 0xCD853F),
    ("pink", 0xFFC0CB),
    ("plum", 0xDDA0DD),
    ("powderblue", 0xB0E0E6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xFF0000),
    ("rosybrown", 0xBC8F8F),
    ("royalblue", 0x4169E1),
    ("saddlebrown", 0x8B4513),
    ("salmon", 0xFA8072),
    ("sandybrown", 0xF4A460),
    ("seagreen", 0x2E8B57),
    ("seashell", 0xFFF5EE),
    ("sienna", 0xA0522D),
    ("silver", 0xC0C0C0),
    ("skyblue", 0x87CEEB),
    ("slateblue", 0x6A5ACD),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xFFFAFA),
    ("springgreen", 0x00FF7F),
    ("steelblue", 0x4682B4),
    ("tan", 0xD2B48C),
    ("teal", 0x008080),
    ("thistle", 0xD8BFD8),
    ("tomato", 0xFF6347),
    ("turquoise", 0x40E0D0),
    ("violet", 0xEE82EE),
    ("wheat", 0xF5DEB3),
    ("white", 0xFFFFFF),
    ("whitesmoke", 0xF5F5F5),
    ("yellow", 0xFFFF00),
    ("yellowgreen", 0x9ACD32),
];

/// Convert a color between HEX, RGB, HSL, HSV, HWB, CMYK, Lab, LCH, OKLab, OKLCH and CSS names; prints compact JSON.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The color, in any supported syntax: #ff8000, rgb(255 128 0 / 50%), hsl(30 100% 50%), hsv(30 100% 100%),
    /// hwb(30 0% 0%), device-cmyk(0% 50% 100% 0%), lab(67.8 45.5 74.8), lch(...), oklab(...), oklch(...), orange.
    #[arg(short, long, required = true)]
    input: String,
    /// A second color to compute the WCAG 2 contrast ratio against, in the same syntaxes.
    #[arg(short, long = "contrastWith")]
    contrast_with: Option<String>,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let result = convert(&args.input).and_then(|formats| {
        let mut output = serde_json::to_value(formats).map_err(|e| ToolError::Failed(e.to_string()))?;
        if let Some(background) = &args.contrast_with {
            let ratio = contrast(&args.input, background)?;
            output["contrast"] = serde_json::to_value(ratio).map_err(|e| ToolError::Failed(e.to_string()))?;
        }
        Ok(output)
    });
    match result {
        Ok(output) => {
            println!("{output}");
            Ok(0)
        }
        Err(_) => {
            eprintln!("Not a valid color.");
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb255(text: &str) -> [f64; 3] {
        parse(text).unwrap_or_else(|| panic!("{text}")).rgb.map(|c| c * 255.0)
    }

    fn assert_close(actual: [f64; 3], expected: [f64; 3], tolerance: f64, label: &str) {
        for i in 0..3 {
            assert!(
                (actual[i] - expected[i]).abs() <= tolerance,
                "{label}: {actual:?} != {expected:?}"
            );
        }
    }

    /// Expected values from the CSS Color 4 sample code (drafts.csswg.org/css-color-4/conversions.js and
    /// utilities.js) run under node: sRGB -> D65 XYZ -> Bradford D50 -> Lab, and sRGB -> XYZ -> OKLab.
    #[test]
    fn srgb_to_lab_and_oklab_match_the_css_sample_code() {
        let cases = [
            (
                "#ff0000",
                [54.290541, 80.804928, 69.890965],
                [0.627955, 0.224863, 0.125846],
            ),
            (
                "#663399",
                [32.392716, 38.422994, -47.691126],
                [0.440272, 0.088177, -0.133864],
            ),
            (
                "#1e90ff",
                [58.36253, 0.888484, -64.779201],
                [0.652006, -0.054933, -0.18201],
            ),
            (
                "#ff8000",
                [67.816759, 45.488276, 74.840619],
                [0.731895, 0.111859, 0.148359],
            ),
            (
                "#00ff7f",
                [88.435905, -72.498883, 45.976601],
                [0.87493, -0.205813, 0.113971],
            ),
        ];
        for (hex, lab, oklab) in cases {
            let color = parse(hex).unwrap();
            assert_close(srgb_to_lab(color.rgb), lab, 1e-5, hex);
            assert_close(srgb_to_oklab(color.rgb), oklab, 1e-5, hex);
        }
        let lch = rectangular_to_polar(srgb_to_lab(parse("#663399").unwrap().rgb), 0.0015);
        assert_close(lch, [32.392716, 61.243529, 308.857121], 1e-5, "lch");
        let oklch = rectangular_to_polar(srgb_to_oklab(parse("#1e90ff").unwrap().rgb), 0.000004);
        assert_close(oklch, [0.652006, 0.190119, 253.205413], 1e-5, "oklch");
    }

    /// The Lab, LCH, OKLab and OKLCH examples of CSS Color 4 §§ 9.1-9.4, converted to sRGB with the spec's sample
    /// code under node.
    #[test]
    fn css_lab_examples_convert_to_srgb_like_the_sample_code() {
        let cases = [
            ("lab(29.2345% 39.3825 20.0664)", [125.1116, 35.3611, 40.5464]),
            ("lch(52.2345% 72.2 56.2)", [197.9244, 92.6644, 6.2597]),
            ("oklab(40.101% 0.1147 0.0453)", [125.0905, 35.3786, 40.579]),
            ("oklch(59.686% 0.15619 49.7694)", [197.8847, 92.6825, 6.4474]),
            ("oklch(0.7 0.4 150)", [-154.0082, 213.8568, -83.37]),
        ];
        for (text, expected) in cases {
            assert_close(rgb255(text), expected, 1e-3, text);
        }
        assert!(convert("oklch(0.7 0.4 150)").unwrap().out_of_gamut);
        assert!(!convert("lab(29.2345% 39.3825 20.0664)").unwrap().out_of_gamut);
    }

    /// Python 3 `colorsys.rgb_to_hls` / `rgb_to_hsv` (and the inverse for parsing) on the same 8-bit colors.
    #[test]
    fn hsl_and_hsv_match_python_colorsys() {
        let cases = [
            ("#663399", [270.0, 50.0, 40.0], [270.0, 66.666667, 60.0]),
            ("#1e90ff", [209.6, 100.0, 55.882353], [209.6, 88.235294, 100.0]),
            ("#ff8000", [30.117647, 100.0, 50.0], [30.117647, 100.0, 100.0]),
            ("#00ff7f", [149.882353, 100.0, 50.0], [149.882353, 100.0, 100.0]),
            ("#808080", [0.0, 0.0, 50.196078], [0.0, 0.0, 50.196078]),
        ];
        for (hex, hsl, hsv) in cases {
            let rgb = parse(hex).unwrap().rgb;
            assert_close(rgb_to_hsl(rgb), hsl, 1e-5, hex);
            assert_close(rgb_to_hsv(rgb), hsv, 1e-5, hex);
        }
        assert_close(rgb255("hsl(210, 60%, 40%)"), [40.8, 102.0, 163.2], 1e-9, "hsl");
        assert_close(rgb255("hsv(30 75% 90%)"), [229.5, 143.4375, 57.375], 1e-9, "hsv");
        assert_close(rgb255("hsb(30deg 75 90)"), [229.5, 143.4375, 57.375], 1e-9, "hsb");
    }

    /// `hwbToRgb` of CSS Color 4 § 8.1 and the naive CMYK functions of the sample code (utilities.js), under node.
    #[test]
    fn hwb_and_cmyk_match_the_css_sample_code() {
        assert_close(rgb255("hwb(120 20% 30%)"), [51.0, 178.5, 51.0], 1e-9, "hwb");
        assert_close(rgb255("hwb(0 60% 60%)"), [127.5, 127.5, 127.5], 1e-9, "hwb normalised");
        assert_close(
            rgb255("device-cmyk(0 0.81 0.81 0.3)"),
            [178.5, 33.915, 33.915],
            1e-9,
            "cmyk",
        );
        let cmyk = rgb_to_cmyk(parse("#663399").unwrap().rgb);
        for (actual, expected) in cmyk.iter().zip([0.333333, 0.666667, 0.0, 0.4]) {
            assert!((actual - expected).abs() < 1e-6, "{cmyk:?}");
        }
        assert_eq!(rgb_to_cmyk([0.0; 3]), [0.0, 0.0, 0.0, 1.0]);
    }

    /// WCAG 2 contrast: black on white is the maximum 21:1 (WCAG 2.2, "contrast ratio" note). The other ratios are the
    /// literal WCAG 2.2 formulas (relative luminance with 0.2126/0.7152/0.0722, (L1 + 0.05) / (L2 + 0.05)) evaluated
    /// in python3; #767676 on white is the commonly cited lightest gray that passes AA at 4.54:1.
    #[test]
    fn contrast_ratios_match_wcag() {
        let ratio = |a: &str, b: &str| contrast(a, b).unwrap();
        assert!((ratio("#000", "#fff").ratio - 21.0).abs() < 1e-9);
        assert_eq!(ratio("#000", "#fff").ratio_text, "21:1");
        assert!((ratio("#767676", "white").ratio - 4.542224959605253).abs() < 1e-9);
        let gray = ratio("#777777", "#ffffff");
        assert!((gray.ratio - 4.478089453577214).abs() < 1e-9);
        assert_eq!(gray.ratio_text, "4.47:1");
        assert!(!gray.aa_normal_text && gray.aa_large_text);
        assert!((ratio("#663399", "#ffff00").ratio - 7.827195779556198).abs() < 1e-9);
        assert!(ratio("#663399", "#ffff00").aaa_normal_text);
        assert!((ratio("rgb(0 0 0 / 50%)", "#fff").ratio - 3.976653024912438).abs() < 1e-9);
        assert!(contrast("nope", "#fff").is_err());
    }

    #[test]
    fn parses_css_syntaxes() {
        let red = Color {
            rgb: [1.0, 0.0, 0.0],
            alpha: 1.0,
        };
        for text in [
            "#f00",
            "#FF0000",
            "ff0000",
            "#ff0000ff",
            "red",
            " RED ",
            "rgb(255, 0, 0)",
            "rgb(255 0 0)",
            "rgb(100% 0% 0%)",
            "rgba(255,0,0,1)",
            "rgb(255 0 0 / 100%)",
            "hsl(0 100% 50%)",
            "hsl(360deg 100 50)",
            "hsl(1turn 100% 50%)",
            "hsla(0, 100%, 50%, 1)",
            "hwb(0 0% 0%)",
            "hsv(0 100% 100%)",
            "cmyk(0% 100% 100% 0%)",
        ] {
            assert_eq!(parse(text), Some(red), "{text}");
        }
        assert_eq!(parse("#ff000080").unwrap().alpha, 128.0 / 255.0);
        assert_eq!(parse("rgb(255 0 0 / 0.25)").unwrap().alpha, 0.25);
        assert_eq!(parse("rgba(255, 0, 0, 25%)").unwrap().alpha, 0.25);
        assert_eq!(parse("transparent").unwrap().alpha, 0.0);
        assert_close(rgb255("rgb(none 300 -5)"), [0.0, 255.0, 0.0], 1e-9, "clamped");
        assert_close(rgb255("hsl(3.14159265rad 100% 50%)"), [0.0, 255.0, 255.0], 1e-3, "rad");
        for invalid in [
            "",
            "#12",
            "#ggg",
            "rgb(1 2)",
            "rgb(1 2 3 4 5)",
            "rgb(1 2 3 / 4 5)",
            "foo(1 2 3)",
            "rgb(1 2 3",
            "hsl(10% 50% 50%)",
            "rgb(inf 0 0)",
            "notacolor",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn named_colors_come_from_the_css_table() {
        assert_eq!(NAMED_COLORS.len(), 148);
        assert!(NAMED_COLORS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(rgb255("rebeccapurple"), [102.0, 51.0, 153.0]);
        assert_eq!(rgb255("lightgoldenrodyellow"), [250.0, 250.0, 210.0]);
        assert_eq!(convert("#663399").unwrap().name.as_deref(), Some("rebeccapurple"));
        assert_eq!(convert("#663398").unwrap().name, None);
        assert_eq!(convert("transparent").unwrap().name.as_deref(), Some("transparent"));
    }

    /// Expected strings are the node outputs of the CSS sample code (see above) for #ff8000, rounded.
    #[test]
    fn formats_every_syntax() {
        let response = convert("rgb(255 128 0 / 50%)").unwrap();
        assert_eq!(response.hex, "#ff8000");
        assert_eq!(response.hexa, "#ff800080");
        assert_eq!(response.rgb, "rgb(255 128 0 / 0.5)");
        assert_eq!(response.rgba, "rgba(255, 128, 0, 0.5)");
        assert_eq!(response.hsl, "hsl(30.12 100% 50% / 0.5)");
        assert_eq!(response.hsla, "hsla(30.12, 100%, 50%, 0.5)");
        assert_eq!(response.hsv, "hsv(30.12 100% 100% / 0.5)");
        assert_eq!(response.hwb, "hwb(30.12 0% 0% / 0.5)");
        assert_eq!(response.cmyk, "device-cmyk(0% 49.8% 100% 0% / 0.5)");
        assert_eq!(response.lab, "lab(67.82 45.49 74.84 / 0.5)");
        assert_eq!(response.lch, "lch(67.82 87.58 58.71 / 0.5)");
        assert_eq!(response.oklab, "oklab(0.7319 0.1119 0.1484 / 0.5)");
        assert_eq!(response.oklch, "oklch(0.7319 0.1858 52.98 / 0.5)");

        let white = convert("white").unwrap();
        assert_eq!(white.hsl, "hsl(0 0% 100%)");
        assert_eq!(white.lab, "lab(100 0 0)");
        assert_eq!(white.lch, "lch(100 0 0)");
        assert_eq!(white.oklch, "oklch(1 0 0)");
        assert_eq!(white.name.as_deref(), Some("white"));
    }

    #[test]
    fn every_output_parses_back_to_the_same_color() {
        let source = convert("#3a7bd5").unwrap();
        for text in [
            &source.hex,
            &source.rgb,
            &source.rgba,
            &source.hsl,
            &source.hsla,
            &source.hsv,
            &source.hwb,
            &source.cmyk,
            &source.lab,
            &source.lch,
            &source.oklab,
            &source.oklch,
        ] {
            assert_eq!(convert(text).unwrap().hex, "#3a7bd5", "{text}");
        }
    }

    #[test]
    fn invalid_input_reports_the_key() {
        let error = invoke("convert", serde_json::json!({"input": "blurple"})).unwrap_err();
        assert_eq!(error.to_string(), "InvalidColor");
    }
}
