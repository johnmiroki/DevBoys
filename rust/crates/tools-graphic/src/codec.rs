use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding};
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, ImageFormat, ImageReader, Rgba, Rgba32FImage, RgbaImage};
use resvg::usvg::{self, FontdbResolver, ImageHrefResolver};
use serde::{Deserialize, Serialize};

/// The extensions of DevToys' `StaticImageFile` data type.
pub const SUPPORTED_FILE_TYPES: &[&str] = &[".bmp", ".jpeg", ".jpg", ".pbm", ".png", ".tiff", ".tga", ".webp"];

/// What the graphic tools of this crate read: the `StaticImageFile` types plus SVG and ICO.
pub const INPUT_FILE_TYPES: &[&str] = &[
    ".bmp", ".ico", ".jpeg", ".jpg", ".pbm", ".png", ".svg", ".svgz", ".tga", ".tiff", ".webp",
];

/// The sizes Windows picks from in a multi-size icon.
pub const ICO_STANDARD_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// Upper bound for a rasterized SVG or a resized image side, so a typo cannot allocate gigabytes.
pub const MAX_DIMENSION: u32 = 16384;

const ICO_MAX_SIZE: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum ImageFileFormat {
    #[value(name = "bmp")]
    Bmp,
    #[value(name = "ico")]
    Ico,
    #[value(name = "jpeg")]
    Jpeg,
    #[value(name = "pbm")]
    Pbm,
    #[default]
    #[value(name = "png")]
    Png,
    #[value(name = "tga")]
    Tga,
    #[value(name = "tiff")]
    Tiff,
    #[value(name = "webp")]
    Webp,
}

impl ImageFileFormat {
    /// The original names converted files after the lowercase format name, so JPEG becomes `.jpeg`.
    pub fn extension(self) -> &'static str {
        match self {
            ImageFileFormat::Bmp => "bmp",
            ImageFileFormat::Ico => "ico",
            ImageFileFormat::Jpeg => "jpeg",
            ImageFileFormat::Pbm => "pbm",
            ImageFileFormat::Png => "png",
            ImageFileFormat::Tga => "tga",
            ImageFileFormat::Tiff => "tiff",
            ImageFileFormat::Webp => "webp",
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "bmp" => Some(ImageFileFormat::Bmp),
            "ico" => Some(ImageFileFormat::Ico),
            "jpeg" | "jpg" => Some(ImageFileFormat::Jpeg),
            "pbm" => Some(ImageFileFormat::Pbm),
            "png" => Some(ImageFileFormat::Png),
            "tga" => Some(ImageFileFormat::Tga),
            "tiff" => Some(ImageFileFormat::Tiff),
            "webp" => Some(ImageFileFormat::Webp),
            _ => None,
        }
    }
}

pub fn is_input_file(path: &Path) -> bool {
    has_extension_in(path, INPUT_FILE_TYPES)
}

fn has_extension_in(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.iter().any(|s| s[1..].eq_ignore_ascii_case(e)))
}

/// The pixel size an SVG is rasterized at. With one side given the other follows the SVG's aspect ratio; with
/// neither, the SVG's own size is used, or `longest_side` for its longer side when set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgSize {
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(skip)]
    pub longest_side: Option<u32>,
}

impl SvgSize {
    pub fn longest_side(side: u32) -> Self {
        SvgSize {
            longest_side: Some(side),
            ..SvgSize::default()
        }
    }
}

/// Detects the format from the content. TGA has no signature, so it falls back to the file extension, then to TGA.
pub fn decode(bytes: &[u8], path_hint: Option<&Path>) -> Result<RgbaImage, String> {
    decode_with_svg_size(bytes, path_hint, SvgSize::default())
}

