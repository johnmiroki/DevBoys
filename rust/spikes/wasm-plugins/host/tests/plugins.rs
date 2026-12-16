mod support;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use clap::Command;
use plugin_host::view::View;
use plugin_host::{InputFile, OptionType, PluginHost, ToolError, cli};
use serde_json::{Value, json};
use support::{instance, load_plugins, png_bytes, sample_image};
use tools_encoders_decoders::base64_text;
use tools_graphic::color_blindness::{self, ColorBlindnessMode};

#[test]
fn loads_both_plugins_from_a_directory_with_native_metadata() {
    let host = PluginHost::new().unwrap();
    let plugins = load_plugins(&host);
    assert_eq!(plugins.len(), 2);
    let mut seen = Vec::new();
    for plugin in &plugins {
        let info = host.instantiate(&plugin.component).unwrap().info().unwrap();
        let native = [base64_text::ENTRY.info, color_blindness::ENTRY.info]
            .into_iter()
            .find(|native| native.id == info.id)
            .unwrap_or_else(|| panic!("unexpected plugin {}", info.id));
        assert_eq!(info.group, native.group);
        assert_eq!(info.strings, native.strings);
        assert_eq!(info.icon.glyph, native.icon.glyph.to_string());
        assert_eq!(info.accepted_data_types, native.accepted_data_types);
        seen.push(info.id);
    }
    seen.sort();
    assert_eq!(seen, ["Base64TextEncoderDecoder", "ColorBlindnessSimulator"]);
}

#[test]
fn base64_invoke_matches_native() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "Base64TextEncoderDecoder");
    let one_megabyte: String = "DevBoys é ".repeat(100_000);
    for request in [
        json!({"input": "Hello World! é)à", "conversion": "encode", "encoding": "utf8", "multiline": false}),
        json!({"input": "Hello World! é)à", "conversion": "encode", "encoding": "ascii", "multiline": false}),
        json!({"input": "SGVsbG8gV29ybGQhIMOpKcOg", "conversion": "decode", "encoding": "utf8", "multiline": false}),
        json!({"input": "Hello\r\nWorld", "conversion": "encode", "encoding": "utf8", "multiline": true}),
        json!({"input": "not base64!", "conversion": "decode", "encoding": "utf8", "multiline": false}),
        json!({"input": one_megabyte, "conversion": "encode", "encoding": "utf8", "multiline": false}),
    ] {
        let wasm = plugin.invoke("convert", &request, vec![]).unwrap().unwrap();
        let native = (base64_text::ENTRY.invoke)("convert", request.clone()).unwrap();
        assert_eq!(wasm, native, "{}", &request.to_string()[..60.min(request.to_string().len())]);
    }
}

#[test]
fn tool_errors_cross_the_boundary_as_values() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "Base64TextEncoderDecoder");
    assert!(matches!(plugin.invoke("nope", &json!({}), vec![]).unwrap(), Err(ToolError::UnknownOperation(op)) if op == "nope"));
    assert!(matches!(plugin.invoke("convert", &json!({"input": 1}), vec![]).unwrap(), Err(ToolError::InvalidPayload(_))));
    // The instance is still usable after a tool error, unlike after a trap.
    assert!(plugin.invoke("convert", &json!({"input": "a", "conversion": "encode", "encoding": "utf8", "multiline": false}), vec![]).unwrap().is_ok());
}

#[test]
fn color_blindness_matches_native_without_threads() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "ColorBlindnessSimulator");
    let png = png_bytes(&sample_image(96, 64));
    let native = (color_blindness::ENTRY.invoke)("simulate", json!({"input": {"base64": STANDARD.encode(&png)}})).unwrap();

    let from_handle = plugin
        .invoke("simulate", &json!({"input": {"file": 0}}), vec![InputFile::from_bytes("picture.png", png.clone())])
        .unwrap()
        .unwrap();
    assert_eq!(from_handle, native);

    let from_base64 = plugin
        .invoke("simulate", &json!({"input": {"base64": STANDARD.encode(&png)}}), vec![])
        .unwrap()
        .unwrap();
    assert_eq!(from_base64, native);
}

#[test]
fn color_blindness_reads_a_disk_file_through_its_handle() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "ColorBlindnessSimulator");
    let directory = scratch_directory("handle");
    let path = directory.join("picture.png");
    let image = sample_image(40, 30);
    std::fs::write(&path, png_bytes(&image)).unwrap();

    let response = plugin
        .invoke("simulate", &json!({"input": {"file": 0}}), vec![InputFile::open(&path).unwrap()])
        .unwrap()
        .unwrap();
    let tritanopia = image::load_from_memory(&STANDARD.decode(response["tritanopia"].as_str().unwrap()).unwrap())
        .unwrap()
        .to_rgba8();
    assert_eq!(tritanopia, color_blindness::simulate_color_blindness(&image, ColorBlindnessMode::Tritanopia));
    std::fs::remove_dir_all(directory).unwrap();
}

