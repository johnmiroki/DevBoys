pub mod json_path;
pub mod regex;
pub mod xml_tester;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Testers",
    icon: Icon::fluent('\u{E33B}'),
    strings: "Testers",
};

pub const TOOLS: &[ToolEntry] = &[json_path::ENTRY, regex::ENTRY, xml_tester::ENTRY];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "jsonpathtester", alias = "jpt")]
    JsonPathTester(json_path::Args),
    #[command(name = "xmltester", alias = "xsd")]
    XmlTester(xml_tester::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::JsonPathTester(args) => json_path::run(args),
        Command::XmlTester(args) => xml_tester::run(args),
    }
}
