mod formatter;
mod keywords;
mod languages;
mod minifier;
#[cfg(test)]
mod tests;
mod tokenizer;

use std::path::PathBuf;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use formatter::FormatOptions;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "SqlFormatter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0114}'),
        strings: "SqlFormatter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
        _ => unknown_operation(op),
    }
}

/// The SQL dialects of the original tool. The variants keep the order and names of the original `SqlLanguage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "lower")]
pub enum SqlLanguage {
    #[default]
    Sql,
    Tsql,
    Spark,
    RedShift,
    PostgreSql,
    PlSql,
    N1ql,
    MySql,
    MariaDb,
    Db2,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub language: SqlLanguage,
    #[serde(default)]
    pub indentation: Indentation,
    #[serde(default)]
    pub use_leading_comma: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
}

/// The options both original tools use: uppercase keywords and one blank line between queries.
pub fn tool_options(indentation: Indentation, use_leading_comma: bool) -> FormatOptions {
    FormatOptions {
        indentation,
        uppercase: true,
        lines_between_queries: 2,
        use_leading_comma,
    }
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    let options = tool_options(request.indentation, request.use_leading_comma);
    FormatResponse {
        output: format(&request.input, request.language, &options),
    }
}

/// Formats `sql` in the given dialect, or puts it on one line without comments when the indentation is
/// `Minified`. Lines are separated by `\n`.
pub fn format(sql: &str, language: SqlLanguage, options: &FormatOptions) -> String {
    if sql.is_empty() {
        return String::new();
    }
    let tokens = language.tokenizer().tokenize(sql);
    if options.indentation == Indentation::Minified {
        return minifier::minify_tokens(sql, &tokens);
    }
    formatter::format_tokens(sql, &tokens, language, options)
}

/// Replaces the named placeholders of `sql` (such as T-SQL `@p0`) for which `value` gives a replacement.
/// Placeholders inside strings, quoted names and comments are left alone; names compare case-insensitively.
pub fn replace_placeholders(sql: &str, language: SqlLanguage, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(sql.len());
    let mut copied = 0;
    for token in language.tokenizer().tokenize(sql) {
        if token.kind != tokenizer::TokenType::Placeholder {
            continue;
        }
        if let Some(replacement) = value(token.text(sql)) {
            out.push_str(&sql[copied..token.start]);
            out.push_str(&replacement);
            copied = token.start + token.len;
        }
    }
    out.push_str(&sql[copied..]);
    out
}

