pub mod mcp;

use std::ffi::OsString;
use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser};

/// DevBoys command line: the DevToys tools, rebuilt in Rust.
#[derive(Debug, Parser)]
#[command(name = "devboys", version)]
enum Cli {
    /// Run DevBoys as an MCP server on standard input and output, so AI assistants can use every tool
    #[command(name = "mcp")]
    Mcp(mcp::McpArgs),
    #[command(flatten)]
    Converters(tools_converters::Command),
    #[command(flatten)]
    EncodersDecoders(tools_encoders_decoders::Command),
    #[command(flatten)]
    Formatters(tools_formatters::Command),
    #[command(flatten)]
    Generators(tools_generators::Command),
    #[command(flatten)]
    Graphic(tools_graphic::Command),
    #[command(flatten)]
    Testers(tools_testers::Command),
    #[command(flatten)]
    Text(tools_text::Command),
}

/// The argument that makes the DevBoys app binary act as the command line instead of opening its window.
pub const APP_CLI_ARGUMENT: &str = "cli";

/// Runs the command line when the DevBoys app binary is started as `<app> mcp` or `<app> cli <command> ...`;
/// returns `None` when the app should open its window.
pub fn run_app_command(args: Vec<OsString>) -> Option<ExitCode> {
    match args.get(1).and_then(|arg| arg.to_str()) {
        Some("mcp") => {
            use clap::Args;
            let matches = mcp::McpArgs::augment_args(clap::Command::new("mcp"))
                .try_get_matches_from(&args[1..])
                .unwrap_or_else(|error| error.exit());
            let mcp_args = mcp::McpArgs::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
            Some(serve_mcp(vec![APP_CLI_ARGUMENT.into()], &mcp_args))
        }
        Some(APP_CLI_ARGUMENT) => {
            let mut cli_args = args;
            cli_args.remove(1);
            Some(run(cli_args))
        }
        _ => None,
    }
}

