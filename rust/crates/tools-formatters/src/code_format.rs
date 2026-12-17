use std::path::Path;

use devtoys_api::{Indentation, cli};
use serde::Serialize;

/// `output` is the formatted code, or the parser's error message when `succeeded` is false.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub succeeded: bool,
}

impl From<Result<String, String>> for FormatResponse {
    fn from(result: Result<String, String>) -> Self {
        match result {
            Ok(output) => FormatResponse {
                output,
                succeeded: true,
            },
            Err(output) => FormatResponse {
                output,
                succeeded: false,
            },
        }
    }
}

/// Indent width and tab use of a pretty-printer for an indentation other than `Minified`.
/// A tab counts as four columns when lines are measured against the print width.
pub fn layout(indentation: Indentation) -> (usize, bool) {
    match indentation {
        Indentation::FourSpaces => (4, false),
        Indentation::OneTab => (4, true),
        Indentation::TwoSpaces | Indentation::Minified => (2, false),
    }
}

pub const PRINT_WIDTH: usize = 80;

/// Prints the result like the other formatter commands: the code on stdout or in `output_file`, an error on stderr.
/// Blank input exits with -1 and prints nothing.
pub fn write_cli_result(result: Result<String, String>, output_file: Option<&Path>) -> anyhow::Result<i32> {
    match result {
        Ok(output) if output.is_empty() => Ok(-1),
        Ok(output) => {
            cli::write_output_text(&output, output_file)?;
            Ok(0)
        }
        Err(message) => {
            eprintln!("{message}");
            Ok(-1)
        }
    }
}
