mod codec;
pub mod color_blindness;
pub mod image_converter;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Graphic",
    icon: Icon::tools('\u{0129}'),
    strings: "Graphic",
};

pub const TOOLS: &[ToolEntry] = &[color_blindness::ENTRY, image_converter::ENTRY];

pub use codec::{ImageFileFormat, SUPPORTED_FILE_TYPES};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "colorblindsimulator", alias = "cbs")]
    ColorBlindnessSimulator(color_blindness::Args),
    #[command(name = "imageconverter", alias = "imgconv")]
    ImageConverter(image_converter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::ColorBlindnessSimulator(args) => color_blindness::run(args),
        Command::ImageConverter(args) => image_converter::run(args),
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::Command;

    #[derive(Debug, Parser)]
    struct Cli {
        #[command(subcommand)]
        command: Command,
    }

    #[test]
    fn commands_are_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn commands_accept_original_names_and_options() {
        for line in [
            "devtoys colorblindsimulator -i a.png",
            "devtoys cbs --input a.png --outputDirectory out --silent",
            "devtoys imageconverter -i a.png -t PNG",
            "devtoys imgconv --input a.png b.bmp dir --type webp --output out",
            "devtoys imgconv -i a.png -i b.png -t JPEG -o out",
        ] {
            if let Err(error) = Cli::try_parse_from(line.split(' ')) {
                panic!("{line}: {error}");
            }
        }
    }
}
