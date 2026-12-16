mod cli_options;
pub mod json_formatter;
pub mod sql_formatter;
pub mod xml_formatter;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Formatters",
    icon: Icon::tools('\u{0123}'),
    strings: "Formatters",
};

pub const TOOLS: &[ToolEntry] = &[json_formatter::ENTRY, sql_formatter::ENTRY, xml_formatter::ENTRY];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "JsonFormatter", alias = "Jsonf")]
    JsonFormatter(json_formatter::Args),
    #[command(name = "sqlFormatter", alias = "sqlf")]
    SqlFormatter(sql_formatter::Args),
    #[command(name = "xmlFormatter", alias = "xmlf")]
    XmlFormatter(xml_formatter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::JsonFormatter(args) => json_formatter::run(args),
        Command::SqlFormatter(args) => sql_formatter::run(args),
        Command::XmlFormatter(args) => xml_formatter::run(args),
    }
}
