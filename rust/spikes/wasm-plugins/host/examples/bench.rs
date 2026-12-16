//! Prints sizes and timings of the plugins against the native tool code. Run in release:
//! `cargo run --release --example bench`.

#[path = "../tests/support/mod.rs"]
mod support;

use std::io::Cursor;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{DynamicImage, ImageFormat, RgbaImage};
use plugin_host::{InputFile, PluginHost};
use serde_json::json;
use support::{instance, load_plugins, png_bytes, sample_image};
use tools_encoders_decoders::base64_text;
use tools_graphic::color_blindness::{self, ColorBlindnessMode};
use wasmtime::component::Component;

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

fn time<T>(iterations: usize, mut f: impl FnMut() -> T) -> Duration {
    median(
        (0..iterations)
            .map(|_| {
                let start = Instant::now();
                std::hint::black_box(f());
                start.elapsed()
            })
            .collect(),
    )
}

fn show(label: &str, duration: Duration) {
    println!("  {label:<58} {:>12.1} us", duration.as_secs_f64() * 1e6);
}

fn main() {
    let host = PluginHost::new().unwrap();

    println!("Sizes and loading (median of runs where repeated)");
    let start = Instant::now();
    let plugins = load_plugins(&host);
    show("load_dir: read + compile both components (cold, no cache)", start.elapsed());
    for plugin in &plugins {
        let name = plugin.path.file_name().unwrap().to_string_lossy().into_owned();
        let wasm = std::fs::read(&plugin.path).unwrap();
        println!("  {name}: {} bytes ({:.2} MiB)", plugin.size, plugin.size as f64 / (1024.0 * 1024.0));
        show("  compile (Component::new)", time(3, || host.compile(&wasm).unwrap()));
        let serialized = plugin.component.serialize().unwrap();
        println!("    precompiled artifact: {} bytes", serialized.len());
        // SAFETY: the bytes were produced by `serialize` on this engine just above.
        show("  deserialize precompiled", time(20, || unsafe { Component::deserialize(host.engine(), &serialized).unwrap() }));
        show("  instantiate", time(50, || host.instantiate(&plugin.component).unwrap()));
        show(
            "  instantiate + info()",
            time(50, || host.instantiate(&plugin.component).unwrap().info().unwrap()),
        );
    }

    let probe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/wasm32-wasip2/release/group_probe_plugin.wasm");
    if let Ok(wasm) = std::fs::read(&probe) {
        let component = host.compile(&wasm).unwrap();
        let tool_count = host.instantiate(&component).unwrap().info().unwrap().accepted_data_types.len();
        println!("  group_probe_plugin.wasm ({tool_count} tools in one component): {} bytes ({:.2} MiB)", wasm.len(), wasm.len() as f64 / (1024.0 * 1024.0));
        show("  compile (Component::new)", time(3, || host.compile(&wasm).unwrap()));
        let serialized = component.serialize().unwrap();
        println!("    precompiled artifact: {} bytes", serialized.len());
        // SAFETY: the bytes were produced by `serialize` on this engine just above.
        show("  deserialize precompiled", time(20, || unsafe { Component::deserialize(host.engine(), &serialized).unwrap() }));
        show("  instantiate", time(50, || host.instantiate(&component).unwrap()));
    }

    println!("\nBase64 Text, encode, one reused instance unless noted");
    let mut base64 = instance(&host, &plugins, "Base64TextEncoderDecoder");
    for (label, size) in [("1 KB", 1024), ("1 MB", 1024 * 1024)] {
        let input: String = "DevBoys!".repeat(size / 8);
        let request = json!({"input": input, "conversion": "encode", "encoding": "utf8", "multiline": false});
        let iterations = if size > 10_000 { 30 } else { 2000 };
        show(
            &format!("{label}: native text_to_base64"),
            time(iterations, || base64_text::text_to_base64(&input, base64_text::Base64Encoding::Utf8)),
        );
        show(
            &format!("{label}: native ENTRY.invoke (JSON Value in/out)"),
            time(iterations, || (base64_text::ENTRY.invoke)("convert", request.clone()).unwrap()),
        );
        let payload = request.to_string();
        show(
            &format!("{label}: native from_str + ENTRY.invoke + to_string"),
            time(iterations, || {
                let request: serde_json::Value = serde_json::from_str(&payload).unwrap();
                (base64_text::ENTRY.invoke)("convert", request).unwrap().to_string()
            }),
        );
        show(
            &format!("{label}: wasm invoke (JSON string in/out)"),
            time(iterations, || base64.invoke_raw("convert", &payload, vec![]).unwrap().unwrap()),
        );
        show(
            &format!("{label}: wasm instantiate + invoke"),
            time(iterations.min(200), || {
                let mut fresh = instance_of(&host, &plugins[0].component);
                fresh.invoke_raw("convert", &payload, vec![]).unwrap().unwrap()
            }),
        );
    }
    show("detect(\"Base64Text\", 16 chars)", time(2000, || base64.detect("Base64Text", "SGVsbG8gV29ybGQh").unwrap()));

    println!("\nColor blindness, 1000x1000 picture");
    let image = sample_image(1000, 1000);
    let png = png_bytes(&image);
    println!("  input PNG: {} bytes", png.len());
    let png_path = std::env::temp_dir().join(format!("devboys-bench-{}.png", std::process::id()));
    std::fs::write(&png_path, &png).unwrap();
    let runs = 5;

    show("compute only: native simulate_all (3 threads)", time(runs, || color_blindness::simulate_all(&image)));
    show(
        "compute only: native 3 x simulate_color_blindness (1 thread)",
        time(runs, || ColorBlindnessMode::ALL.map(|mode| color_blindness::simulate_color_blindness(&image, mode))),
    );
    show(
        "native ENTRY.invoke simulate, path input (threads)",
        time(runs, || {
            (color_blindness::ENTRY.invoke)("simulate", json!({"input": {"path": png_path.to_str().unwrap()}})).unwrap()
        }),
    );
    show("native same pipeline without threads", time(runs, || native_sequential(&png)));

    let mut cbs = instance(&host, &plugins, "ColorBlindnessSimulator");
    let mut response_size = 0;
    show(
        "wasm invoke simulate, file handle input (no threads)",
        time(runs, || {
            let json = cbs
                .invoke_raw("simulate", r#"{"input":{"file":0}}"#, vec![InputFile::open(&png_path).unwrap()])
                .unwrap()
                .unwrap();
            response_size = json.len();
        }),
    );
    let base64_payload = json!({"input": {"base64": STANDARD.encode(&png)}}).to_string();
    show(
        "wasm invoke simulate, base64-in-JSON input (no threads)",
        time(runs, || cbs.invoke_raw("simulate", &base64_payload, vec![]).unwrap().unwrap()),
    );
    println!("  response JSON (4 base64 PNGs): {response_size} bytes");
    let profiles: Vec<_> = (0..runs)
        .map(|_| cbs.invoke("simulate-profile", &json!({"input": {"base64": STANDARD.encode(&png)}}), vec![]).unwrap().unwrap())
        .collect();
    for phase in ["readMs", "decodeMs", "simulateMs", "encodeMs"] {
        let mut values: Vec<f64> = profiles.iter().map(|p| p[phase].as_f64().unwrap()).collect();
        values.sort_by(f64::total_cmp);
        println!("  inside the guest, {phase:<10} median {:>8.1} ms  (runs: {values:.1?})", values[values.len() / 2]);
    }
    let original = image::load_from_memory(&png).unwrap().to_rgba8();
    show("native: decode PNG", time(runs, || image::load_from_memory(&png).unwrap()));
    show("native: 4 x encode PNG + base64", time(runs, || {
        for _ in 0..4 {
            let mut output = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(original.clone()).write_to(&mut output, ImageFormat::Png).unwrap();
            std::hint::black_box(STANDARD.encode(output.into_inner()));
        }
    }));
    std::fs::remove_file(png_path).unwrap();
}

fn instance_of(host: &PluginHost, component: &Component) -> plugin_host::PluginInstance {
    host.instantiate(component).unwrap()
}

/// What the guest runs: decode, three simulations in a row, four PNG encodes to base64.
fn native_sequential(png: &[u8]) -> [String; 4] {
    let original = image::load_from_memory(png).unwrap().to_rgba8();
    let encode = |image: &RgbaImage| {
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image.clone()).write_to(&mut output, ImageFormat::Png).unwrap();
        STANDARD.encode(output.into_inner())
    };
    let [p, t, d] = ColorBlindnessMode::ALL.map(|mode| color_blindness::simulate_color_blindness(&original, mode));
    [encode(&original), encode(&p), encode(&t), encode(&d)]
}