pub fn decode_with_svg_size(bytes: &[u8], path_hint: Option<&Path>, svg_size: SvgSize) -> Result<RgbaImage, String> {
    if is_svg(bytes, path_hint) {
        return rasterize_svg(bytes, path_hint.and_then(Path::parent), svg_size);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if reader.format().is_none() {
        let format = path_hint
            .and_then(|path| ImageFormat::from_path(path).ok())
            .unwrap_or(ImageFormat::Tga);
        reader.set_format(format);
    }
    reader.decode().map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

pub fn is_svg(bytes: &[u8], path_hint: Option<&Path>) -> bool {
    if path_hint.is_some_and(|path| has_extension_in(path, &[".svg", ".svgz"])) {
        return true;
    }
    if bytes.starts_with(&[0x1F, 0x8B]) {
        return false;
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let head = head.trim_start_matches('\u{FEFF}').trim_start();
    head.starts_with('<') && head.contains("<svg")
}

static SYSTEM_FONTS: LazyLock<FontdbResolver> = LazyLock::new(FontdbResolver::system);

/// `href`s with a URL scheme (`http:`, `https:`, `file:`...) are dropped before usvg's local file resolver sees
/// them; data URLs go to usvg's data resolver. usvg has no network code, so this only makes the rule explicit.
fn local_only_href_resolver() -> ImageHrefResolver<'static> {
    let local = ImageHrefResolver::default_string_resolver();
    ImageHrefResolver {
        resolve_data: ImageHrefResolver::default_data_resolver(),
        resolve_string: Box::new(move |href, options, resolvers| {
            if has_url_scheme(href) {
                None
            } else {
                local(href, options, resolvers)
            }
        }),
    }
}

fn has_url_scheme(href: &str) -> bool {
    href.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

pub fn rasterize_svg(bytes: &[u8], resources_dir: Option<&Path>, size: SvgSize) -> Result<RgbaImage, String> {
    let options = usvg::Options {
        resources_dir: resources_dir.map(Path::to_path_buf),
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        image_href: local_only_href_resolver(),
        font: &*SYSTEM_FONTS,
    };
    let tree = usvg::Tree::from_data(bytes, &options, &resolvers).map_err(|e| e.to_string())?;
    let natural = tree.size();
    let (natural_width, natural_height) = (natural.width() as f64, natural.height() as f64);
    let (width, height) = match (size.width.filter(|&w| w > 0), size.height.filter(|&h| h > 0)) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, (w as f64 * natural_height / natural_width).round().max(1.0) as u32),
        (None, Some(h)) => ((h as f64 * natural_width / natural_height).round().max(1.0) as u32, h),
        (None, None) => match size.longest_side {
            Some(side) if natural_width >= natural_height => (
                side,
                (side as f64 * natural_height / natural_width).round().max(1.0) as u32,
            ),
            Some(side) => (
                (side as f64 * natural_width / natural_height).round().max(1.0) as u32,
                side,
            ),
            None => (natural_width.ceil() as u32, natural_height.ceil() as u32),
        },
    };
    check_dimensions(width, height)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).ok_or("invalid SVG size")?;
    let transform = resvg::tiny_skia::Transform::from_scale(
        (width as f64 / natural_width) as f32,
        (height as f64 / natural_height) as f32,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    RgbaImage::from_raw(width, height, pixmap.take_demultiplied()).ok_or_else(|| "invalid SVG size".to_owned())
}

pub fn check_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(format!(
            "image size {width}x{height} is outside 1..={MAX_DIMENSION} pixels"
        ));
    }
    Ok(())
}

/// Resizes with premultiplied alpha, so fully transparent pixels do not bleed their (often black) color into the
/// edges of what remains visible.
pub fn resize(image: &RgbaImage, width: u32, height: u32, filter: FilterType) -> RgbaImage {
    if image.dimensions() == (width, height) {
        return image.clone();
    }
    demultiply(&image::imageops::resize(&premultiply(image), width, height, filter))
}

fn premultiply(image: &RgbaImage) -> Rgba32FImage {
    Rgba32FImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0.map(|c| c as f32 / 255.0);
        Rgba([r * a, g * a, b * a, a])
    })
}

