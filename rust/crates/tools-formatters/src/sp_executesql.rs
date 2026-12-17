use std::path::PathBuf;
use std::sync::LazyLock;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli_options::indentation_choices;
use crate::sql_formatter::{self, SqlLanguage};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "SpExecuteSqlConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{e469}'),
        strings: "SpExecuteSqlConverter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    #[serde(default)]
    pub indentation: Indentation,
}

/// `error` is a key of the tool's strings when the input could not be converted.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertError {
    NoSpExecuteSql,
    StatementNotString,
}

impl ConvertError {
    pub fn key(self) -> &'static str {
        match self {
            ConvertError::NoSpExecuteSql => "NoSpExecuteSql",
            ConvertError::StatementNotString => "StatementNotString",
        }
    }

    fn message(self) -> &'static str {
        match self {
            ConvertError::NoSpExecuteSql => "No 'exec sp_executesql' call was found.",
            ConvertError::StatementNotString => "The statement of sp_executesql is not a string literal.",
        }
    }
}

pub fn convert_request(request: &ConvertRequest) -> ConvertResponse {
    if request.input.trim().is_empty() {
        return ConvertResponse {
            output: String::new(),
            error: None,
        };
    }
    match convert(&request.input, request.indentation) {
        Ok(output) => ConvertResponse { output, error: None },
        Err(error) => ConvertResponse {
            output: String::new(),
            error: Some(error.key().to_owned()),
        },
    }
}

/// Replaces every `exec sp_executesql N'statement', N'@p0 type, ...', @p0 = value, ...` call with its statement,
/// the parameter values written in place of the parameters, and formats the result as Transact-SQL.
/// Text around the calls, such as the `declare`/`select` lines SQL Server Profiler adds for output parameters,
/// is kept.
pub fn convert(input: &str, indentation: Indentation) -> Result<String, ConvertError> {
    let inlined = inline(input)?;
    Ok(sql_formatter::format(
        &inlined,
        SqlLanguage::Tsql,
        &sql_formatter::tool_options(indentation, false),
    ))
}

static EXEC_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bexec(?:ute)?\s+(?:(?:\[?\w+\]?)?\.(?:\[?\w+\]?)?\.)?\[?sp_executesql\]?").unwrap()
});

static NAMED_ARGUMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(@[\w@#$]+)\s*=([^=][\s\S]*)$").unwrap());

static OUTPUT_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+(?:output|out|readonly)$").unwrap());

pub fn inline(input: &str) -> Result<String, ConvertError> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut found = false;
    while let Some(call) = EXEC_CALL.find(rest) {
        found = true;
        out.push_str(&rest[..call.start()]);
        let (arguments, consumed) = read_arguments(&rest[call.end()..]);
        out.push_str(&inline_call(&arguments)?);
        rest = &rest[call.end() + consumed..];
    }
    if !found {
        return Err(ConvertError::NoSpExecuteSql);
    }
    out.push_str(rest);
    Ok(out)
}

struct Parameter {
    name: String,
    data_type: String,
}

fn inline_call(arguments: &[String]) -> Result<String, ConvertError> {
    let mut statement = None;
    let mut definitions = None;
    let mut named_values = Vec::new();
    let mut positional_values = Vec::new();
    for (index, argument) in arguments.iter().enumerate() {
        let (name, value) = match NAMED_ARGUMENT.captures(argument) {
            Some(captures) => (Some(captures[1].to_owned()), captures[2].trim().to_owned()),
            None => (None, argument.clone()),
        };
        let value = OUTPUT_SUFFIX.replace(&value, "").into_owned();
        match name.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("@stmt") => statement = Some(value),
            Some("@params") => definitions = Some(value),
            Some(_) => named_values.push((name.unwrap_or_default(), value)),
            None if index == 0 => statement = Some(value),
            None if index == 1 => definitions = Some(value),
            None => positional_values.push(value),
        }
    }
    let statement = statement
        .as_deref()
        .and_then(unquote)
        .ok_or(ConvertError::StatementNotString)?;
    let parameters = definitions
        .as_deref()
        .and_then(unquote)
        .map(|text| parse_definitions(&text))
        .unwrap_or_default();
    let mut values: Vec<(String, String)> = parameters
        .iter()
        .zip(positional_values)
        .map(|(parameter, value)| (parameter.name.clone(), value))
        .collect();
    values.extend(named_values);
    let literal = |name: &str| -> Option<String> {
        let (_, value) = values.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        let data_type = parameters
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map_or("", |p| p.data_type.as_str());
        Some(as_literal(value, data_type))
    };
    Ok(sql_formatter::replace_placeholders(
        &statement,
        SqlLanguage::Tsql,
        literal,
    ))
}

