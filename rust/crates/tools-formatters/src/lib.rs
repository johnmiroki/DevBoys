mod cli_options;
mod code_format;
pub mod css_formatter;
pub mod html_formatter;
pub mod javascript_formatter;
pub mod json_formatter;
pub mod sp_executesql;
pub mod sql_formatter;
pub mod stack_trace_formatter;
pub mod xml_formatter;
pub mod yaml_formatter;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Formatters",
    icon: Icon::tools('\u{0123}'),
    strings: "Formatters",
};

pub const TOOLS: &[ToolEntry] = &[
    json_formatter::ENTRY,
    sql_formatter::ENTRY,
    xml_formatter::ENTRY,
    html_formatter::ENTRY,
    css_formatter::ENTRY,
    javascript_formatter::ENTRY,
    yaml_formatter::ENTRY,
    sp_executesql::ENTRY,
    stack_trace_formatter::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "JsonFormatter", alias = "Jsonf")]
    JsonFormatter(json_formatter::Args),
    #[command(name = "sqlFormatter", alias = "sqlf")]
    SqlFormatter(sql_formatter::Args),
    #[command(name = "xmlFormatter", alias = "xmlf")]
    XmlFormatter(xml_formatter::Args),
    #[command(name = "htmlFormatter", alias = "htmlf")]
    HtmlFormatter(html_formatter::Args),
    #[command(name = "cssFormatter", alias = "cssf")]
    CssFormatter(css_formatter::Args),
    #[command(name = "jsFormatter", alias = "jsf")]
    JavaScriptFormatter(javascript_formatter::Args),
    #[command(name = "yamlFormatter", alias = "yamlf")]
    YamlFormatter(yaml_formatter::Args),
    #[command(name = "yamlValidator", alias = "yamlv")]
    YamlValidator(yaml_formatter::ValidateArgs),
    #[command(name = "spExecuteSql", alias = "spsql")]
    SpExecuteSql(sp_executesql::Args),
    #[command(name = "stackTraceFormatter", alias = "stackf")]
    StackTraceFormatter(stack_trace_formatter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::JsonFormatter(args) => json_formatter::run(args),
        Command::SqlFormatter(args) => sql_formatter::run(args),
        Command::XmlFormatter(args) => xml_formatter::run(args),
        Command::HtmlFormatter(args) => html_formatter::run(args),
        Command::CssFormatter(args) => css_formatter::run(args),
        Command::JavaScriptFormatter(args) => javascript_formatter::run(args),
        Command::YamlFormatter(args) => yaml_formatter::run(args),
        Command::YamlValidator(args) => yaml_formatter::run_validate(args),
        Command::SpExecuteSql(args) => sp_executesql::run(args),
        Command::StackTraceFormatter(args) => stack_trace_formatter::run(args),
    }
}
