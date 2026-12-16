use std::io::Cursor;
use std::path::Path;

use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding};
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};

/// The extensions of DevToys' `StaticImageFile` data type.
pub const SUPPORTED_FILE_TYPES: &[&str] = &[".bmp", ".jpeg", ".jpg", ".pbm", ".png", ".tiff", ".tga", ".webp"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum ImageFileFormat {
    #[value(name = "bmp")]
    Bmp,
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

pub fn is_supported_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SUPPORTED_FILE_TYPES.iter().any(|s| s[1..].eq_ignore_ascii_case(e)))
}

/// Detects the format from the content. TGA has no signature, so it falls back to the file extension, then to TGA.
pub fn decode(bytes: &[u8], path_hint: Option<&Path>) -> Result<RgbaImage, String> {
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

/// JPEG and PBM drop the alpha channel. PBM is written as a plain (ASCII) graymap, chosen to match what ImageSharp's
/// PBM encoder is believed to write by default (not verified against the original).
/// WebP is lossless because `image` has no lossy WebP encoder.
pub fn encode(image: &RgbaImage, format: ImageFileFormat) -> Result<Vec<u8>, String> {
    let image = DynamicImage::ImageRgba8(image.clone());
    let mut output = Cursor::new(Vec::new());
    let result = match format {
        ImageFileFormat::Bmp => image.write_to(&mut output, ImageFormat::Bmp),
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
        assert!(is_supported_file(Path::new("a/b.JPG")));
        assert!(is_supported_file(Path::new("b.webp")));
        assert!(!is_supported_file(Path::new("b.tif")));
        assert!(!is_supported_file(Path::new("b")));
        assert_eq!(
            ImageFileFormat::from_path(Path::new("x.jpg")),
            Some(ImageFileFormat::Jpeg)
        );
    }

    #[test]
    fn invalid_data_reports_library_error() {
        assert!(decode(b"definitely not an image", Some(Path::new("x.png"))).is_err());
    }
}
