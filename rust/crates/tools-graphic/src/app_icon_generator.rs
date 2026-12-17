use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{BinaryInput, Icon, ToolEntry, ToolError, ToolInfo, ToolResult, call, data_types, unknown_operation};
use image::RgbaImage;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::codec::{self, ImageFileFormat, SvgSize};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "AppIconGenerator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F134}'),
        strings: "AppIconGenerator",
        accepted_data_types: &[data_types::IMAGE, data_types::STATIC_IMAGE_FILE],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "preview" => call(payload, |r: PreviewRequest| preview(&r)),
        "generate" => call(payload, |r: GenerateRequest| generate(&r)),
        _ => unknown_operation(op),
    }
}

const MASTER_SIZE: u32 = 1024;
const MAX_PADDING: u32 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    #[value(name = "web")]
    Web,
    #[value(name = "android")]
    Android,
    #[value(name = "ios")]
    Ios,
    #[value(name = "windows")]
    Windows,
    #[value(name = "macos")]
    Macos,
}

const ALL_PLATFORMS: [Platform; 5] = [
    Platform::Web,
    Platform::Android,
    Platform::Ios,
    Platform::Windows,
    Platform::Macos,
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconOptions {
    #[serde(default = "all_platforms")]
    pub platforms: Vec<Platform>,
    /// `#RRGGBB` or `#RGB`, painted behind the icons that must be opaque (iOS, apple-touch-icon).
    #[serde(default = "white")]
    pub background: String,
    /// Transparent margin around the artwork, in percent of the icon side on each edge.
    #[serde(default)]
    pub padding: u32,
}

impl Default for IconOptions {
    fn default() -> Self {
        IconOptions {
            platforms: all_platforms(),
            background: white(),
            padding: 0,
        }
    }
}

fn all_platforms() -> Vec<Platform> {
    ALL_PLATFORMS.to_vec()
}

fn white() -> String {
    "#FFFFFF".into()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    pub input: BinaryInput,
    #[serde(flatten)]
    pub options: IconOptions,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResponse {
    /// The 256x256 PNG every icon is scaled from, with padding applied.
    pub preview: String,
    pub files: Vec<PlannedFile>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFile {
    pub path: String,
    /// Pixel sizes in the file: one for a PNG, several for ICO and ICNS, none for text files.
    pub sizes: Vec<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateRequest {
    pub input: BinaryInput,
    #[serde(flatten)]
    pub options: IconOptions,
    /// A directory to write the icon folders into, or the zip file to create when `zip` is set.
    pub output_path: String,
    #[serde(default)]
    pub zip: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResponse {
    pub written: Vec<String>,
}

pub struct GeneratedFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

pub fn preview(request: &PreviewRequest) -> ToolResult<PreviewResponse> {
    let master = master_image(&request.input, &request.options)?;
    let small = codec::resize(&master, 256, 256, FilterType::Lanczos3);
    let png = codec::encode(&small, ImageFileFormat::Png).map_err(ToolError::Failed)?;
    Ok(PreviewResponse {
        preview: STANDARD.encode(png),
        files: plan(&request.options.platforms),
    })
}

pub fn generate(request: &GenerateRequest) -> ToolResult<GenerateResponse> {
    let master = master_image(&request.input, &request.options)?;
    let files = render(&master, &request.options)?;
    let written = if request.zip {
        write_zip(Path::new(&request.output_path), &files)?;
        vec![request.output_path.clone()]
    } else {
        write_folder(Path::new(&request.output_path), &files)?
    };
    Ok(GenerateResponse { written })
}

fn master_image(input: &BinaryInput, options: &IconOptions) -> ToolResult<RgbaImage> {
    if options.padding > MAX_PADDING {
        return Err(ToolError::Failed("InvalidPadding".into()));
    }
    let path_hint = match input {
        BinaryInput::Path { path } => Some(Path::new(path)),
        BinaryInput::Base64 { .. } => None,
    };
    let source = decode_for_icons(&input.read()?, path_hint).map_err(ToolError::Failed)?;
    Ok(square_master(&source, options.padding))
}

fn decode_for_icons(bytes: &[u8], path_hint: Option<&Path>) -> Result<RgbaImage, String> {
    codec::decode_with_svg_size(bytes, path_hint, SvgSize::longest_side(MASTER_SIZE))
}

fn square_master(source: &RgbaImage, padding: u32) -> RgbaImage {
    let inner = MASTER_SIZE - 2 * (MASTER_SIZE * padding / 100);
    let artwork = codec::fit_square(source, inner);
    if inner == MASTER_SIZE {
        return artwork;
    }
    let mut canvas = RgbaImage::new(MASTER_SIZE, MASTER_SIZE);
    let offset = ((MASTER_SIZE - inner) / 2) as i64;
    image::imageops::overlay(&mut canvas, &artwork, offset, offset);
    canvas
}

fn parse_background(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    match digits.as_slice() {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [r1, r0, g1, g0, b1, b0] => Some([r1 * 16 + r0, g1 * 16 + g0, b1 * 16 + b0]),
        _ => None,
    }
}

const WEB_PNGS: [(&str, u32); 4] = [
    ("web/favicon-16x16.png", 16),
    ("web/favicon-32x32.png", 32),
    ("web/icon-192.png", 192),
    ("web/icon-512.png", 512),
];
const FAVICON_SIZES: [u32; 3] = [16, 32, 48];
const APPLE_TOUCH_ICON_SIZE: u32 = 180;
const ANDROID_MIPMAPS: [(&str, u32); 5] = [
    ("mdpi", 48),
    ("hdpi", 72),
    ("xhdpi", 96),
    ("xxhdpi", 144),
    ("xxxhdpi", 192),
];
const PLAY_STORE_SIZE: u32 = 512;
const WINDOWS_ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
const IOS_SET: &str = "ios/AppIcon.appiconset";

/// The AppIcon slots of Xcode's iOS app icon set (before the single-size format of Xcode 14): idiom, point size
/// and scale.
const IOS_ICONS: [(&str, &str, u32); 18] = [
    ("iphone", "20", 2),
    ("iphone", "20", 3),
    ("iphone", "29", 2),
    ("iphone", "29", 3),
    ("iphone", "40", 2),
    ("iphone", "40", 3),
    ("iphone", "60", 2),
    ("iphone", "60", 3),
    ("ipad", "20", 1),
    ("ipad", "20", 2),
    ("ipad", "29", 1),
    ("ipad", "29", 2),
    ("ipad", "40", 1),
    ("ipad", "40", 2),
    ("ipad", "76", 1),
    ("ipad", "76", 2),
    ("ipad", "83.5", 2),
    ("ios-marketing", "1024", 1),
];

/// The image types `iconutil -c icns` writes for a full `.iconset`, with their pixel sizes. The icns crate names
/// `ic05` "16x16 at 2x"; iconutil stores the 32x32 icon in it.
const ICNS_TYPES: [(icns::IconType, u32); 10] = [
    (icns::IconType::RGBA32_16x16_ARGB, 16),
    (icns::IconType::RGBA32_16x16_2x, 32),
    (icns::IconType::RGBA32_16x16_2x_ARGB, 32),
    (icns::IconType::RGBA32_32x32_2x, 64),
    (icns::IconType::RGBA32_128x128, 128),
    (icns::IconType::RGBA32_128x128_2x, 256),
    (icns::IconType::RGBA32_256x256, 256),
    (icns::IconType::RGBA32_256x256_2x, 512),
    (icns::IconType::RGBA32_512x512, 512),
    (icns::IconType::RGBA32_512x512_2x, 1024),
];

fn ios_pixels(points: &str, scale: u32) -> u32 {
    (points.parse::<f64>().unwrap_or_default() * scale as f64).round() as u32
}

fn ios_file_name(points: &str, scale: u32) -> String {
    format!("Icon-{points}@{scale}x.png")
}

fn unique_ios_files() -> Vec<(String, u32)> {
    let mut files: Vec<(String, u32)> = Vec::new();
    for (_, points, scale) in IOS_ICONS {
        let name = ios_file_name(points, scale);
        if !files.iter().any(|(existing, _)| *existing == name) {
            files.push((name, ios_pixels(points, scale)));
        }
    }
    files
}

fn selected(platforms: &[Platform]) -> impl Iterator<Item = Platform> + '_ {
    ALL_PLATFORMS
        .into_iter()
        .filter(|platform| platforms.contains(platform))
}

pub fn plan(platforms: &[Platform]) -> Vec<PlannedFile> {
    let file = |path: String, sizes: Vec<u32>| PlannedFile { path, sizes };
    let mut files = Vec::new();
    for platform in selected(platforms) {
        match platform {
            Platform::Web => {
                files.push(file("web/favicon.ico".into(), FAVICON_SIZES.to_vec()));
                files.extend(WEB_PNGS.iter().map(|(path, size)| file((*path).into(), vec![*size])));
                files.push(file("web/apple-touch-icon.png".into(), vec![APPLE_TOUCH_ICON_SIZE]));
                files.push(file("web/site.webmanifest".into(), vec![]));
                files.push(file("web/head.html".into(), vec![]));
            }
            Platform::Android => {
                files.extend(
                    ANDROID_MIPMAPS
                        .iter()
                        .map(|(density, size)| file(format!("android/mipmap-{density}/ic_launcher.png"), vec![*size])),
                );
                files.push(file("android/playstore-icon.png".into(), vec![PLAY_STORE_SIZE]));
            }
            Platform::Ios => {
                files.extend(
                    unique_ios_files()
                        .into_iter()
                        .map(|(name, size)| file(format!("{IOS_SET}/{name}"), vec![size])),
                );
                files.push(file(format!("{IOS_SET}/Contents.json"), vec![]));
            }
            Platform::Windows => files.push(file("windows/app.ico".into(), WINDOWS_ICO_SIZES.to_vec())),
            Platform::Macos => files.push(file(
                "macos/AppIcon.icns".into(),
                ICNS_TYPES.iter().map(|(_, size)| *size).collect(),
            )),
        }
    }
    files
}

struct Renderer {
    mipmaps: codec::Mipmaps,
    background: [u8; 3],
}

impl Renderer {
    fn icon(&self, size: u32) -> RgbaImage {
        self.mipmaps.get(size)
    }

    fn png(&self, size: u32) -> ToolResult<Vec<u8>> {
        codec::encode(&self.icon(size), ImageFileFormat::Png).map_err(ToolError::Failed)
    }

    fn opaque_png(&self, size: u32) -> ToolResult<Vec<u8>> {
        codec::encode(&codec::flatten(&self.icon(size), self.background), ImageFileFormat::Png)
            .map_err(ToolError::Failed)
    }

    fn ico(&self, sizes: &[u32]) -> ToolResult<Vec<u8>> {
        let frames: Vec<_> = sizes.iter().map(|&size| self.icon(size)).collect();
        codec::encode_ico(&frames).map_err(ToolError::Failed)
    }

    fn icns(&self) -> ToolResult<Vec<u8>> {
        let mut family = icns::IconFamily::new();
        for (icon_type, size) in ICNS_TYPES {
            let image = icns::Image::from_data(icns::PixelFormat::RGBA, size, size, self.icon(size).into_raw())
                .map_err(|e| ToolError::Failed(e.to_string()))?;
            family
                .add_icon_with_type(&image, icon_type)
                .map_err(|e| ToolError::Failed(e.to_string()))?;
        }
        let mut bytes = Vec::new();
        family.write(&mut bytes).map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(bytes)
    }
}

pub fn render(master: &RgbaImage, options: &IconOptions) -> ToolResult<Vec<GeneratedFile>> {
    let background =
        parse_background(&options.background).ok_or_else(|| ToolError::Failed("InvalidBackground".into()))?;
    let renderer = Renderer {
        mipmaps: codec::Mipmaps::new(master),
        background,
    };
    let mut files = Vec::new();
    let mut add = |path: String, bytes: Vec<u8>| files.push(GeneratedFile { path, bytes });
    for platform in selected(&options.platforms) {
        match platform {
            Platform::Web => {
                add("web/favicon.ico".into(), renderer.ico(&FAVICON_SIZES)?);
                for (path, size) in WEB_PNGS {
                    add(path.into(), renderer.png(size)?);
                }
                add(
                    "web/apple-touch-icon.png".into(),
                    renderer.opaque_png(APPLE_TOUCH_ICON_SIZE)?,
                );
                add("web/site.webmanifest".into(), web_manifest().into_bytes());
                add("web/head.html".into(), HEAD_HTML.as_bytes().to_vec());
            }
            Platform::Android => {
                for (density, size) in ANDROID_MIPMAPS {
                    add(format!("android/mipmap-{density}/ic_launcher.png"), renderer.png(size)?);
                }
                add("android/playstore-icon.png".into(), renderer.png(PLAY_STORE_SIZE)?);
            }
            Platform::Ios => {
                for (name, size) in unique_ios_files() {
                    add(format!("{IOS_SET}/{name}"), renderer.opaque_png(size)?);
                }
                add(format!("{IOS_SET}/Contents.json"), ios_contents_json().into_bytes());
            }
            Platform::Windows => add("windows/app.ico".into(), renderer.ico(&WINDOWS_ICO_SIZES)?),
            Platform::Macos => add("macos/AppIcon.icns".into(), renderer.icns()?),
        }
    }
    Ok(files)
}

const HEAD_HTML: &str = r#"<link rel="icon" href="/favicon.ico" sizes="16x16 32x32 48x48">
<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32x32.png">
<link rel="icon" type="image/png" sizes="16x16" href="/favicon-16x16.png">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
"#;

fn web_manifest() -> String {
    let icons: Vec<Value> = [192, 512]
        .iter()
        .map(|size| json!({"src": format!("/icon-{size}.png"), "sizes": format!("{size}x{size}"), "type": "image/png"}))
        .collect();
    serde_json::to_string_pretty(&json!({ "icons": icons })).unwrap_or_default() + "\n"
}

fn ios_contents_json() -> String {
    let images: Vec<Value> = IOS_ICONS
        .iter()
        .map(|(idiom, points, scale)| {
            json!({
                "size": format!("{points}x{points}"),
                "idiom": idiom,
                "filename": ios_file_name(points, *scale),
                "scale": format!("{scale}x"),
            })
        })
        .collect();
    let contents = json!({ "images": images, "info": { "version": 1, "author": "xcode" } });
    serde_json::to_string_pretty(&contents).unwrap_or_default() + "\n"
}

fn write_folder(directory: &Path, files: &[GeneratedFile]) -> ToolResult<Vec<String>> {
    files
        .iter()
        .map(|file| {
            let path = directory.join(&file.path);
            let failed = |e: std::io::Error| ToolError::Failed(format!("{}: {e}", path.display()));
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(failed)?;
            }
            std::fs::write(&path, &file.bytes).map_err(failed)?;
            Ok(path.to_string_lossy().into_owned())
        })
        .collect()
}

pub fn zip_bytes(files: &[GeneratedFile]) -> ToolResult<Vec<u8>> {
    let failed = |e: zip::result::ZipError| ToolError::Failed(e.to_string());
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for file in files {
        writer.start_file(file.path.as_str(), options).map_err(failed)?;
        writer
            .write_all(&file.bytes)
            .map_err(|e| ToolError::Failed(e.to_string()))?;
    }
    Ok(writer.finish().map_err(failed)?.into_inner())
}

fn write_zip(path: &Path, files: &[GeneratedFile]) -> ToolResult<()> {
    let bytes = zip_bytes(files)?;
    std::fs::write(path, bytes).map_err(|e| ToolError::Failed(format!("{}: {e}", path.display())))
}

/// Generate app icons for web, Android, iOS, Windows and macOS from one image or SVG; prints the written paths.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Absolute path of the source image (BMP, ICO, JPEG, PBM, PNG, SVG, TGA, TIFF, WebP); square, 1024x1024 or
    /// larger, works best.
    #[arg(short, long, required = true)]
    input: PathBuf,
    /// Absolute path of the directory to write the icon folders into, or of the .zip file to create with --zip.
    #[arg(short, long, required = true)]
    output: PathBuf,
    /// Write one zip archive at --output instead of folders.
    #[arg(long = "zip", action = clap::ArgAction::SetTrue)]
    zip: bool,
    /// Platforms to generate icons for; repeat the option for several. Defaults to all of them.
    #[arg(short, long = "platform", value_enum, ignore_case = true)]
    platform: Vec<Platform>,
    /// Background color (#RRGGBB) for the icons that must be opaque: iOS and apple-touch-icon.
    #[arg(short, long = "background", default_value = "#FFFFFF", value_parser = parse_background_arg)]
    background: String,
    /// Transparent margin around the artwork on each edge, in percent of the icon side (0 to 40).
    #[arg(long = "padding", default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..=MAX_PADDING as i64))]
    padding: u32,
}

fn parse_background_arg(text: &str) -> Result<String, String> {
    parse_background(text)
        .map(|_| text.to_owned())
        .ok_or_else(|| "expected a color like #1E90FF".to_owned())
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    match run_args(&args) {
        Ok(written) => {
            for path in written {
                println!("{path}");
            }
            Ok(0)
        }
        Err(error) => {
            eprintln!("{error:#}");
            Ok(-1)
        }
    }
}

fn run_args(args: &Args) -> anyhow::Result<Vec<String>> {
    let bytes = std::fs::read(&args.input).with_context(|| format!("cannot read '{}'", args.input.display()))?;
    let source = decode_for_icons(&bytes, Some(&args.input)).map_err(anyhow::Error::msg)?;
    let options = IconOptions {
        platforms: if args.platform.is_empty() {
            all_platforms()
        } else {
            args.platform.clone()
        },
        background: args.background.clone(),
        padding: args.padding,
    };
    let master = square_master(&source, options.padding);
    let files = render(&master, &options).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    if args.zip {
        write_zip(&args.output, &files).map_err(|e| anyhow::anyhow!(e.to_string()))?;
        Ok(vec![args.output.to_string_lossy().into_owned()])
    } else {
        write_folder(&args.output, &files).map_err(|e| anyhow::anyhow!(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use image::Rgba;

    use super::*;

    fn master() -> RgbaImage {
        let source = RgbaImage::from_fn(64, 64, |x, _| {
            if x < 32 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        square_master(&source, 0)
    }

    fn generated(platforms: &[Platform]) -> Vec<GeneratedFile> {
        let options = IconOptions {
            platforms: platforms.to_vec(),
            background: "#0000FF".into(),
            padding: 0,
        };
        render(&master(), &options).unwrap()
    }

    fn file<'a>(files: &'a [GeneratedFile], path: &str) -> &'a [u8] {
        &files.iter().find(|file| file.path == path).unwrap().bytes
    }

    #[test]
    fn generated_files_match_the_plan() {
        let files = generated(&ALL_PLATFORMS);
        let planned: Vec<_> = plan(&ALL_PLATFORMS).into_iter().map(|file| file.path).collect();
        let written: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
        assert_eq!(written, planned);
        for planned in plan(&ALL_PLATFORMS) {
            if let [size] = planned.sizes[..] {
                let image = codec::decode(file(&files, &planned.path), None).unwrap();
                assert_eq!(image.dimensions(), (size, size), "{}", planned.path);
            }
        }
    }

    #[test]
    fn opaque_slots_are_flattened_onto_the_background() {
        let files = generated(&[Platform::Web, Platform::Ios]);
        for path in ["web/apple-touch-icon.png", "ios/AppIcon.appiconset/Icon-1024@1x.png"] {
            let image = codec::decode(file(&files, path), None).unwrap();
            let right = image.get_pixel(image.width() - 1, image.height() / 2);
            assert_eq!(right, &Rgba([0, 0, 255, 255]), "{path}");
        }
        let android = generated(&[Platform::Android]);
        let image = codec::decode(file(&android, "android/playstore-icon.png"), None).unwrap();
        assert_eq!(image.get_pixel(511, 256)[3], 0);
    }

    /// Microsoft's ICONDIR layout (see `codec`); Pillow 11.3 reported the same sizes for these files.
    #[test]
    fn icos_hold_the_platform_sizes() {
        let files = generated(&[Platform::Web, Platform::Windows]);
        let sizes = |bytes: &[u8]| {
            let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
            (0..count)
                .map(|i| match bytes[6 + 16 * i] {
                    0 => 256,
                    side => side as u32,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(sizes(file(&files, "web/favicon.ico")), FAVICON_SIZES);
        assert_eq!(sizes(file(&files, "windows/app.ico")), WINDOWS_ICO_SIZES);
    }

    /// Oracle: Apple's `iconutil` (macOS 27). `iconutil -c icns` on a full ten-file `.iconset` writes the image types
    /// ic04 ic05 ic07 ic08 ic09 ic10 ic11 ic12 ic13 ic14 (plus an `info` entry), and `iconutil -c iconset` on this
    /// output extracts all ten files, icon_16x16.png through icon_512x512@2x.png.
    #[test]
    fn icns_has_the_iconutil_image_types() {
        let files = generated(&[Platform::Macos]);
        let bytes = file(&files, "macos/AppIcon.icns");
        assert_eq!(&bytes[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize,
            bytes.len()
        );
        let mut types = Vec::new();
        let mut offset = 8;
        while offset < bytes.len() {
            types.push(String::from_utf8_lossy(&bytes[offset..offset + 4]).into_owned());
            offset += u32::from_be_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        }
        assert_eq!(
            types,
            [
                "ic04", "ic11", "ic05", "ic12", "ic07", "ic13", "ic08", "ic14", "ic09", "ic10"
            ]
        );
        let family = icns::IconFamily::read(Cursor::new(bytes)).unwrap();
        let largest = family.get_icon_with_type(icns::IconType::RGBA32_512x512_2x).unwrap();
        assert_eq!((largest.width(), largest.height()), (1024, 1024));
    }

    #[test]
    fn ios_contents_json_lists_every_slot() {
        let files = generated(&[Platform::Ios]);
        let contents: Value = serde_json::from_slice(file(&files, "ios/AppIcon.appiconset/Contents.json")).unwrap();
        let images = contents["images"].as_array().unwrap();
        assert_eq!(images.len(), 18);
        assert_eq!(
            images[16],
            json!({"size": "83.5x83.5", "idiom": "ipad", "filename": "Icon-83.5@2x.png", "scale": "2x"})
        );
        for image in images {
            let name = image["filename"].as_str().unwrap();
            assert!(files.iter().any(|f| f.path.ends_with(&format!("/{name}"))), "{name}");
        }
        let big = codec::decode(file(&files, "ios/AppIcon.appiconset/Icon-83.5@2x.png"), None).unwrap();
        assert_eq!(big.dimensions(), (167, 167));
    }

    #[test]
    fn web_manifest_lists_the_pwa_icons() {
        let manifest: Value = serde_json::from_str(&web_manifest()).unwrap();
        assert_eq!(
            manifest["icons"][1],
            json!({"src": "/icon-512.png", "sizes": "512x512", "type": "image/png"})
        );
    }

    /// Read back with the `zip` crate here; Python's `zipfile.testzip()` found no bad entries in the same output.
    #[test]
    fn zip_contains_every_file() {
        let files = generated(&[Platform::Web, Platform::Android]);
        let bytes = zip_bytes(&files).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), files.len());
        let mut entry = archive.by_name("android/mipmap-xxxhdpi/ic_launcher.png").unwrap();
        assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        assert_eq!(content, file(&files, "android/mipmap-xxxhdpi/ic_launcher.png"));
    }

    #[test]
    fn padding_and_aspect_are_applied_to_the_master() {
        let wide = RgbaImage::from_pixel(200, 100, Rgba([0, 255, 0, 255]));
        let master = square_master(&wide, 10);
        assert_eq!(master.dimensions(), (1024, 1024));
        assert_eq!(master.get_pixel(512, 512), &Rgba([0, 255, 0, 255]));
        assert_eq!(master.get_pixel(50, 512)[3], 0, "padding");
        assert_eq!(master.get_pixel(512, 300)[3], 0, "letterbox");
    }

    #[test]
    fn invalid_options_report_keys() {
        let base64 = STANDARD.encode(codec::encode(&master(), ImageFileFormat::Png).unwrap());
        let error = invoke("preview", json!({"input": {"base64": base64}, "padding": 41})).unwrap_err();
        assert_eq!(error.to_string(), "InvalidPadding");
        let error = invoke(
            "generate",
            json!({"input": {"base64": base64}, "background": "blue", "outputPath": "/nonexistent"}),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "InvalidBackground");
        assert_eq!(parse_background("#1e90ff"), Some([0x1E, 0x90, 0xFF]));
        assert_eq!(parse_background("abc"), Some([0xAA, 0xBB, 0xCC]));
    }

    #[test]
    fn generate_writes_folders() {
        let directory = std::env::temp_dir().join(format!("devtoys-appicon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        let base64 = STANDARD.encode(codec::encode(&master(), ImageFileFormat::Png).unwrap());
        let response = invoke(
            "generate",
            json!({"input": {"base64": base64}, "platforms": ["android"], "outputPath": directory.to_string_lossy()}),
        )
        .unwrap();
        assert_eq!(response["written"].as_array().unwrap().len(), 6);
        assert!(directory.join("android/mipmap-mdpi/ic_launcher.png").is_file());
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
