use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use similar::{Algorithm, udiff::unified_diff as similar_unified_diff};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "TextCompare",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0115}'),
        strings: "TextCompare",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "unifiedDiff" => call(payload, |r: UnifiedDiffRequest| Ok(unified_diff(&r))),
        _ => unknown_operation(op),
    }
}

const DEFAULT_CONTEXT_LINES: usize = 3;

/// The page renders the diff itself with Monaco's diff editor; this operation exists for
/// copying or exporting the difference as text.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedDiffRequest {
    pub original: String,
    pub modified: String,
    #[serde(default)]
    pub context_lines: Option<usize>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedDiffResponse {
    /// Unified diff with `--- original` / `+++ modified` headers; empty when the texts are identical.
    pub output: String,
}

pub fn unified_diff(request: &UnifiedDiffRequest) -> UnifiedDiffResponse {
    UnifiedDiffResponse {
        output: similar_unified_diff(
            Algorithm::Myers,
            &request.original,
            &request.modified,
            request.context_lines.unwrap_or(DEFAULT_CONTEXT_LINES),
            Some(("original", "modified")),
        ),
    }
}

/// Compare two texts line by line and print a unified diff (empty output when they are identical).
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Original text, or path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    original: String,
    /// Modified text, or path to a file holding it ('-' reads stdin).
    #[arg(short, long, required = true)]
    modified: String,
    /// Number of unchanged lines shown around each change.
    #[arg(short, long = "context", default_value_t = DEFAULT_CONTEXT_LINES)]
    context_lines: usize,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(long = "outputFile")]
    output_file: Option<PathBuf>,
}

/// Prints nothing but a line break when the texts are identical. Differences are a result, not a failure, so the
/// exit code is 0 either way: MCP clients read a non-zero exit as an error.
pub fn run(args: Args) -> anyhow::Result<i32> {
    let response = unified_diff(&UnifiedDiffRequest {
        original: cli::read_input_text(&args.original)?,
        modified: cli::read_input_text(&args.modified)?,
        context_lines: Some(args.context_lines),
    });
    cli::write_output_text(&response.output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_have_no_diff() {
        let response = invoke(
            "unifiedDiff",
            serde_json::json!({"original": "a\nb\n", "modified": "a\nb\n"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": ""}));
    }

    #[test]
    fn diff_lists_changed_lines() {
        let response = unified_diff(&UnifiedDiffRequest {
            original: "a\nb\nc\n".into(),
            modified: "a\nB\nc\n".into(),
            context_lines: Some(0),
        });
        assert_eq!(response.output, "--- original\n+++ modified\n@@ -2 +2 @@\n-b\n+B\n");
    }

    /// Hunk expected from GNU `diff -U1` of the same two files (headers differ: diff prints file names and times).
    #[test]
    fn diff_with_context_matches_gnu_diff() {
        let response = unified_diff(&UnifiedDiffRequest {
            original: "1\n2\n3\n4\n5\n6\n7\n".into(),
            modified: "1\n2\nthree\n4\n5\n6\n7\n8\n".into(),
            context_lines: Some(1),
        });
        assert_eq!(
            response.output,
            "--- original\n+++ modified\n@@ -2,3 +2,3 @@\n 2\n-3\n+three\n 4\n@@ -7 +7,2 @@\n 7\n+8\n"
        );
    }
}
