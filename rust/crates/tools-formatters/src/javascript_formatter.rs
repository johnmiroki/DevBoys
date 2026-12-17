use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use dprint_plugin_typescript::configuration::{ConfigurationBuilder, QuoteStyle, UseBraces};
use dprint_plugin_typescript::{FormatMemory, FormatTextOptions};
use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_minifier::{CompressOptions, MangleOptions, Minifier, MinifierOptions};
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde::Deserialize;
use serde_json::Value;

use crate::cli_options::indentation_choices;
use crate::code_format::{FormatResponse, PRINT_WIDTH, layout, write_cli_result};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JavaScriptFormatter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{e50c}'),
        strings: "JavaScriptFormatter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| {
            Ok(FormatResponse::from(format(&r.input, r.language, r.indentation)))
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "lower")]
pub enum ScriptLanguage {
    /// JavaScript, including JSX.
    #[default]
    JavaScript,
    /// TypeScript, including TSX.
    TypeScript,
}

impl ScriptLanguage {
    fn extension(self) -> &'static str {
        match self {
            ScriptLanguage::JavaScript => "js",
            ScriptLanguage::TypeScript => "ts",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub language: ScriptLanguage,
    #[serde(default)]
    pub indentation: Indentation,
}

/// Beautifies with dprint's TypeScript formatter, or minifies with the oxc minifier when `indentation` is `Minified`.
/// Blank input gives empty output.
pub fn format(input: &str, language: ScriptLanguage, indentation: Indentation) -> Result<String, String> {
    if input.trim().is_empty() {
        return Ok(String::new());
    }
    match indentation {
        Indentation::Minified => minify(input, language),
        _ => beautify(input, language, indentation),
    }
}

pub fn beautify(input: &str, language: ScriptLanguage, indentation: Indentation) -> Result<String, String> {
    let (indent_width, use_tabs) = layout(indentation);
    let config = ConfigurationBuilder::new()
        .line_width(PRINT_WIDTH as u32)
        .indent_width(indent_width as u8)
        .use_tabs(use_tabs)
        .quote_style(QuoteStyle::PreferDouble)
        .use_braces(UseBraces::Maintain)
        .function_expression_space_after_function_keyword(true)
        .build();
    let memory = FormatMemory::new();
    let path = PathBuf::from(format!("input.{}", language.extension()));
    let formatted = dprint_plugin_typescript::format_text(FormatTextOptions {
        path: &path,
        extension: None,
        text: input,
        config: &config,
        external_formatter: None,
        memory: &memory,
    })
    .map_err(|e| e.to_string())?;
    let text = formatted.unwrap_or_else(|| input.to_owned());
    Ok(text.trim_end_matches('\n').to_owned())
}

/// Compresses and mangles like terser's defaults: names declared at the top level of a script stay as they are,
/// because other scripts can reach them.
pub fn minify(input: &str, language: ScriptLanguage) -> Result<String, String> {
    let allocator = Allocator::default();
    let source_type = match language {
        ScriptLanguage::JavaScript => SourceType::unambiguous().with_jsx(true),
        ScriptLanguage::TypeScript => SourceType::ts().with_jsx(true),
    };
    let parsed = Parser::new(&allocator, input, source_type).parse();
    if let Some(error) = parsed.diagnostics.errors().next() {
        let offset = error.labels.first().map_or(0, |label| label.offset() as usize);
        let (line, column) = line_column(input, offset);
        return Err(format!("{error} (line {line}, column {column})"));
    }
    let mut program = parsed.program;
    let options = MinifierOptions {
        mangle: Some(MangleOptions {
            top_level: Some(false),
            ..MangleOptions::default()
        }),
        mangle_properties: None,
        compress: Some(CompressOptions::smallest()),
    };
    let minified = Minifier::new(options).minify(&allocator, &mut program);
    let code = Codegen::new()
        .with_options(CodegenOptions::minify())
        .with_scoping(minified.scoping)
        .with_private_member_mappings(minified.class_private_mappings)
        .build(&program)
        .code;
    Ok(code.trim_end_matches('\n').to_owned())
}

/// One-based line and column of a byte offset, the column counted in characters.
pub fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, column)
}

