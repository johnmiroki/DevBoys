use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use anyhow::Context;

/// Resolves a CLI `--input` value the way DevToys does: an existing file path is read without its byte order mark,
/// `-` reads standard input like DevToys reads piped input, and anything else is the literal text.
pub fn read_input_text(input: &str) -> anyhow::Result<String> {
    if input == "-" {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        return Ok(clean_piped_text(&text).to_owned());
    }
    let path = Path::new(input);
    if path.is_file() {
        let text = fs::read_to_string(path).with_context(|| format!("cannot read '{input}'"))?;
        return Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text));
    }
    Ok(input.to_owned())
}

/// DevToys drops one trailing line break and any byte order mark or zero-width space around piped input.
pub fn clean_piped_text(text: &str) -> &str {
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    text.trim_matches(['\u{feff}', '\u{200b}'])
}

pub fn read_input_bytes(input: &str) -> anyhow::Result<Vec<u8>> {
    if input == "-" {
        let mut bytes = Vec::new();
        io::stdin().read_to_end(&mut bytes)?;
        return Ok(bytes);
    }
    let path = Path::new(input);
    if path.is_file() {
        return fs::read(path).with_context(|| format!("cannot read '{input}'"));
    }
    Ok(input.as_bytes().to_vec())
}

pub fn write_output_text(text: &str, output_file: Option<&Path>) -> anyhow::Result<()> {
    match output_file {
        Some(path) => fs::write(path, text).with_context(|| format!("cannot write '{}'", path.display())),
        None => {
            let mut stdout = io::stdout().lock();
            stdout.write_all(text.as_bytes())?;
            stdout.write_all(b"\n")?;
            Ok(())
        }
    }
}

pub fn write_output_bytes(bytes: &[u8], output_file: &Path) -> anyhow::Result<()> {
    fs::write(output_file, bytes).with_context(|| format!("cannot write '{}'", output_file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piped_text_loses_one_line_break_and_byte_order_marks() {
        assert_eq!(clean_piped_text("a b\n"), "a b");
        assert_eq!(clean_piped_text("a b\r\n"), "a b");
        assert_eq!(clean_piped_text("a\n\n"), "a\n");
        assert_eq!(clean_piped_text("\u{feff}a"), "a");
    }

    #[test]
    fn input_file_loses_its_byte_order_mark() {
        let path = std::env::temp_dir().join(format!("devtoys-api-bom-{}.txt", std::process::id()));
        fs::write(&path, "\u{feff}{\"a\":1}").unwrap();
        let text = read_input_text(path.to_str().unwrap()).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(text, "{\"a\":1}");
    }
}
