use std::collections::HashSet;
use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::text::{NEW_LINE, to_lines, to_upper_str};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ListCompare",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0137}'),
        strings: "ListCompare",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "compare" => call(payload, |r: CompareRequest| Ok(compare_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
#[value(rename_all = "verbatim")]
pub enum ListComparisonMode {
    /// Lines present in both A and B.
    #[default]
    AInterB,
    /// Lines present in A or B.
    AUnionB,
    /// Lines present in A but not in B.
    AOnly,
    /// Lines present in B but not in A.
    BOnly,
}

impl ListComparisonMode {
    /// The resource key the original shows as the title of the result.
    pub fn resource_key(self) -> &'static str {
        match self {
            ListComparisonMode::AInterB => "AInterB",
            ListComparisonMode::AUnionB => "AUnionB",
            ListComparisonMode::AOnly => "AOnly",
            ListComparisonMode::BOnly => "BOnly",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareRequest {
    pub list_a: String,
    pub list_b: String,
    pub case_sensitive: bool,
    pub comparison_mode: ListComparisonMode,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompareResponse {
    /// The resulting lines, joined with the platform line break.
    pub output: String,
    /// Resource key of the result title, for example `AInterB`.
    pub title: &'static str,
}

fn compare_request(request: &CompareRequest) -> CompareResponse {
    CompareResponse {
        output: compare(
            &request.list_a,
            &request.list_b,
            request.case_sensitive,
            request.comparison_mode,
        ),
        title: request.comparison_mode.resource_key(),
    }
}

/// Lines are distinct in the result and keep their order and casing of first appearance.
pub fn compare(list_a: &str, list_b: &str, case_sensitive: bool, mode: ListComparisonMode) -> String {
    let key = |line: &str| {
        if case_sensitive {
            line.to_owned()
        } else {
            to_upper_str(line)
        }
    };
    let lines_a = to_lines(list_a);
    let lines_b = to_lines(list_b);
    let keys = |lines: &[&str]| lines.iter().map(|line| key(line)).collect::<HashSet<_>>();

    let candidates: Box<dyn Iterator<Item = &str>> = match mode {
        ListComparisonMode::AInterB => {
            let set_b = keys(&lines_b);
            Box::new(lines_a.into_iter().filter(move |line| set_b.contains(&key(line))))
        }
        ListComparisonMode::AUnionB => Box::new(lines_a.into_iter().chain(lines_b)),
        ListComparisonMode::AOnly => {
            let set_b = keys(&lines_b);
            Box::new(lines_a.into_iter().filter(move |line| !set_b.contains(&key(line))))
        }
        ListComparisonMode::BOnly => {
            let set_a = keys(&lines_a);
            Box::new(lines_b.into_iter().filter(move |line| !set_a.contains(&key(line))))
        }
    };

    let mut seen = HashSet::new();
    candidates
        .filter(|line| seen.insert(key(line)))
        .collect::<Vec<_>>()
        .join(NEW_LINE)
}

/// Compare two lists.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Path of the first list to compare.
    #[arg(short = 'a', long = "filea")]
    file_a: PathBuf,
    /// Path of the second list to compare.
    #[arg(short = 'b', long = "fileb")]
    file_b: PathBuf,
    /// Path to a file to get compared list (display if empty).
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Case sensitive comparison.
    #[arg(
        long = "casesensitive",
        alias = "cs",
        num_args = 0..=1,
        default_value_t = false,
        default_missing_value = "true",
        action = clap::ArgAction::Set
    )]
    case_sensitive: bool,
    /// Comparison mode (AInterB, AUnionB, AOnly, BOnly).
    #[arg(
        long = "comparisonmode",
        alias = "cm",
        value_enum,
        default_value_t,
        ignore_case = true
    )]
    comparison_mode: ListComparisonMode,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    if !args.file_a.is_file() {
        eprintln!("fileA :Input file selected doesn't exist");
        return Ok(-1);
    }
    if !args.file_b.is_file() {
        eprintln!("fileB :Input file selected doesn't exist");
        return Ok(-1);
    }
    let list_a = cli::read_input_text(&args.file_a.to_string_lossy())?;
    let list_b = cli::read_input_text(&args.file_b.to_string_lossy())?;
    let output = compare(&list_a, &list_b, args.case_sensitive, args.comparison_mode);
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ListComparisonMode::*;

    fn check(case_sensitive: bool, mode: ListComparisonMode, cases: &[(&str, &str, &str)]) {
        for &(list_a, list_b, expected) in cases {
            assert_eq!(
                compare(list_a, list_b, case_sensitive, mode),
                expected.replace('\n', NEW_LINE),
                "{list_a:?} {list_b:?}"
            );
        }
    }

    #[test]
    fn compare_with_multiple_separators() {
        check(
            true,
            AInterB,
            &[
                ("A\nBa\nC\nC", "Ba\nC\nD", "Ba\nC"),
                ("A\rBa\rC\rC", "Ba\rC\rD", "Ba\nC"),
                ("A\r\nBa\r\nC\r\nC", "Ba\r\nC\r\nD", "Ba\nC"),
                ("A\r\nBa\nC\nC", "Ba\nC\r\nD", "Ba\nC"),
            ],
        );
    }

    #[test]
    fn a_inter_b_case_insensitive() {
        check(
            false,
            AInterB,
            &[
                ("A\nBa\nC\nBa", "BA\nC\nD", "Ba\nC"),
                ("A\nb\nC", "B\nC\nD", "b\nC"),
                ("A\nB\nC", "D\nE\nF", ""),
                ("A\nB\nC", "", ""),
                ("", "A\nB\nC", ""),
            ],
        );
    }

    #[test]
    fn a_inter_b_case_sensitive() {
        check(
            true,
            AInterB,
            &[
                ("A\nBa\nC\nC", "Ba\nC\nD", "Ba\nC"),
                ("A\nb\nC", "B\nC\nD", "C"),
                ("A\nB\nC", "D\nE\nF", ""),
                ("A\nb\nC", "", ""),
                ("", "A\nb\nC", ""),
            ],
        );
    }

    #[test]
    fn a_union_b_case_insensitive() {
        check(
            false,
            AUnionB,
            &[
                ("A\nBa\nC\nBa", "BA\nC\nD", "A\nBa\nC\nD"),
                ("A\nb\nC", "B\nC\nD", "A\nb\nC\nD"),
                ("A\nB\nC", "D\nE\nF", "A\nB\nC\nD\nE\nF"),
                ("A\nB\nC", "", "A\nB\nC\n"),
                ("", "A\nB\nC", "\nA\nB\nC"),
            ],
        );
    }

    #[test]
    fn a_union_b_case_sensitive() {
        check(
            true,
            AUnionB,
            &[
                ("A\nBa\nC\nBa", "BA\nC\nD", "A\nBa\nC\nBA\nD"),
                ("A\nb\nC", "B\nC\nD", "A\nb\nC\nB\nD"),
                ("A\nB\nC", "D\nE\nF", "A\nB\nC\nD\nE\nF"),
                ("A\nB\nC", "", "A\nB\nC\n"),
                ("", "A\nB\nC", "\nA\nB\nC"),
            ],
        );
    }

    #[test]
    fn a_only_case_insensitive() {
        check(
            false,
            AOnly,
            &[
                ("A\nBa\nC\nc", "Ba\nC\nD", "A"),
                ("A\nb\nC", "B\nC\nD", "A"),
                ("A\nB\nC", "D\nE\nF", "A\nB\nC"),
                ("A\nb\nC", "", "A\nb\nC"),
                ("", "A\nb\nC", ""),
            ],
        );
    }

    #[test]
    fn a_only_case_sensitive() {
        check(
            true,
            AOnly,
            &[
                ("A\nBa\nC\nc", "Ba\nC\nD", "A\nc"),
                ("A\nb\nC", "B\nC\nD", "A\nb"),
                ("A\nB\nC", "D\nE\nF", "A\nB\nC"),
                ("A\nb\nC", "", "A\nb\nC"),
                ("", "A\nb\nC", ""),
            ],
        );
    }

    #[test]
    fn b_only_case_insensitive() {
        check(
            false,
            BOnly,
            &[
                ("A\nBa\nC\nc", "Ba\nC\nD", "D"),
                ("A\nb\nC", "B\nC\nD", "D"),
                ("A\nB\nC", "D\nE\nF", "D\nE\nF"),
                ("A\nb\nC", "", ""),
                ("", "A\nb\nC", "A\nb\nC"),
            ],
        );
    }

    #[test]
    fn b_only_case_sensitive() {
        check(
            true,
            BOnly,
            &[
                ("A\nBa\nC\nc", "Ba\nC\nD", "D"),
                ("A\nb\nC", "B\nC\nD", "B\nD"),
                ("A\nB\nC", "D\nE\nF", "D\nE\nF"),
                ("A\nb\nC", "", ""),
                ("", "A\nb\nC", "A\nb\nC"),
            ],
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "compare",
            serde_json::json!({"listA": "a\nb", "listB": "B\nc", "caseSensitive": false, "comparisonMode": "aOnly"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "a", "title": "AOnly"}));
    }

    #[test]
    fn cli_reads_both_files() {
        let dir = std::env::temp_dir().join(format!("tools-text-list-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, out) = (dir.join("a.txt"), dir.join("b.txt"), dir.join("out.txt"));
        std::fs::write(&a, "x\ny").unwrap();
        std::fs::write(&b, "y\nz").unwrap();

        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let path = |p: &PathBuf| p.to_str().unwrap().to_owned();
        let cli = Cli::try_parse_from([
            "lc".to_owned(),
            "-a".to_owned(),
            path(&a),
            "-b".to_owned(),
            path(&b),
            "--cm".to_owned(),
            "bonly".to_owned(),
            "--casesensitive".to_owned(),
            "-o".to_owned(),
            path(&out),
        ])
        .unwrap();
        assert!(cli.args.case_sensitive);
        assert_eq!(run(cli.args).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "z");

        let cli = Cli::try_parse_from(["lc", "-a", "x", "-b", "y", "--cs", "false"]).unwrap();
        assert!(!cli.args.case_sensitive);
        assert_eq!(run(cli.args).unwrap(), -1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ignores_case_with_one_to_one_upper_case_mapping() {
        check(false, AInterB, &[("Ǆ\nß", "ǅ\nSS", "Ǆ"), ("Straße", "STRASSE", "")]);
        check(true, AInterB, &[("a\u{2028}b\u{85}c", "c", "c")]);
    }

    #[derive(clap::Parser)]
    struct OriginalCli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_drops_utf8_bom_of_list_files() {
        use clap::Parser;
        let dir = std::env::temp_dir().join(format!("tools-text-list-compare-bom-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, out) = (dir.join("a.txt"), dir.join("b.txt"), dir.join("out.txt"));
        std::fs::write(&a, "\u{feff}B\nA").unwrap();
        std::fs::write(&b, "B").unwrap();
        let cli = OriginalCli::try_parse_from([
            "lc",
            "-a",
            a.to_str().unwrap(),
            "-b",
            b.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .unwrap();
        assert_eq!(run(cli.args).unwrap(), 0);
        let output = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(output, "B");
    }
}