/// Reads the comma-separated arguments of the call. They end at a `;`, or at a line break or `go` that is not
/// followed by another comma.
fn read_arguments(text: &str) -> (Vec<String>, usize) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut arguments = Vec::new();
    let mut i = 0;
    loop {
        while i < chars.len() && chars[i].1.is_whitespace() {
            i += 1;
        }
        let start = i;
        let mut depth = 0i32;
        while i < chars.len() {
            match chars[i].1 {
                '\'' => i = skip_string(&chars, i),
                '[' => i = skip_until(&chars, i, ']'),
                '(' => {
                    depth += 1;
                    i += 1;
                }
                ')' => {
                    depth -= 1;
                    i += 1;
                }
                ',' | ';' | '\n' | '\r' if depth <= 0 => break,
                _ => i += 1,
            }
        }
        let end_byte = chars.get(i).map_or(text.len(), |c| c.0);
        let start_byte = chars.get(start).map_or(text.len(), |c| c.0);
        let argument = text[start_byte..end_byte].trim();
        if !argument.is_empty() {
            arguments.push(argument.to_owned());
        }
        let mut j = i;
        while j < chars.len() && chars[j].1.is_whitespace() {
            j += 1;
        }
        if chars.get(j).is_some_and(|c| c.1 == ',') {
            i = j + 1;
            continue;
        }
        if chars.get(i).is_some_and(|c| c.1 == ';') {
            i += 1;
        }
        return (arguments, chars.get(i).map_or(text.len(), |c| c.0));
    }
}

