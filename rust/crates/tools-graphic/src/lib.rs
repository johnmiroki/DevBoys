pub mod app_icon_generator;
mod codec;
pub mod color_blindness;
pub mod color_converter;
pub mod image_converter;
pub mod image_resizer;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Graphic",
    icon: Icon::tools('\u{0129}'),
    strings: "Graphic",
};

pub const TOOLS: &[ToolEntry] = &[
    color_blindness::ENTRY,
    image_converter::ENTRY,
    image_resizer::ENTRY,
    app_icon_generator::ENTRY,
    color_converter::ENTRY,
];

pub use codec::{ImageFileFormat, SUPPORTED_FILE_TYPES};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "colorblindsimulator", alias = "cbs")]
    ColorBlindnessSimulator(color_blindness::Args),
    #[command(name = "imageconverter", alias = "imgconv")]
    ImageConverter(image_converter::Args),
    #[command(name = "imageresize", alias = "imgresize")]
    ImageResizer(image_resizer::Args),
    #[command(name = "appicon", alias = "appicongenerator")]
    AppIconGenerator(app_icon_generator::Args),
    #[command(name = "colorconverter", alias = "color")]
    ColorConverter(color_converter::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::ColorBlindnessSimulator(args) => color_blindness::run(args),
        Command::ImageConverter(args) => image_converter::run(args),
        Command::ImageResizer(args) => image_resizer::run(args),
        Command::AppIconGenerator(args) => app_icon_generator::run(args),
        Command::ColorConverter(args) => color_converter::run(args),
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
            "devtoys imgconv -i /a/logo.svg -t ico --icoAllSizes --svgWidth 512",
            "devtoys imageresize -i /a/b.png -o /a/c.webp -w 100 -f bicubic",
            "devtoys imgresize -i /a/b.svg -o /a/c.png --cropWidth 10 --cropHeight 5 --cropX 2 -p 50 --svgHeight 64",
            "devtoys imgresize -i /a/b.png -o /a/c.png -w 10 -H 20 --stretch",
            "devtoys imgresize -i /a/b.png -o /a/c.png --cropX 0 --cropY 0 -w 50",
            "devtoys appicon -i /a/logo.svg -o /a/icons",
            "devtoys colorconverter -i #ff8000",
            "devtoys color --input oklch(0.7_0.1_150) --contrastWith white",
            "devtoys appicon -i /a/logo.png -o /a/icons.zip --zip -p ios -p macos -b #123456 --padding 8",
        ] {
            if let Err(error) = Cli::try_parse_from(line.split(' ')) {
                panic!("{line}: {error}");
            }
        }
    }

    #[test]
    fn commands_reject_invalid_combinations() {
        for line in [
            "devtoys imgresize -i /a/b.png -o /a/c.png -p 50 -w 10",
            "devtoys imgresize -i /a/b.png -o /a/c.png --cropWidth 3",
            "devtoys imgconv -i a.svg -t png --svgWidth 0",
            "devtoys appicon -i /a/logo.png -o /a/icons -b blue",
            "devtoys appicon -i /a/logo.png -o /a/icons --padding 41",
        ] {
            assert!(Cli::try_parse_from(line.split(' ')).is_err(), "{line}");
        }
    }
}