/// The unchanged module runs its simulations on `std::thread::scope`, and wasm32-wasip2 cannot spawn
/// threads: the guest panics, which is a trap, and the instance is dead afterwards.
#[test]
fn unchanged_threaded_module_traps_and_poisons_the_instance() {
    let host = PluginHost::new().unwrap();
    let plugins = load_plugins(&host);
    let mut plugin = instance(&host, &plugins, "ColorBlindnessSimulator");
    let png = png_bytes(&sample_image(8, 8));
    let trap = plugin
        .invoke("simulate-threaded", &json!({"input": {"base64": STANDARD.encode(&png)}}), vec![])
        .expect_err("threads are not available");
    let stderr = plugin.stderr();
    println!("trap: {trap:#}\nguest stderr: {stderr}");
    assert!(stderr.contains("failed to spawn thread"), "{stderr}");

    assert!(plugin.info().is_err(), "a trapped instance cannot be entered again");
    let mut fresh = instance(&host, &plugins, "ColorBlindnessSimulator");
    assert_eq!(fresh.info().unwrap().id, "ColorBlindnessSimulator");
}

/// `BinaryInput::Path` uses `std::fs`, which has no preopened directory to resolve against.
#[test]
fn guest_cannot_read_host_files_by_path() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "ColorBlindnessSimulator");
    let readable = env!("CARGO_MANIFEST_DIR").to_owned() + "/Cargo.toml";
    assert!(std::path::Path::new(&readable).is_file());
    let result = plugin.invoke("simulate-threaded", &json!({"input": {"path": readable}}), vec![]).unwrap();
    let Err(ToolError::Failed(message)) = result else { panic!("{result:?}") };
    println!("guest error: {message}");
}

#[test]
fn strings_are_bundled_per_locale() {
    let host = PluginHost::new().unwrap();
    let plugins = load_plugins(&host);
    for id in ["Base64TextEncoderDecoder", "ColorBlindnessSimulator"] {
        let mut plugin = instance(&host, &plugins, id);
        let english: Value = serde_json::from_str(&plugin.strings("en").unwrap().unwrap()).unwrap();
        let french: Value = serde_json::from_str(&plugin.strings("fr-FR").unwrap().unwrap()).unwrap();
        assert!(english["ShortDisplayTitle"].is_string(), "{id}");
        assert_ne!(english["Description"], french["Description"], "{id}");
        assert_eq!(plugin.strings("xx-XX").unwrap(), None);
    }
}

#[test]
fn views_follow_the_schema() {
    let host = PluginHost::new().unwrap();
    let plugins = load_plugins(&host);
    for id in ["Base64TextEncoderDecoder", "ColorBlindnessSimulator"] {
        let mut plugin = instance(&host, &plugins, id);
        let view = View::parse(&plugin.view().unwrap()).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(view.version, 1);
        assert!(view.undeclared_fields().is_empty(), "{id}: {:?}", view.undeclared_fields());
        let strings: Value = serde_json::from_str(&plugin.strings("en").unwrap().unwrap()).unwrap();
        for key in text_keys(&serde_json::from_str(&plugin.view().unwrap()).unwrap()) {
            assert!(strings[&key].is_string(), "{id}: string key {key} is missing");
        }
    }
}

#[test]
fn base64_detector_matches_native_rule() {
    let host = PluginHost::new().unwrap();
    let mut plugin = instance(&host, &load_plugins(&host), "Base64TextEncoderDecoder");
    let detectors = plugin.detectors().unwrap();
    assert_eq!(detectors.len(), 1);
    assert_eq!(detectors[0].data_type, "Base64Text");
    assert_eq!(detectors[0].base.as_deref(), Some("Text"));
    for (text, expected) in [("SGVsbG8gV29ybGQh", true), ("1234", false), ("hello world", false), ("", false)] {
        assert_eq!(plugin.detect("Base64Text", text).unwrap(), expected, "{text:?}");
    }
}

