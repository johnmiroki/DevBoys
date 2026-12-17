//! Builds clap subcommands at runtime from the plugins' `cli-commands` declarations, and runs a parsed
//! command: the host resolves files and stdin, the plugin computes, the host writes the outputs.

use std::io::{Read, Write};
use std::path::{Component as PathComponent, Path, PathBuf};

use anyhow::{Result, bail};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::{Map, Value, json};

use crate::{CliCommand, InputFile, OptionType, PluginInstance};

/// `translate` maps a plugin string key (help, about) to display text.
pub fn subcommand(declaration: &CliCommand, translate: impl Fn(&str) -> String) -> Command {
    let mut command = Command::new(declaration.name.clone())
        .about(translate(&declaration.about))
        .visible_aliases(declaration.aliases.clone());
    for option in &declaration.options {
        let mut arg = Arg::new(option.long.clone())
            .long(option.long.clone())
            .help(translate(&option.help))
            .required(option.required);
        if let Some(short) = option.short {
            arg = arg.short(short);
        }
        arg = match &option.kind {
            OptionType::Flag => arg
                .num_args(0..=1)
                .default_missing_value("true")
                .value_parser(clap::value_parser!(bool))
                .action(ArgAction::Set),
            OptionType::Integer => arg.value_parser(clap::value_parser!(i64)),
            OptionType::Choice(values) => arg.value_parser(clap::builder::PossibleValuesParser::new(values.clone())),
            OptionType::Text
            | OptionType::TextOrFile
            | OptionType::InputFile
            | OptionType::OutputFile
            | OptionType::OutputDirectory => arg,
        };
        if option.multiple {
            arg = arg.action(ArgAction::Append);
        }
        if let Some(default) = &option.default_value {
            arg = arg.default_value(default.clone());
        }
        command = command.arg(arg);
    }
    command
}

pub struct CliRun {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub written: Vec<PathBuf>,
}

pub fn run(
    plugin: &mut PluginInstance,
    declaration: &CliCommand,
    matches: &ArgMatches,
    stdin: &mut dyn Read,
) -> Result<CliRun> {
    let mut args = Map::new();
    let mut files = Vec::new();
    let mut output_file = None;
    let mut output_directory = None;
    let mut first_input_directory = None;
    for option in &declaration.options {
        let name = option.long.as_str();
        let value = match &option.kind {
            OptionType::Flag => matches.get_one::<bool>(name).map(|v| json!(v)),
            OptionType::Integer => matches.get_one::<i64>(name).map(|v| json!(v)),
            OptionType::Text | OptionType::Choice(_) => matches.get_one::<String>(name).map(|v| json!(v)),
            OptionType::TextOrFile => match matches.get_one::<String>(name) {
                Some(value) => Some(json!(read_text_or_file(value, stdin)?)),
                None => None,
            },
            OptionType::InputFile => match matches.get_one::<String>(name) {
                Some(path) => {
                    let path = std::path::absolute(path)?;
                    first_input_directory.get_or_insert(path.parent().map(Path::to_path_buf).unwrap_or_default());
                    files.push(InputFile::open(&path)?);
                    Some(json!({ "file": files.len() - 1 }))
                }
                None => None,
            },
            OptionType::OutputFile => {
                output_file = matches.get_one::<String>(name).map(PathBuf::from);
                None
            }
            OptionType::OutputDirectory => {
                output_directory = matches.get_one::<String>(name).map(PathBuf::from);
                None
            }
        };
        if let Some(value) = value {
            args.insert(name.to_owned(), value);
        }
    }

    let result = plugin.run_cli(&declaration.name, &Value::Object(args), files)?;
    let mut run = CliRun { exit_code: result.exit_code, stdout: String::new(), stderr: result.stderr, written: vec![] };
    match &output_file {
        Some(path) if !result.stdout.is_empty() => {
            std::fs::write(path, &result.stdout)?;
            run.written.push(path.clone());
        }
        _ => run.stdout = result.stdout,
    }
    for output in result.outputs {
        let path = match (&output.name, &output_file) {
            (None, Some(path)) => path.clone(),
            (None, None) => {
                std::io::stdout().write_all(&output.bytes)?;
                continue;
            }
            (Some(name), _) => {
                let directory = output_directory
                    .clone()
                    .or_else(|| first_input_directory.clone())
                    .unwrap_or_else(|| PathBuf::from("."));
                directory.join(safe_file_name(name)?)
            }
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, output.bytes)?;
        run.written.push(path);
    }
    Ok(run)
}

/// DevToys' `--input`: "-" reads stdin, an existing file is read, anything else is the text itself.
fn read_text_or_file(value: &str, stdin: &mut dyn Read) -> Result<String> {
    if value == "-" {
        let mut text = String::new();
        stdin.read_to_string(&mut text)?;
        return Ok(text);
    }
    let path = Path::new(value);
    if path.is_file() {
        return Ok(std::fs::read_to_string(path)?);
    }
    Ok(value.to_owned())
}

/// A plugin names its outputs; it must not be able to write outside the output directory.
fn safe_file_name(name: &str) -> Result<&str> {
    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(PathComponent::Normal(_)), None) => Ok(name),
        _ => bail!("plugin output name '{name}' is not a plain file name"),
    }
}

#[cfg(test)]
mod tests {
    use super::safe_file_name;

    #[test]
    fn output_names_cannot_escape_the_directory() {
        assert!(safe_file_name("picture-protanopia.png").is_ok());
        for name in ["../x.png", "/etc/passwd", "a/b.png", "..", ""] {
            assert!(safe_file_name(name).is_err(), "{name}");
        }
    }
}
