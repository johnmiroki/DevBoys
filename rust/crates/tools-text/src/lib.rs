pub mod analyzer;
pub mod character_reference;
pub mod compare;
pub mod escape_unescape;
pub mod json_diff;
mod json_string;
pub mod list_compare;
pub mod markdown_preview;
pub mod markup_converter;
mod text;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Text",
    icon: Icon::tools('\u{0132}'),
    strings: "Text",
};

pub const TOOLS: &[ToolEntry] = &[
    analyzer::ENTRY,
    character_reference::ENTRY,
    compare::ENTRY,
    escape_unescape::ENTRY,
    json_diff::ENTRY,
    list_compare::ENTRY,
    markdown_preview::ENTRY,
    markup_converter::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "textutilities", alias = "txt")]
    AnalyzerAndUtilities(analyzer::Args),
    #[command(name = "escape", alias = "esc")]
    EscapeUnescape(escape_unescape::Args),
    #[command(name = "listcompare", alias = "lc")]
    ListCompare(list_compare::Args),
    #[command(name = "textcompare", alias = "diff")]
    TextCompare(compare::Args),
    #[command(name = "jsondiff", alias = "jd")]
    JsonDiff(json_diff::Args),
    #[command(name = "charref", alias = "ascii")]
    CharacterReference(character_reference::Args),
    #[command(name = "markup", alias = "mc")]
    MarkupConverter(markup_converter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::AnalyzerAndUtilities(args) => analyzer::run(args),
        Command::EscapeUnescape(args) => escape_unescape::run(args),
        Command::ListCompare(args) => list_compare::run(args),
        Command::TextCompare(args) => compare::run(args),
        Command::JsonDiff(args) => json_diff::run(args),
        Command::CharacterReference(args) => character_reference::run(args),
        Command::MarkupConverter(args) => markup_converter::run(args),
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
        for name in ["textcompare", "diff"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-o", "x", "-m", "y", "-c", "1"]).unwrap();
            assert!(matches!(cli.command, Command::TextCompare(_)), "{name}");
        }
        for name in ["jsondiff", "jd"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-l", "{}", "-r", "[]", "--ignoreArrayOrder"]).unwrap();
            assert!(matches!(cli.command, Command::JsonDiff(_)), "{name}");
        }
        for name in ["charref", "ascii"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-t", "htmlEntities", "-q", "amp"]).unwrap();
            assert!(matches!(cli.command, Command::CharacterReference(_)), "{name}");
        }
        for name in ["markup", "mc"] {
            let cli = Cli::try_parse_from(["devtoys", name, "-i", "x", "-f", "html", "-t", "wikitext"]).unwrap();
            assert!(matches!(cli.command, Command::MarkupConverter(_)), "{name}");
        }
    }
}