/// The host builds the `devboys` command line from the plugins' declarations, with no plugin code
/// compiled into it.
fn runtime_cli(host: &PluginHost) -> (Command, Vec<(String, plugin_host::CliCommand)>) {
    let mut root = Command::new("devboys").subcommand_required(true);
    let mut declarations = Vec::new();
    for plugin in load_plugins(host) {
        let mut instance = host.instantiate(&plugin.component).unwrap();
        let id = instance.info().unwrap().id;
        let strings: Value = serde_json::from_str(&instance.strings("en").unwrap().unwrap()).unwrap();
        for declaration in instance.cli_commands().unwrap() {
            root = root.subcommand(cli::subcommand(&declaration, |key| {
                strings[key].as_str().unwrap_or(key).to_owned()
            }));
            declarations.push((id.clone(), declaration));
        }
    }
    (root, declarations)
}

fn run_line(host: &PluginHost, line: &[&str], stdin: &str) -> cli::CliRun {
    let (root, declarations) = runtime_cli(host);
    let matches = root.try_get_matches_from(line).unwrap_or_else(|e| panic!("{e}"));
    let (name, sub_matches) = matches.subcommand().unwrap();
    let (id, declaration) = declarations.iter().find(|(_, d)| d.name == name).unwrap();
    let mut plugin = instance(host, &load_plugins(host), id);
    cli::run(&mut plugin, declaration, sub_matches, &mut stdin.as_bytes()).unwrap()
}

#[test]
fn runtime_cli_runs_base64() {
    let host = PluginHost::new().unwrap();
    let (mut root, declarations) = runtime_cli(&host);
    root.build();
    let base64 = root.find_subcommand("base64").unwrap();
    assert_eq!(base64.get_visible_aliases().collect::<Vec<_>>(), ["b64"]);
    assert_eq!(base64.get_about().unwrap().to_string(), "Encode and decode Base64 text data");
    assert!(declarations.iter().any(|(_, d)| d.options.iter().any(|o| matches!(o.kind, OptionType::OutputDirectory))));

    let run = run_line(&host, &["devboys", "b64", "-i", "Hello World!"], "");
    assert_eq!((run.exit_code, run.stdout.as_str()), (0, "SGVsbG8gV29ybGQh"));

    let run = run_line(&host, &["devboys", "base64", "--input", "-", "-c", "decode"], "SGVsbG8gV29ybGQh");
    assert_eq!((run.exit_code, run.stdout.as_str()), (0, "Hello World!"));

    let run = run_line(&host, &["devboys", "b64", "-i", "not base64!", "-c", "decode"], "");
    assert_eq!((run.exit_code, run.stderr.as_str()), (-1, "Invalid Base64 text."));

    let directory = scratch_directory("cli-base64");
    let input = directory.join("input.txt");
    let output = directory.join("output.txt");
    std::fs::write(&input, "from a file").unwrap();
    let run = run_line(&host, &["devboys", "b64", "-i", input.to_str().unwrap(), "-o", output.to_str().unwrap()], "");
    assert_eq!(run.exit_code, 0);
    assert_eq!(std::fs::read_to_string(&output).unwrap(), base64_text::text_to_base64("from a file", base64_text::Base64Encoding::Utf8));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn runtime_cli_runs_color_blindness_and_writes_into_the_output_directory() {
    let host = PluginHost::new().unwrap();
    let directory = scratch_directory("cli-cbs");
    let input = directory.join("picture.png");
    let image = sample_image(30, 20);
    std::fs::write(&input, png_bytes(&image)).unwrap();
    let output_directory = directory.join("out");

    let run = run_line(
        &host,
        &["devboys", "cbs", "-i", input.to_str().unwrap(), "--outputDirectory", output_directory.to_str().unwrap()],
        "",
    );
    assert_eq!(run.exit_code, 0, "{}", run.stderr);
    let names: Vec<_> = run.written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["picture-protanopia.png", "picture-tritanopia.png", "picture-deuteranopia.png"]);
    for (path, mode) in run.written.iter().zip(ColorBlindnessMode::ALL) {
        assert!(path.starts_with(&output_directory));
        let written = image::open(path).unwrap().to_rgba8();
        assert_eq!(written, color_blindness::simulate_color_blindness(&image, mode), "{mode:?}");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

fn scratch_directory(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("devboys-plugin-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

/// The values of `title`, `description` and `text` members, and of `translateValues`.
fn text_keys(value: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    match value {
        Value::Object(members) => {
            for (name, member) in members {
                match (name.as_str(), member) {
                    ("title" | "description" | "text", Value::String(key)) => keys.push(key.clone()),
                    ("translateValues", Value::Array(items)) => {
                        keys.extend(items.iter().filter_map(|item| item.as_str().map(str::to_owned)))
                    }
                    _ => keys.extend(text_keys(member)),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys.extend(text_keys(item))),
        _ => {}
    }
    keys
}
