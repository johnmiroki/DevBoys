wit_bindgen::generate!({ world: "tool-plugin", path: "../../wit" });

use exports::devboys::plugin::tool::{CliCommand, CliResult, Detector, Guest, Icon, InputFile, ToolError, ToolInfo};

struct Plugin;

fn tools() -> impl Iterator<Item = &'static devtoys_api::ToolEntry> {
    [
        tools_converters::TOOLS,
        tools_encoders_decoders::TOOLS,
        tools_formatters::TOOLS,
        tools_generators::TOOLS,
        tools_graphic::TOOLS,
        tools_text::TOOLS,
        feasibility_testers_without_xml::TOOLS,
    ]
    .into_iter()
    .flatten()
}

impl Guest for Plugin {
    fn info() -> ToolInfo {
        ToolInfo {
            id: "GroupProbe".into(),
            group: "Spike".into(),
            icon: Icon { font: "FluentSystemIcons".into(), glyph: "?".into() },
            strings: "GroupProbe".into(),
            accepted_data_types: tools().map(|tool| tool.info.id.to_string()).collect(),
        }
    }

    fn strings(_locale: String) -> Option<String> {
        None
    }

    fn view() -> String {
        "{}".into()
    }

    /// `op` is `<ToolId>/<operation>`, or `spin` and `allocate` to exercise the host's limits.
    fn invoke(op: String, payload: String, _files: Vec<InputFile>) -> Result<String, ToolError> {
        match op.as_str() {
            "spin" => loop {
                std::hint::black_box(&op);
            },
            "allocate" => {
                let megabytes: usize = payload.parse().map_err(|_| ToolError::InvalidPayload(payload.clone()))?;
                let block = vec![1u8; megabytes << 20];
                return Ok(std::hint::black_box(block).len().to_string());
            }
            _ => {}
        }
        let (tool_id, operation) = op.split_once('/').ok_or_else(|| ToolError::UnknownOperation(op.clone()))?;
        let tool = tools()
            .find(|tool| tool.info.id == tool_id)
            .ok_or_else(|| ToolError::UnknownOperation(op.clone()))?;
        let payload = serde_json::from_str(&payload).map_err(|e| ToolError::InvalidPayload(e.to_string()))?;
        (tool.invoke)(operation, payload)
            .map(|response| response.to_string())
            .map_err(|error| ToolError::Failed(error.to_string()))
    }

    fn cli_commands() -> Vec<CliCommand> {
        vec![]
    }

    fn run_cli(_command: String, _args: String, _files: Vec<InputFile>) -> CliResult {
        CliResult { exit_code: -1, stdout: String::new(), stderr: "no CLI".into(), outputs: vec![] }
    }

    fn detectors() -> Vec<Detector> {
        vec![]
    }

    fn detect(_data_type: String, _text: String) -> bool {
        false
    }
}

export!(Plugin);
