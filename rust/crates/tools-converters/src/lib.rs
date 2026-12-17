pub mod bit_flag_calculator;
pub mod byte_size_converter;
pub mod chmod_calculator;
mod cli_text;
mod cron_description;
pub mod cron_parser;
pub mod date_converter;
mod decimal_text;
mod dotnet_format;
pub mod duration_converter;
pub mod integer_range_checker;
pub mod json_table_converter;
mod json_text;
pub mod json_yaml_converter;
pub mod message;
pub mod number_base_converter;
pub mod path_converter;
pub mod semver_tool;
pub mod subnet_calculator;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Converters",
    icon: Icon::tools('\u{0103}'),
    strings: "Converters",
};

pub const TOOLS: &[ToolEntry] = &[
    bit_flag_calculator::ENTRY,
    byte_size_converter::ENTRY,
    chmod_calculator::ENTRY,
    cron_parser::ENTRY,
    date_converter::ENTRY,
    duration_converter::ENTRY,
    integer_range_checker::ENTRY,
    json_table_converter::ENTRY,
    json_yaml_converter::ENTRY,
    number_base_converter::ENTRY,
    path_converter::ENTRY,
    semver_tool::ENTRY,
    subnet_calculator::ENTRY,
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
    #[command(name = "chmod")]
    Chmod(chmod_calculator::Args),
    #[command(name = "subnet")]
    Subnet(subnet_calculator::Args),
    #[command(name = "bytes")]
    Bytes(byte_size_converter::Args),
    #[command(name = "duration")]
    Duration(duration_converter::Args),
    #[command(name = "bitflags")]
    BitFlags(bit_flag_calculator::Args),
    #[command(name = "intrange")]
    IntRange(integer_range_checker::Args),
    #[command(name = "semver")]
    SemVer(semver_tool::Args),
    #[command(name = "path")]
    Path(path_converter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::CronParser(args) => cron_parser::run(args),
        Command::NumberBase(args) => number_base_converter::run(args),
        Command::JsonToTable(args) => json_table_converter::run(args),
        Command::JsonToYaml(args) => json_yaml_converter::run(args),
        Command::Date(args) => date_converter::run(args),
        Command::Chmod(args) => chmod_calculator::run(args),
        Command::Subnet(args) => subnet_calculator::run(args),
        Command::Bytes(args) => byte_size_converter::run(args),
        Command::Duration(args) => duration_converter::run(args),
        Command::BitFlags(args) => bit_flag_calculator::run(args),
        Command::IntRange(args) => integer_range_checker::run(args),
        Command::SemVer(args) => semver_tool::run(args),
        Command::Path(args) => path_converter::run(args),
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
            &["chmod", "-i", "u=rwx,g=rx,o=", "--base", "644"],
            &["subnet", "-i", "10.0.0.0/8", "--member", "10.1.2.3", "--split", "10"],
            &["bytes", "-i", "1.5", "--unit", "GiB", "--to", "MB"],
            &["duration", "-i", "-1d 2h", "--unit", "minutes", "--to", "hours"],
            &[
                "bitflags", "-i", "0x15", "--width", "64", "--names", "A,B", "--bits", "1,3",
            ],
            &["intrange", "-i", "-129", "--type", "sbyte"],
            &[
                "semver",
                "-i",
                "1.2.3",
                "--compare",
                "1.3.0",
                "--range",
                "^1.2",
                "--bump",
                "patch",
            ],
            &["path", "-i", "C:\\Program Files", "--to", "git-bash", "--quote"],
        ] {
            let parsed = Cli::try_parse_from(std::iter::once("devtoys").chain(arguments.iter().copied()));
            assert!(parsed.is_ok(), "{arguments:?}: {:?}", parsed.err());
        }
    }
}
