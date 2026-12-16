mod cron_description;
pub mod cron_parser;
pub mod date_converter;
mod dotnet_format;
pub mod json_table_converter;
mod json_text;
pub mod json_yaml_converter;
pub mod message;
pub mod number_base_converter;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Converters",
    icon: Icon::tools('\u{0103}'),
    strings: "Converters",
};

pub const TOOLS: &[ToolEntry] = &[
    cron_parser::ENTRY,
    date_converter::ENTRY,
    json_table_converter::ENTRY,
    json_yaml_converter::ENTRY,
    number_base_converter::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "cronparser", alias = "cron")]
    CronParser(cron_parser::Args),
    #[command(name = "numberbase", alias = "nb")]
    NumberBase(number_base_converter::Args),
    #[command(name = "jsonToTable")]
    JsonToTable(json_table_converter::Args),
    #[command(name = "jsonToYaml")]
    JsonToYaml(json_yaml_converter::Args),
    #[command(name = "date")]
    Date(date_converter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::CronParser(args) => cron_parser::run(args),
        Command::NumberBase(args) => number_base_converter::run(args),
        Command::JsonToTable(args) => json_table_converter::run(args),
        Command::JsonToYaml(args) => json_yaml_converter::run(args),
        Command::Date(args) => date_converter::run(args),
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
    fn command_line_is_consistent() {
        Cli::command().debug_assert();
        for arguments in [
            &["cron", "-e", "* * * * *", "-s", "false"][..],
            &[
                "cronparser",
                "--expression",
                "* * * * * *",
                "--scheduleCount",
                "3",
                "--dateFormat",
                "HH:mm",
            ],
            &["nb", "-i", "-10", "-b", "Decimal", "-o", "Binary"],
            &[
                "numberbase",
                "--input",
                "FF",
                "--base",
                "Hexadecimal",
                "--outputBase",
                "Octal",
            ],
            &["jsonToTable", "-i", "[]", "-o", "out.csv", "--format", "TSV"],
            &[
                "jsonToYaml",
                "-i",
                "{}",
                "-c",
                "JsonToYaml",
                "--indentation",
                "FourSpaces",
                "--outputFile",
                "a.yaml",
            ],
            &[
                "date",
                "-i",
                "-2180836913",
                "-e",
                "1870-01-01T00:00:00.0000000Z",
                "--tz",
                "UTC",
                "-f",
                "Milliseconds",
            ],
            &[
                "date",
                "--input",
                "0",
                "--timezone",
                "Pacific Standard Time",
                "--format",
                "Ticks",
            ],
        ] {
            let parsed = Cli::try_parse_from(std::iter::once("devtoys").chain(arguments.iter().copied()));
            assert!(parsed.is_ok(), "{arguments:?}: {:?}", parsed.err());
        }
    }
}
