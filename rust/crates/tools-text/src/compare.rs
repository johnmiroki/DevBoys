use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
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
}
