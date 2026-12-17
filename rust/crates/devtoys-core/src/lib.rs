pub mod detection;

use devtoys_api::{GroupInfo, ToolEntry, ToolError, ToolInfo, ToolResult};
use serde_json::Value;

const GROUPS: [(GroupInfo, &[ToolEntry]); 7] = [
    (tools_converters::GROUP, tools_converters::TOOLS),
    (tools_encoders_decoders::GROUP, tools_encoders_decoders::TOOLS),
    (tools_formatters::GROUP, tools_formatters::TOOLS),
    (tools_generators::GROUP, tools_generators::TOOLS),
    (tools_graphic::GROUP, tools_graphic::TOOLS),
    (tools_testers::GROUP, tools_testers::TOOLS),
    (tools_text::GROUP, tools_text::TOOLS),
];

pub fn groups() -> impl Iterator<Item = GroupInfo> {
    GROUPS.iter().map(|(group, _)| *group)
}

pub fn tools() -> impl Iterator<Item = &'static ToolEntry> {
    GROUPS.iter().flat_map(|(_, tools)| tools.iter())
}

pub fn tool_infos() -> Vec<ToolInfo> {
    tools().map(|tool| tool.info).collect()
}

pub fn invoke(tool_id: &str, operation: &str, payload: Value) -> ToolResult<Value> {
    let tool = tools()
        .find(|tool| tool.info.id == tool_id)
        .ok_or_else(|| ToolError::UnknownTool(tool_id.to_owned()))?;
    (tool.invoke)(operation, payload)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const DEVTOYS_TOOLS: [&str; 30] = [
        "Base64ImageEncoderDecoder",
        "Base64TextEncoderDecoder",
        "CertificateDecoder",
        "ColorBlindnessSimulator",
        "CronParser",
        "DateConverter",
        "EscapeUnescape",
        "GZipEncoderDecoder",
        "HashAndChecksumGenerator",
        "HtmlEncoderDecoder",
        "ImageConverter",
        "JSONPathTester",
        "JsonFormatter",
        "JsonTableConverter",
        "JsonWebTokenEncoderDecoder",
        "JsonYamlConverter",
        "ListCompare",
        "LoremIpsumGenerator",
        "MarkdownPreview",
        "NumberBaseConverter",
        "PasswordGenerator",
        "QRCodeEncoderDecoder",
        "RegExTester",
        "SqlFormatter",
        "TextAnalyzerAndUtilities",
        "TextCompare",
        "UUIDGenerator",
        "UrlEncoderDecoder",
        "XMLTester",
        "XmlFormatter",
    ];

    #[test]
    fn registry_has_the_devtoys_tools_and_unique_ids() {
        let ids: HashSet<_> = tools().map(|tool| tool.info.id).collect();
        assert_eq!(ids.len(), tools().count(), "duplicate tool ids");
        for id in DEVTOYS_TOOLS {
            assert!(ids.contains(id), "{id} is missing");
        }
    }

    #[test]
    fn every_tool_belongs_to_a_registered_group() {
        let group_ids: HashSet<_> = groups().map(|group| group.id).collect();
        assert!(tools().all(|tool| group_ids.contains(tool.info.group)));
    }

    #[test]
    fn invoke_routes_to_the_tool() {
        let output = invoke(
            "Base64TextEncoderDecoder",
            "convert",
            serde_json::json!({"input": "Hi", "conversion": "encode", "encoding": "utf8", "multiline": false}),
        )
        .unwrap();
        assert_eq!(output["output"], "SGk=");
    }

    #[test]
    fn invoke_rejects_unknown_tool() {
        assert!(matches!(
            invoke("Nope", "x", Value::Null),
            Err(ToolError::UnknownTool(_))
        ));
    }
}