fn demultiply(image: &Rgba32FImage) -> RgbaImage {
    RgbaImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0;
        let a = a.clamp(0.0, 1.0);
        let channel = |c: f32| if a > 0.0 { to_u8(c / a) } else { 0 };
        Rgba([channel(r), channel(g), channel(b), to_u8(a)])
    })
}

/// Square downscales of one square image through a chain of halvings: each size is resampled with Lanczos3 from
/// the smallest level at least twice as large, which looks the same as resampling the original and costs far less.
pub struct Mipmaps {
    levels: Vec<Rgba32FImage>,
}

impl Mipmaps {
    pub fn new(square: &RgbaImage) -> Self {
        let mut levels = vec![premultiply(square)];
        while let Some(last) = levels.last().filter(|level| level.width() >= 64) {
            let half = (last.width() / 2, last.height() / 2);
            let next = image::imageops::resize(last, half.0, half.1, FilterType::Lanczos3);
            levels.push(next);
        }
        Mipmaps { levels }
    }

    pub fn get(&self, size: u32) -> RgbaImage {
        let source = self
            .levels
            .iter()
            .rev()
            .find(|level| level.width() >= size.saturating_mul(2))
            .unwrap_or(&self.levels[0]);
        if source.width() == size {
            return demultiply(source);
        }
        demultiply(&image::imageops::resize(source, size, size, FilterType::Lanczos3))
    }
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Scales the image to fit a `size`x`size` square and centers it on a transparent canvas.
pub fn fit_square(image: &RgbaImage, size: u32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let scale = size as f64 / width.max(height) as f64;
    let fitted_width = ((width as f64 * scale).round() as u32).clamp(1, size);
    let fitted_height = ((height as f64 * scale).round() as u32).clamp(1, size);
    let fitted = resize(image, fitted_width, fitted_height, FilterType::Lanczos3);
    if fitted_width == size && fitted_height == size {
        return fitted;
    }
    let mut canvas = RgbaImage::new(size, size);
    image::imageops::overlay(
        &mut canvas,
        &fitted,
        ((size - fitted_width) / 2) as i64,
        ((size - fitted_height) / 2) as i64,
    );
    canvas
}

/// Composites the image over an opaque color, for icon slots that must not be transparent.
pub fn flatten(image: &RgbaImage, background: [u8; 3]) -> RgbaImage {
    RgbaImage::from_fn(image.width(), image.height(), |x, y| {
        let Rgba([r, g, b, a]) = *image.get_pixel(x, y);
        let alpha = a as u32;
        let mix = |c: u8, bg: u8| ((c as u32 * alpha + bg as u32 * (255 - alpha) + 127) / 255) as u8;
        Rgba([mix(r, background[0]), mix(g, background[1]), mix(b, background[2]), 255])
    })
}

/// One PNG-compressed frame per image. PNG frames need Windows Vista or later.
pub fn encode_ico(frames: &[RgbaImage]) -> Result<Vec<u8>, String> {
    let encoded = frames
        .iter()
        .map(|frame| IcoFrame::as_png(frame.as_raw(), frame.width(), frame.height(), ExtendedColorType::Rgba8))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    IcoEncoder::new(&mut output)
        .encode_images(&encoded)
        .map_err(|e| e.to_string())?;
    Ok(output)
}

pub fn encode_ico_sizes(image: &RgbaImage, sizes: &[u32]) -> Result<Vec<u8>, String> {
    let largest = sizes.iter().copied().max().unwrap_or(ICO_MAX_SIZE);
    let mipmaps = Mipmaps::new(&fit_square(image, largest));
    let frames: Vec<_> = sizes.iter().map(|&size| mipmaps.get(size)).collect();
    encode_ico(&frames)
}

fn fit_within_ico(image: &RgbaImage) -> RgbaImage {
    let (width, height) = image.dimensions();
    if width <= ICO_MAX_SIZE && height <= ICO_MAX_SIZE {
        return image.clone();
    }
    let scale = ICO_MAX_SIZE as f64 / width.max(height) as f64;
    let fitted_width = ((width as f64 * scale).round() as u32).clamp(1, ICO_MAX_SIZE);
    let fitted_height = ((height as f64 * scale).round() as u32).clamp(1, ICO_MAX_SIZE);
    resize(image, fitted_width, fitted_height, FilterType::Lanczos3)
}

/// JPEG and PBM drop the alpha channel. PBM is written as a plain (ASCII) graymap, chosen to match what ImageSharp's
/// PBM encoder is believed to write by default (not verified against the original).
/// WebP is lossless because `image` has no lossy WebP encoder. ICO holds one frame, scaled down to fit 256x256 when
/// larger; see [`encode_ico_sizes`] for the multi-size icon.
pub fn encode(source: &RgbaImage, format: ImageFileFormat) -> Result<Vec<u8>, String> {
    let image = DynamicImage::ImageRgba8(source.clone());
    let mut output = Cursor::new(Vec::new());
    let result = match format {
        ImageFileFormat::Bmp => image.write_to(&mut output, ImageFormat::Bmp),
        ImageFileFormat::Ico => return encode_ico(&[fit_within_ico(source)]),
        ImageFileFormat::Jpeg => DynamicImage::ImageRgb8(image.to_rgb8()).write_to(&mut output, ImageFormat::Jpeg),
        ImageFileFormat::Pbm => DynamicImage::ImageLuma8(image.to_luma8())
            .write_with_encoder(PnmEncoder::new(&mut output).with_subtype(PnmSubtype::Graymap(SampleEncoding::Ascii))),
        ImageFileFormat::Png => image.write_to(&mut output, ImageFormat::Png),
        ImageFileFormat::Tga => image.write_to(&mut output, ImageFormat::Tga),
        ImageFileFormat::Tiff => image.write_to(&mut output, ImageFormat::Tiff),
        ImageFileFormat::Webp => image.write_to(&mut output, ImageFormat::WebP),
    };
    result.map(|()| output.into_inner()).map_err(|e| e.to_string())
}

pub fn encode_png_base64(image: &RgbaImage) -> Result<String, String> {
    use base64::Engine;
    encode(image, ImageFileFormat::Png).map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[cfg(test)]
pub(crate) fn sample_image() -> RgbaImage {
    RgbaImage::from_fn(7, 5, |x, y| {
        image::Rgba([(x * 36) as u8, (y * 60) as u8, 128, if x == 0 { 0 } else { 255 }])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_round_trips() {
        let source = sample_image();
        for format in <ImageFileFormat as clap::ValueEnum>::value_variants() {
            let bytes = encode(&source, *format).unwrap_or_else(|e| panic!("{format:?}: {e}"));
            let hint = format!("image.{}", format.extension());
            let decoded = decode(&bytes, Some(Path::new(&hint))).unwrap_or_else(|e| panic!("{format:?}: {e}"));
            assert_eq!(decoded.dimensions(), source.dimensions(), "{format:?}");
            if matches!(
                format,
                ImageFileFormat::Bmp
                    | ImageFileFormat::Png
                    | ImageFileFormat::Tga
                    | ImageFileFormat::Tiff
                    | ImageFileFormat::Webp
            ) {
                assert_eq!(decoded, source, "{format:?} is lossless");
            }
        }
    }

    #[test]
    fn tga_is_decoded_without_hint() {
        let bytes = encode(&sample_image(), ImageFileFormat::Tga).unwrap();
        assert_eq!(decode(&bytes, None).unwrap(), sample_image());
    }

    #[test]
    fn pbm_is_a_plain_graymap() {
        let bytes = encode(&sample_image(), ImageFileFormat::Pbm).unwrap();
        assert!(bytes.starts_with(b"P2"));
    }

    #[test]
    fn supported_extensions() {
        assert!(is_input_file(Path::new("a/b.JPG")));
        assert!(is_input_file(Path::new("b.webp")));
        assert!(is_input_file(Path::new("b.SVG")));
        assert!(is_input_file(Path::new("b.ico")));
        assert!(!is_input_file(Path::new("b.tif")));
        assert!(!is_input_file(Path::new("b")));
        assert_eq!(
            ImageFileFormat::from_path(Path::new("x.jpg")),
            Some(ImageFileFormat::Jpeg)
        );
    }

    #[test]
    fn invalid_data_reports_library_error() {
        assert!(decode(b"definitely not an image", Some(Path::new("x.png"))).is_err());
    }

    /// ICONDIR / ICONDIRENTRY layout from Microsoft's "Icons" documentation (learn.microsoft.com, ms997538): a 6-byte
    /// header (reserved 0, type 1, count) and 16-byte entries whose width/height byte 0 means 256. Checked once
    /// against Pillow 11.3 (`Image.open(f).info["sizes"]`) and `file`, which report 16..256 for this output.
    fn ico_directory(bytes: &[u8]) -> Vec<(u32, u32)> {
        assert_eq!(&bytes[..4], &[0, 0, 1, 0]);
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        (0..count)
            .map(|i| {
                let entry = &bytes[6 + 16 * i..];
                let side = |b: u8| if b == 0 { 256 } else { b as u32 };
                (side(entry[0]), side(entry[1]))
            })
            .collect()
    }

    #[test]
    fn ico_packs_the_standard_sizes() {
        let source = RgbaImage::from_pixel(300, 150, Rgba([10, 200, 30, 255]));
        let bytes = encode_ico_sizes(&source, &ICO_STANDARD_SIZES).unwrap();
        assert_eq!(
            ico_directory(&bytes),
            [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
        );
        let largest = decode(&bytes, None).unwrap();
        assert_eq!(largest.dimensions(), (256, 256));
        assert_eq!(largest.get_pixel(128, 128), &Rgba([10, 200, 30, 255]));
        assert_eq!(largest.get_pixel(128, 10)[3], 0, "letterboxed with transparency");
    }

    #[test]
    fn single_ico_frame_shrinks_to_256() {
        let source = RgbaImage::from_pixel(512, 128, Rgba([1, 2, 3, 255]));
        let bytes = encode(&source, ImageFileFormat::Ico).unwrap();
        assert_eq!(ico_directory(&bytes), [(256, 64)]);
    }

    const HALF_RED_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
        <rect width="40" height="20" fill="red" fill-opacity="0.5"/></svg>"#;

    #[test]
    fn svg_is_rasterized_with_straight_alpha() {
        let image = decode(HALF_RED_SVG.as_bytes(), None).unwrap();
        assert_eq!(image.dimensions(), (40, 20));
        let Rgba([r, g, b, a]) = *image.get_pixel(20, 10);
        assert_eq!((r, g, b), (255, 0, 0));
        assert!((127..=128).contains(&a), "{a}");
    }

    #[test]
    fn svg_size_keeps_the_aspect_ratio_when_one_side_is_given() {
        let width_only = SvgSize {
            width: Some(100),
            ..SvgSize::default()
        };
        assert_eq!(
            decode_with_svg_size(HALF_RED_SVG.as_bytes(), None, width_only)
                .unwrap()
                .dimensions(),
            (100, 50)
        );
        let height_only = SvgSize {
            height: Some(10),
            ..SvgSize::default()
        };
        assert_eq!(
            decode_with_svg_size(HALF_RED_SVG.as_bytes(), None, height_only)
                .unwrap()
                .dimensions(),
            (20, 10)
        );
        let both = SvgSize {
            width: Some(64),
            height: Some(64),
            ..SvgSize::default()
        };
        let stretched = decode_with_svg_size(HALF_RED_SVG.as_bytes(), None, both).unwrap();
        assert_eq!(stretched.dimensions(), (64, 64));
        assert_eq!(stretched.get_pixel(0, 63)[0], 255);
        let tall = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="40"/>"#;
        let longest = decode_with_svg_size(tall.as_bytes(), None, SvgSize::longest_side(100)).unwrap();
        assert_eq!(longest.dimensions(), (25, 100));
        let huge = SvgSize {
            width: Some(MAX_DIMENSION + 1),
            ..SvgSize::default()
        };
        assert!(decode_with_svg_size(HALF_RED_SVG.as_bytes(), None, huge).is_err());
    }

    #[test]
    fn svg_is_detected_by_content_or_extension() {
        let with_prolog = format!("\u{FEFF}<?xml version=\"1.0\"?>\n{HALF_RED_SVG}");
        assert!(is_svg(with_prolog.as_bytes(), None));
        assert!(is_svg(b"\x1f\x8b", Some(Path::new("a.SVGZ"))));
        assert!(!is_svg(&encode(&sample_image(), ImageFileFormat::Png).unwrap(), None));
        assert!(!is_svg(b"<html><body></body></html>", None));
    }

    #[test]
    fn svgz_is_decompressed() {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(HALF_RED_SVG.as_bytes()).unwrap();
        let svgz = encoder.finish().unwrap();
        assert_eq!(decode(&svgz, Some(Path::new("x.svgz"))).unwrap().dimensions(), (40, 20));
    }

    #[test]
    fn remote_image_hrefs_are_never_requested() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="8" height="8">
            <image width="8" height="8" href="http://127.0.0.1:{port}/a.png"/>
            <image width="8" height="8" xlink:href="https://127.0.0.1:{port}/b.png"/></svg>"#
        );
        let image = decode(svg.as_bytes(), Some(Path::new("/tmp/remote.svg"))).unwrap();
        assert!(image.pixels().all(|pixel| pixel[3] == 0));
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn data_url_images_are_rendered() {
        use base64::Engine;
        let png = encode(
            &RgbaImage::from_pixel(2, 2, Rgba([0, 0, 255, 255])),
            ImageFileFormat::Png,
        )
        .unwrap();
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
            <image width="4" height="4" href="data:image/png;base64,{}"/></svg>"#,
            base64::engine::general_purpose::STANDARD.encode(png)
        );
        assert_eq!(
            decode(svg.as_bytes(), None).unwrap().get_pixel(2, 2),
            &Rgba([0, 0, 255, 255])
        );
    }

    #[test]
    fn url_schemes_are_recognized() {
        assert!(has_url_scheme("http://example.com/a.png"));
        assert!(has_url_scheme("file:///etc/passwd"));
        assert!(!has_url_scheme("images/a.png"));
        assert!(!has_url_scheme("C:\\images\\a.png"));
    }

    #[test]
    fn resize_does_not_darken_edges_next_to_transparency() {
        let mut source = RgbaImage::new(4, 1);
        source.put_pixel(0, 0, Rgba([255, 255, 255, 255]));
        source.put_pixel(1, 0, Rgba([255, 255, 255, 255]));
        let resized = resize(&source, 2, 1, FilterType::Triangle);
        assert_eq!(&resized.get_pixel(0, 0).0[..3], &[255, 255, 255]);
    }

    #[test]
    fn mipmaps_match_a_direct_resize() {
        let source = RgbaImage::from_fn(256, 256, |x, y| Rgba([(x ^ y) as u8, x as u8, y as u8, 255]));
        let mipmaps = Mipmaps::new(&source);
        for size in [256, 100, 48, 16] {
            let direct = resize(&source, size, size, FilterType::Lanczos3);
            let chained = mipmaps.get(size);
            let worst = direct
                .as_raw()
                .iter()
                .zip(chained.as_raw())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            assert_eq!(chained.dimensions(), (size, size));
            assert!(worst <= 24, "{size}: {worst}");
        }
    }

    #[test]
    fn flatten_composites_over_the_background() {
        let source = RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 128]));
        assert_eq!(flatten(&source, [0, 0, 255]).get_pixel(0, 0), &Rgba([128, 0, 127, 255]));
    }
}
