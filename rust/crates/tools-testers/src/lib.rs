pub mod date_format;
pub mod json_path;
pub mod json_schema;
pub mod regex;
pub mod xml_tester;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Testers",
    icon: Icon::fluent('\u{E33B}'),
    strings: "Testers",
};

pub const TOOLS: &[ToolEntry] = &[
    date_format::ENTRY,
    json_path::ENTRY,
    json_schema::ENTRY,
    regex::ENTRY,
    xml_tester::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "jsonpathtester", alias = "jpt")]
    JsonPathTester(json_path::Args),
    #[command(name = "regex", alias = "re")]
    RegexTester(regex::Args),
    #[command(name = "jsonschema", alias = "jss")]
    JsonSchema(json_schema::Args),
    #[command(name = "dateformat", alias = "df")]
    DateFormat(date_format::Args),
    #[command(name = "xmltester", alias = "xsd")]
    XmlTester(xml_tester::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::JsonPathTester(args) => json_path::run(args),
        Command::RegexTester(args) => regex::run(args),
        Command::JsonSchema(args) => json_schema::run(args),
        Command::DateFormat(args) => date_format::run(args),
        Command::XmlTester(args) => xml_tester::run(args),
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::*;

    #[derive(Parser)]
    struct Cli {
        #[command(subcommand)]
        command: Command,
    }

    #[test]
    fn cli_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn commands_parse_by_name_and_alias() {
        for name in ["regex", "re"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-p", "a+", "-t", "aa", "--ignoreCase"]).unwrap();
            assert!(matches!(cli.command, Command::RegexTester(_)), "{name}");
        }
        for name in ["jsonschema", "jss"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-a", "infer", "-j", "[]"]).unwrap();
            assert!(matches!(cli.command, Command::JsonSchema(_)), "{name}");
        }
        assert!(Cli::try_parse_from(["devtoys", "jsonschema", "-a", "validate", "-j", "[]"]).is_err());
        for name in ["dateformat", "df"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-f", "yyyy", "-d", "dotnet"]).unwrap();
            assert!(matches!(cli.command, Command::DateFormat(_)), "{name}");
        }
    }
}
