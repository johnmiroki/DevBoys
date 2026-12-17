pub mod json_path;
pub mod regex;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Testers",
    icon: Icon::fluent('\u{E33B}'),
    strings: "Testers",
};

pub const TOOLS: &[ToolEntry] = &[json_path::ENTRY, regex::ENTRY];