/// Beautify or minify JavaScript and TypeScript (JSX and TSX included).
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The JavaScript or TypeScript code, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces or OneTab to beautify; Minified to minify.
    #[arg(long, value_parser = indentation_choices(), ignore_case = true, default_value = "TwoSpaces")]
    indentation: Indentation,
    /// Language of the code.
    #[arg(long, value_enum, ignore_case = true, default_value_t)]
    language: ScriptLanguage,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    write_cli_result(
        format(&input, args.language, args.indentation),
        args.output_file.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../testdata/web_formatters/", $name))
        };
    }

    #[test]
    fn beautifies_javascript_like_prettier() {
        // Expected outputs: prettier 3.10.3 with its defaults, and with --tab-width 4.
        let input = fixture!("beautify.js");
        assert_eq!(
            format(input, ScriptLanguage::JavaScript, Indentation::TwoSpaces).unwrap(),
            fixture!("beautify.js.prettier").trim_end()
        );
        assert_eq!(
            format(input, ScriptLanguage::JavaScript, Indentation::FourSpaces).unwrap(),
            fixture!("beautify.js.prettier4").trim_end()
        );
    }

    #[test]
    fn beautifies_typescript_like_prettier() {
        // Expected output: prettier 3.10.3.
        assert_eq!(
            format(
                fixture!("beautify.ts"),
                ScriptLanguage::TypeScript,
                Indentation::TwoSpaces
            )
            .unwrap(),
            fixture!("beautify.ts.prettier").trim_end()
        );
    }

    #[test]
    fn minifies_like_terser() {
        // Expected output: terser 5.51.4 `-c -m`.
        assert_eq!(
            format(fixture!("minify.js"), ScriptLanguage::JavaScript, Indentation::Minified).unwrap(),
            fixture!("minify.js.terser").trim_end()
        );
    }

    #[test]
    fn minifying_a_script_keeps_its_global_names() {
        // terser 5.51.4 `-c -m` also keeps `greet`, `people` and the unused `unused`; node 26 prints the same
        // output for this minified code as for the original.
        let input = "function greet(name, greeting) { const message = greeting + ', ' + name; console.log(message); }\n\
                     var people = ['Ada'];\nfor (const p of people) greet(p, 'Hello');\nfunction unused() { return 42 }";
        let minified = format(input, ScriptLanguage::JavaScript, Indentation::Minified).unwrap();
        assert!(!minified.contains('\n'));
        for kept in ["function greet(", "people=[", "function unused(){return 42}"] {
            assert!(minified.contains(kept), "{kept} missing from {minified}");
        }
        assert!(!minified.contains("greeting"), "locals are mangled: {minified}");
    }

    #[test]
    fn reports_syntax_errors_with_their_position() {
        // node 26 `--check` points at line 2, column 9 for the same input.
        let error = format(
            "let a = 1;\nlet b = ;\n",
            ScriptLanguage::JavaScript,
            Indentation::Minified,
        )
        .unwrap_err();
        assert!(error.ends_with("(line 2, column 9)"), "{error}");
        let error = format(
            "let a = 1;\nlet b = ;\n",
            ScriptLanguage::JavaScript,
            Indentation::TwoSpaces,
        )
        .unwrap_err();
        assert!(error.contains(":2:9"), "{error}");
    }

    #[test]
    fn blank_input_gives_empty_output() {
        assert_eq!(
            format("  \n", ScriptLanguage::JavaScript, Indentation::TwoSpaces),
            Ok(String::new())
        );
    }

    #[test]
    fn invoke_takes_camel_case_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "let a = 1 + 2;", "language": "javaScript", "indentation": "minified"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "let a=3;", "succeeded": true}));
    }

    #[test]
    fn cli_parses_language_and_indentation() {
        use clap::Parser;

        #[derive(clap::Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }

        let cli = Cli::parse_from([
            "jsf",
            "-i",
            "x",
            "--language",
            "TypeScript",
            "--indentation",
            "Minified",
        ]);
        assert_eq!(cli.args.language, ScriptLanguage::TypeScript);
        assert_eq!(cli.args.indentation, Indentation::Minified);
    }
}
