pub mod analyzer;
pub mod compare;
pub mod escape_unescape;
pub mod list_compare;
pub mod markdown_preview;
mod text;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Text",
    icon: Icon::tools('\u{0132}'),
    strings: "Text",
};

pub const TOOLS: &[ToolEntry] = &[
    analyzer::ENTRY,
    compare::ENTRY,
    escape_unescape::ENTRY,
    list_compare::ENTRY,
    markdown_preview::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "textutilities", alias = "txt")]
    AnalyzerAndUtilities(analyzer::Args),
    #[command(name = "escape", alias = "esc")]
    EscapeUnescape(escape_unescape::Args),
    #[command(name = "listcompare", alias = "lc")]
    ListCompare(list_compare::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::AnalyzerAndUtilities(args) => analyzer::run(args),
        Command::EscapeUnescape(args) => escape_unescape::run(args),
        Command::ListCompare(args) => list_compare::run(args),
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
        for name in ["textutilities", "txt"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-i", "x", "-a", "UpperCase"]).unwrap();
            assert!(matches!(cli.command, Command::AnalyzerAndUtilities(_)), "{name}");
        }
        for name in ["escape", "esc"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-i", "x"]).unwrap();
            assert!(matches!(cli.command, Command::EscapeUnescape(_)), "{name}");
        }
        for name in ["listcompare", "lc"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-a", "x", "-b", "y"]).unwrap();
            assert!(matches!(cli.command, Command::ListCompare(_)), "{name}");
        }
    }
}