/// Format or minify SQL: Standard SQL, Transact-SQL, PostgreSQL, PL/SQL, MySQL, MariaDB, Db2, Spark SQL, Redshift, N1QL.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The SQL to format, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces or OneTab; Minified puts the SQL on one line without comments.
    #[arg(long, value_parser = crate::cli_options::parse_indentation, default_value = "TwoSpaces")]
    indentation: Indentation,
    /// SQL dialect of the input.
    #[arg(long, value_enum, ignore_case = true, default_value_t)]
    language: SqlLanguage,
    /// Put commas at the start of lines.
    #[arg(
        long = "leadingComma",
        num_args = 0..=1,
        default_missing_value = "true",
        default_value_t = false,
        action = clap::ArgAction::Set
    )]
    leading_comma: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = format(
        &input,
        args.language,
        &tool_options(args.indentation, args.leading_comma),
    );
    if output.is_empty() {
        return Ok(-1);
    }
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tool_tests {
    use super::*;

    fn gui(input: &str, indentation: Indentation, use_leading_comma: bool) -> String {
        format_request(&FormatRequest {
            input: input.to_owned(),
            language: SqlLanguage::Sql,
            indentation,
            use_leading_comma,
        })
        .output
    }

    #[test]
    fn gui_blank_input_gives_empty_output() {
        for input in ["", " "] {
            assert_eq!(gui(input, Indentation::TwoSpaces, false), "");
        }
    }

    #[test]
    fn gui_indentations() {
        let input = "SELECT * FETCH FIRST 2 ROWS ONLY;";
        assert_eq!(
            gui(input, Indentation::TwoSpaces, false),
            "SELECT\n  *\nFETCH FIRST\n  2 ROWS ONLY;"
        );
        assert_eq!(
            gui(input, Indentation::FourSpaces, false),
            "SELECT\n    *\nFETCH FIRST\n    2 ROWS ONLY;"
        );
        assert_eq!(
            gui(input, Indentation::OneTab, false),
            "SELECT\n\t*\nFETCH FIRST\n\t2 ROWS ONLY;"
        );
    }

    #[test]
    fn gui_leading_comma() {
        let input = "SELECT column1, column2 FROM table";
        assert_eq!(
            gui(input, Indentation::TwoSpaces, true),
            "SELECT\n  column1\n  , column2\nFROM\n  TABLE"
        );
        assert_eq!(
            gui(input, Indentation::TwoSpaces, false),
            "SELECT\n  column1,\n  column2\nFROM\n  TABLE"
        );
    }

    #[test]
    fn gui_separates_queries_with_a_blank_line() {
        assert_eq!(
            gui("select a from b; select c from d;", Indentation::TwoSpaces, false),
            "SELECT\n  a\nFROM\n  b;\n\nSELECT\n  c\nFROM\n  d;"
        );
    }

    #[test]
    fn minified_is_one_line_without_comments() {
        // SQLite 3 (Python's sqlite3) returns the same rows for this query and its minified form.
        let input = "-- customers with orders\nSELECT c.name,   -- the name\n       COUNT(*) AS orders, \
                     'a  -- not a comment' AS literal, 5 - -1 AS six, 7-/* gap */-1 AS eight\nFROM customers c\n  \
                     /* join */ JOIN orders o ON o.customer_id = c.id\nWHERE c.name IN ('Ada', 'O''Brien')\n\
                     GROUP BY c.name\nORDER BY\n  c.name;\nSELECT 'x  y' AS z;";
        assert_eq!(
            gui(input, Indentation::Minified, false),
            "SELECT c.name,COUNT(*) AS orders,'a  -- not a comment' AS literal,5 - -1 AS six,7- -1 AS eight \
             FROM customers c JOIN orders o ON o.customer_id = c.id WHERE c.name IN ('Ada','O''Brien') \
             GROUP BY c.name ORDER BY c.name;SELECT 'x  y' AS z;"
        );
    }

    #[test]
    fn minified_keeps_optimizer_hints() {
        let output = format(
            "SELECT /*+ INDEX(e emp_idx) */ name\nFROM emp e -- all",
            SqlLanguage::PlSql,
            &tool_options(Indentation::Minified, false),
        );
        assert_eq!(output, "SELECT /*+ INDEX(e emp_idx) */ name FROM emp e");
    }

    #[test]
    fn unicode_strings_with_doubled_quotes_stay_one_token() {
        assert_eq!(
            gui("select N'O''Brien' as n", Indentation::TwoSpaces, false),
            "SELECT\n  N'O''Brien' AS n"
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "select a from b", "language": "postgreSql", "indentation": "fourSpaces", "useLeadingComma": false}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "SELECT\n    a\nFROM\n    b"}));
    }

    fn cli_args(input: &str, language: SqlLanguage, indentation: Indentation, leading_comma: bool) -> Args {
        Args {
            input: input.to_owned(),
            output_file: None,
            indentation,
            language,
            leading_comma,
        }
    }

    fn cli_output(input: &str, language: SqlLanguage, indentation: Indentation, leading_comma: bool) -> String {
        format(input, language, &tool_options(indentation, leading_comma))
    }

    #[test]
    fn cli_blank_input_returns_error_exit_code() {
        for input in ["", " "] {
            let code = run(cli_args(input, SqlLanguage::Sql, Indentation::TwoSpaces, false)).unwrap();
            assert_eq!(code, -1);
        }
    }

    #[test]
    fn cli_formats_each_language_and_indentation() {
        let cases = [
            (
                SqlLanguage::Sql,
                Indentation::TwoSpaces,
                "SELECT * FETCH FIRST 2 ROWS ONLY;",
                "SELECT\n  *\nFETCH FIRST\n  2 ROWS ONLY;",
            ),
            (
                SqlLanguage::N1ql,
                Indentation::TwoSpaces,
                "SELECT order_lines[0].productId FROM orders;",
                "SELECT\n  order_lines[0].productId\nFROM\n  orders;",
            ),
            (
                SqlLanguage::Sql,
                Indentation::FourSpaces,
                "SELECT * FETCH FIRST 2 ROWS ONLY;",
                "SELECT\n    *\nFETCH FIRST\n    2 ROWS ONLY;",
            ),
            (
                SqlLanguage::Tsql,
                Indentation::FourSpaces,
                "INSERT Customers (ID, MoneyBalance, Address, City) VALUES (12,-123.4, 'Skagen 2111','Stv');",
                "INSERT\n    Customers (ID, MoneyBalance, Address, City)\nVALUES\n    (12, -123.4, 'Skagen 2111', 'Stv');",
            ),
            (
                SqlLanguage::Sql,
                Indentation::OneTab,
                "SELECT * FETCH FIRST 2 ROWS ONLY;",
                "SELECT\n\t*\nFETCH FIRST\n\t2 ROWS ONLY;",
            ),
            (
                SqlLanguage::Db2,
                Indentation::OneTab,
                "SELECT col1 FROM tbl ORDER BY col2 DESC FETCH FIRST 20 ROWS ONLY;",
                "SELECT\n\tcol1\nFROM\n\ttbl\nORDER BY\n\tcol2 DESC\nFETCH FIRST\n\t20 ROWS ONLY;",
            ),
        ];
        for (language, indentation, input, expected) in cases {
            assert_eq!(
                cli_output(input, language, indentation, false),
                expected,
                "{language:?}"
            );
        }
    }

    #[test]
    fn cli_leading_comma() {
        let input = "SELECT column1, column2 FROM table";
        assert_eq!(
            cli_output(input, SqlLanguage::Sql, Indentation::TwoSpaces, true),
            "SELECT\n  column1\n  , column2\nFROM\n  TABLE"
        );
        assert_eq!(
            cli_output(input, SqlLanguage::Sql, Indentation::TwoSpaces, false),
            "SELECT\n  column1,\n  column2\nFROM\n  TABLE"
        );
    }

    #[test]
    fn cli_writes_output_file() {
        let path = std::env::temp_dir().join(format!("devtoys-sqlformatter-{}.sql", std::process::id()));
        let mut args = cli_args("select a from b", SqlLanguage::Sql, Indentation::TwoSpaces, false);
        args.output_file = Some(path.clone());
        assert_eq!(run(args).unwrap(), 0);
        let written = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(written, "SELECT\n  a\nFROM\n  b");
    }

    #[test]
    fn cli_parses_original_option_names() {
        use clap::Parser;

        #[derive(clap::Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }

        let cli = Cli::parse_from([
            "sqlf",
            "-i",
            "select 1",
            "--language",
            "PostgreSql",
            "--indentation",
            "four-spaces",
            "--leadingComma",
            "--outputFile",
            "out.sql",
        ]);
        assert_eq!(cli.args.language, SqlLanguage::PostgreSql);
        assert_eq!(cli.args.indentation, Indentation::FourSpaces);
        assert!(cli.args.leading_comma);
        assert_eq!(cli.args.output_file, Some(PathBuf::from("out.sql")));

        let cli = Cli::parse_from(["sqlf", "-i", "x", "--leadingComma", "false"]);
        assert!(!cli.args.leading_comma);
        assert_eq!(cli.args.language, SqlLanguage::Sql);
    }
}
