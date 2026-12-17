#![allow(dead_code)]

use std::io::Cursor;
use std::path::PathBuf;

use image::{ImageFormat, Rgba, RgbaImage};
use plugin_host::{LoadedPlugin, PluginHost, PluginInstance};

pub fn plugin_directory() -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/plugins");
    assert!(directory.is_dir(), "run build-plugins.sh first: {} is missing", directory.display());
    directory
}

pub fn load_plugins(host: &PluginHost) -> Vec<LoadedPlugin> {
    host.load_dir(&plugin_directory()).expect("plugins load")
}

pub fn instance(host: &PluginHost, plugins: &[LoadedPlugin], id: &str) -> PluginInstance {
    for plugin in plugins {
        let mut instance = host.instantiate(&plugin.component).unwrap();
        if instance.info().unwrap().id == id {
            return instance;
        }
    }
    panic!("no plugin {id}");
}

/// A photo-like test picture: smooth gradients with per-pixel noise, so PNG cannot compress it away.
pub fn sample_image(width: u32, height: u32) -> RgbaImage {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    RgbaImage::from_fn(width, height, |x, y| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let noise = (seed & 0x1f) as u32;
        Rgba([
            ((x * 255 / width + noise) % 256) as u8,
            ((y * 255 / height + noise / 2) % 256) as u8,
            (((x + y) * 128 / (width + height) + 64 + noise) % 256) as u8,
            255,
        ])
    })
}

pub fn png_bytes(image: &RgbaImage) -> Vec<u8> {
    let mut output = Cursor::new(Vec::new());
    image.write_to(&mut output, ImageFormat::Png).unwrap();
    output.into_inner()
}