fn skip_string(chars: &[(usize, char)], start: usize) -> usize {
    let mut j = start + 1;
    while j < chars.len() {
        if chars[j].1 == '\'' {
            if chars.get(j + 1).is_some_and(|c| c.1 == '\'') {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    chars.len()
}

fn skip_until(chars: &[(usize, char)], start: usize, end: char) -> usize {
    (start + 1..chars.len())
        .find(|&j| chars[j].1 == end)
        .map_or(chars.len(), |j| j + 1)
}

/// The text of a `'...'` or `N'...'` literal with its doubled quotes undone.
fn unquote(literal: &str) -> Option<String> {
    let literal = literal.trim();
    let body = literal
        .strip_prefix(['N', 'n'])
        .unwrap_or(literal)
        .strip_prefix('\'')?
        .strip_suffix('\'')?;
    Some(body.replace("''", "'"))
}

fn parse_definitions(text: &str) -> Vec<Parameter> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for &(index, c) in &chars {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .filter_map(|part| {
            let part = OUTPUT_SUFFIX.replace(part.trim(), "").into_owned();
            let (name, data_type) = part.split_once(char::is_whitespace).unwrap_or((&part, ""));
            name.starts_with('@').then(|| Parameter {
                name: name.to_owned(),
                data_type: data_type.trim().to_ascii_lowercase(),
            })
        })
        .collect()
}

const CHARACTER_TYPES: &[&str] = &["char", "varchar", "text", "uniqueidentifier", "xml"];
const UNICODE_TYPES: &[&str] = &["nchar", "nvarchar", "ntext"];
const DATE_TYPES: &[&str] = &[
    "date",
    "time",
    "datetime",
    "datetime2",
    "smalldatetime",
    "datetimeoffset",
];

/// Profiler writes values as literals already (`N'text'`, `'2024-01-31 10:00:00'`, `NULL`, `0x1F`); they are kept.
/// A bare value for a character or date parameter is quoted, with `N` for Unicode types.
fn as_literal(value: &str, data_type: &str) -> String {
    let base_type = data_type
        .split(|c: char| c == '(' || c.is_whitespace())
        .next()
        .unwrap_or("")
        .trim_matches(['[', ']']);
    let is_quoted = value.starts_with('\'') || value.starts_with("N'") || value.starts_with("n'");
    let is_bare = !is_quoted && !value.eq_ignore_ascii_case("null") && !value.starts_with('@');
    if is_bare && UNICODE_TYPES.contains(&base_type) {
        return format!("N'{}'", value.replace('\'', "''"));
    }
    if is_bare && (CHARACTER_TYPES.contains(&base_type) || DATE_TYPES.contains(&base_type)) {
        return format!("'{}'", value.replace('\'', "''"));
    }
    value.to_owned()
}

/// Convert SQL Server Profiler `exec sp_executesql N'...', N'@p0 int', @p0=1` calls into the Transact-SQL
/// statement with the parameter values inlined, formatted.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The sp_executesql call, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces or OneTab; Minified puts the statement on one line without comments.
    #[arg(long, value_parser = indentation_choices(), ignore_case = true, default_value = "TwoSpaces")]
    indentation: Indentation,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match convert(&input, args.indentation) {
        Ok(output) if output.is_empty() => Ok(-1),
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(error) => {
            eprintln!("{}", error.message());
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inlines_the_example_from_the_feature_request() {
        // DevToys issue #936: the input and the expected statement are quoted from the issue.
        let input = "exec sp_executesql N'SELECT\ndtb.collation_name AS [Collation],\ndtb.name AS [DatabaseName2]\n\
                     FROM\nmaster.sys.databases AS dtb\nWHERE\n(dtb.name=@_msparam_0)',\
                     N'@_msparam_0 nvarchar(4000)',@_msparam_0=N'master'";
        assert_eq!(
            inline(input).unwrap(),
            "SELECT\ndtb.collation_name AS [Collation],\ndtb.name AS [DatabaseName2]\nFROM\nmaster.sys.databases AS dtb\n\
             WHERE\n(dtb.name=N'master')"
        );
        assert_eq!(
            convert(input, Indentation::TwoSpaces).unwrap(),
            "SELECT\n  dtb.collation_name AS [Collation],\n  dtb.name AS [DatabaseName2]\nFROM\n  \
             master.sys.databases AS dtb\nWHERE\n  (dtb.name = N'master')"
        );
    }

    #[test]
    fn inlines_the_examples_from_the_sp_executesql_documentation() {
        // Microsoft Learn, sp_executesql (Transact-SQL), examples A and the Azure Synapse example.
        let example_a = "EXECUTE sp_executesql N'SELECT * FROM AdventureWorks2022.HumanResources.Employee\n    \
                         WHERE BusinessEntityID = @level', N'@level TINYINT', @level = 109;";
        assert_eq!(
            inline(example_a).unwrap(),
            "SELECT * FROM AdventureWorks2022.HumanResources.Employee\n    WHERE BusinessEntityID = 109"
        );
        let synapse = "EXECUTE sp_executesql\n    N'SELECT * FROM AdventureWorksPDW2012.dbo.DimEmployee WHERE EmployeeKey = \
                       @level',\n    N'@level TINYINT;',\n    @level = 109;";
        assert_eq!(
            inline(synapse).unwrap(),
            "SELECT * FROM AdventureWorksPDW2012.dbo.DimEmployee WHERE EmployeeKey = 109"
        );
        let with_variables =
            "EXECUTE sp_executesql\n    @SQLString,\n    @ParmDefinition,\n    @BusinessEntityID = @IntVariable;";
        assert_eq!(inline(with_variables), Err(ConvertError::StatementNotString));
    }

    #[test]
    fn keeps_profiler_output_parameters_and_literal_values() {
        let input = "declare @p3 int\nset @p3=NULL\nexec sp_executesql N'SELECT @cnt = COUNT(*) FROM Orders WHERE \
                     Name = @name AND Placed >= @from AND Note = ''@name'' AND Id IN (@p1, @p10)',N'@name nvarchar(50),\
                     @from datetime,@p1 int,@p10 int,@cnt int output',@name=N'O''Brien',@from='2024-01-31 10:00:00',\
                     @p1=1,@p10=NULL,@cnt=@p3 output\nselect @p3";
        assert_eq!(
            inline(input).unwrap(),
            "declare @p3 int\nset @p3=NULL\nSELECT @p3 = COUNT(*) FROM Orders WHERE Name = N'O''Brien' AND \
             Placed >= '2024-01-31 10:00:00' AND Note = '@name' AND Id IN (1, NULL)\nselect @p3"
        );
    }

    #[test]
    fn named_statement_and_positional_values() {
        assert_eq!(
            inline("EXEC sp_executesql @stmt = N'SELECT @a + @b', @params = N'@a int, @b int', 1, 2").unwrap(),
            "SELECT 1 + 2"
        );
        assert_eq!(inline("exec sp_executesql N'select 1'").unwrap(), "select 1");
    }

    #[test]
    fn quotes_bare_values_of_character_and_date_parameters() {
        assert_eq!(
            inline(
                "exec sp_executesql N'select @s, @u, @d, @n', N'@s varchar(10), @u nvarchar(5), @d date, @n int', \
                    @s = abc, @u = x, @d = 20240131, @n = 5"
            )
            .unwrap(),
            "select 'abc', N'x', '20240131', 5"
        );
    }

    #[test]
    fn input_without_a_call_is_an_error_key() {
        let response = convert_request(&ConvertRequest {
            input: "select 1".into(),
            indentation: Indentation::TwoSpaces,
        });
        assert_eq!(response.error.as_deref(), Some("NoSpExecuteSql"));
    }
}
