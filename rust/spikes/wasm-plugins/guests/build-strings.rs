// Shared by the guests' build scripts: embeds every `strings/<locale>.json` as a `match` arm.
fn main() {
    let directory = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("strings");
    println!("cargo::rerun-if-changed={}", directory.display());
    let mut locales: Vec<_> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    locales.sort();
    let arms: String = locales
        .iter()
        .map(|path| {
            let locale = path.file_stem().unwrap().to_str().unwrap();
            format!("        {locale:?} => Some(include_str!({:?})),\n", path.display().to_string())
        })
        .collect();
    let code = format!("fn bundled_strings(locale: &str) -> Option<&'static str> {{\n    match locale {{\n{arms}        _ => None,\n    }}\n}}\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("strings.rs"), code).unwrap();
}