fn serve_mcp(cli_prefix: Vec<OsString>, args: &mcp::McpArgs) -> ExitCode {
    match mcp::serve(cli_prefix, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Runs a `devboys` command line; `args[0]` is the program name.
pub fn run(args: Vec<OsString>) -> ExitCode {
    let command = command();
    let args = original_style_args(&command, args, piped_input);
    let cli = match command
        .try_get_matches_from(args)
        .and_then(|matches| Cli::from_arg_matches(&matches))
    {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };
    let result = match cli {
        Cli::Mcp(args) => return serve_mcp(Vec::new(), &args),
        Cli::Converters(command) => tools_converters::run(command),
        Cli::EncodersDecoders(command) => tools_encoders_decoders::run(command),
        Cli::Formatters(command) => tools_formatters::run(command),
        Cli::Generators(command) => tools_generators::run(command),
        Cli::Graphic(command) => tools_graphic::run(command),
        Cli::Testers(command) => tools_testers::run(command),
        Cli::Text(command) => tools_text::run(command),
    };
    match result {
        // DevToys exits with the tool's code as is, so -1 reaches the shell as 255.
        Ok(code) => ExitCode::from(code.to_le_bytes()[0]),
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

/// The clap command with option values matched regardless of case, as DevToys parses enum values.
pub(crate) fn command() -> clap::Command {
    let mut command = Cli::command();
    let names: Vec<String> = command
        .get_subcommands()
        .map(|subcommand| subcommand.get_name().to_owned())
        .collect();
    for name in names {
        command = command.mut_subcommand(name, |subcommand| {
            subcommand.mut_args(|argument| {
                if argument.get_action().takes_values() {
                    argument.ignore_case(true)
                } else {
                    argument
                }
            })
        });
    }
    command
}

fn piped_input() -> Option<String> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut text = String::new();
    stdin.lock().read_to_string(&mut text).ok()?;
    Some(devtoys_api::cli::clean_piped_text(&text).to_owned())
}

/// Accepts the command lines DevToys accepts. DevToys lower-cases every command and option name and writes
/// multi-letter aliases with one dash (`-cm`), and it uses piped input as the tool's input. Names here are matched
/// regardless of case, one-dash aliases become their long form, and piped text fills `--input` when no input is
/// given (`-` still reads standard input in the tool).
fn original_style_args(
    command: &clap::Command,
    mut args: Vec<OsString>,
    piped_input: impl FnOnce() -> Option<String>,
) -> Vec<OsString> {
    let Some(subcommand) = args.get(1).and_then(|token| token.to_str()).and_then(|token| {
        command.get_subcommands().find(|candidate| {
            candidate.get_name().eq_ignore_ascii_case(token)
                || candidate
                    .get_all_aliases()
                    .any(|alias| alias.eq_ignore_ascii_case(token))
        })
    }) else {
        return args;
    };
    args[1] = subcommand.get_name().into();

    let long_name = |name: &str| {
        subcommand.get_arguments().find_map(|argument| {
            let long = argument.get_long()?;
            let matches = long.eq_ignore_ascii_case(name)
                || argument
                    .get_all_aliases()
                    .into_iter()
                    .flatten()
                    .any(|alias| alias.eq_ignore_ascii_case(name));
            matches.then(|| long.to_owned())
        })
    };
    let mut input_given = false;
    let input = subcommand.get_arguments().find(|argument| argument.get_id() == "input");
    for token in args.iter_mut().skip(2) {
        let Some(text) = token.to_str() else { continue };
        let rewritten = if let Some(option) = text.strip_prefix("--") {
            let (name, value) = option
                .split_once('=')
                .map_or((option, None), |(name, value)| (name, Some(value)));
            long_name(name).map(|long| match value {
                Some(value) => format!("--{long}={value}"),
                None => format!("--{long}"),
            })
        } else if let Some(option) = text
            .strip_prefix('-')
            .filter(|option| option.len() > 1 && option.chars().all(|c| c.is_ascii_alphabetic()))
        {
            long_name(option).map(|long| format!("--{long}"))
        } else {
            None
        };
        if let Some(rewritten) = rewritten {
            *token = rewritten.into();
        }
        let token = token.to_str().unwrap_or_default();
        input_given |= input.is_some_and(|input| {
            token == "-"
                || input
                    .get_long()
                    .is_some_and(|long| token == format!("--{long}") || token.starts_with(&format!("--{long}=")))
                || input
                    .get_short()
                    .is_some_and(|short| token.starts_with(&format!("-{short}")))
        });
    }

    if let Some(long) = input.and_then(|input| input.get_long())
        && !input_given
        && let Some(text) = piped_input()
    {
        args.push(format!("--{long}={text}").into());
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewrite(args: &[&str], piped: Option<&str>) -> Vec<String> {
        let args = args.iter().map(OsString::from).collect();
        original_style_args(&command(), args, || piped.map(str::to_owned))
            .into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect()
    }

    fn parses(args: &[&str]) -> bool {
        let args = rewrite(args, None);
        command().try_get_matches_from(args).is_ok()
    }

    #[test]
    fn accepts_lower_case_command_and_option_names() {
        assert!(parses(&[
            "devboys",
            "jsontoyaml",
            "-i",
            "{}",
            "--conversion",
            "jsonToYaml"
        ]));
        assert!(parses(&[
            "devboys",
            "lc",
            "-a",
            "x",
            "-b",
            "y",
            "--outputfile",
            "out.txt"
        ]));
    }

    #[test]
    fn accepts_one_dash_multi_letter_aliases() {
        assert_eq!(
            rewrite(&["devboys", "lc", "-a", "x", "-b", "y", "-cs", "-cm", "BOnly"], None)[6..],
            ["--casesensitive", "--comparisonmode", "BOnly"]
        );
        assert!(parses(&["devboys", "lc", "-a", "x", "-b", "y", "-cs", "-cm", "BOnly"]));
        assert!(parses(&["devboys", "date", "-i", "0", "-tz", "UTC"]));
    }

    #[test]
    fn accepts_option_values_in_any_case() {
        assert!(parses(&["devboys", "url", "-i", "x", "-c", "Encode"]));
        assert!(parses(&[
            "devboys",
            "jsontoyaml",
            "-i",
            "{}",
            "--conversion",
            "JSONTOYAML"
        ]));
    }

    #[test]
    fn piped_text_becomes_the_input_when_none_is_given() {
        assert_eq!(
            rewrite(&["devboys", "url", "-c", "encode"], Some("a b"))
                .last()
                .unwrap(),
            "--input=a b"
        );
        assert_eq!(
            rewrite(&["devboys", "url", "-i", "x"], Some("a b")).last().unwrap(),
            "x"
        );
        assert_eq!(
            rewrite(&["devboys", "url", "-i", "-"], Some("a b")).last().unwrap(),
            "-"
        );
    }

    #[test]
    fn values_that_look_like_options_are_kept() {
        assert_eq!(rewrite(&["devboys", "url", "-i", "-abc"], None).last().unwrap(), "-abc");
    }
}
