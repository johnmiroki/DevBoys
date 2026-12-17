pub mod aes_crypt;
pub mod base64_file;
pub mod base64_image;
pub mod base64_text;
pub mod byte_formats;
pub mod bytes_converter;
pub mod certificate_decoder;
pub mod gzip;
pub mod html;
pub mod jwt;
pub mod jwt_cli;
pub mod qr_code;
pub mod text_encoding;
pub mod unicode_inspector;
pub mod url;

use base64::alphabet;
use base64::engine::{GeneralPurpose, GeneralPurposeConfig};
use devtoys_api::{GroupInfo, Icon, ToolEntry};

/// Base64 decoding like .NET `Convert.FromBase64String`, which ignores the unused low bits of the last character.
pub(crate) const DOTNET_BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true),
);

pub const GROUP: GroupInfo = GroupInfo {
    id: "EncodersDecoders",
    icon: Icon::tools('\u{0105}'),
    strings: "EncodersDecoders",
};

pub const TOOLS: &[ToolEntry] = &[
    aes_crypt::ENTRY,
    base64_text::ENTRY,
    base64_image::ENTRY,
    base64_file::ENTRY,
    bytes_converter::ENTRY,
    certificate_decoder::ENTRY,
    gzip::ENTRY,
    html::ENTRY,
    jwt::ENTRY,
    qr_code::ENTRY,
    unicode_inspector::ENTRY,
    url::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "aes")]
    Aes(aes_crypt::Args),
    #[command(name = "base64", alias = "b64")]
    Base64Text(base64_text::Args),
    #[command(name = "base64img", alias = "b64i")]
    Base64Image(base64_image::Args),
    #[command(name = "base64file", alias = "b64f")]
    Base64File(base64_file::Args),
    #[command(name = "textbytes")]
    Bytes(bytes_converter::Args),
    #[command(name = "certificate", alias = "cert")]
    Certificate(certificate_decoder::Args),
    #[command(name = "gzip")]
    GZip(gzip::Args),
    #[command(name = "html")]
    Html(html::Args),
    #[command(name = "jwt")]
    Jwt(jwt_cli::Args),
    #[command(name = "qrcode")]
    QrCode(qr_code::Args),
    #[command(name = "unicode")]
    Unicode(unicode_inspector::Args),
    #[command(name = "url")]
    Url(url::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::Aes(args) => aes_crypt::run(args),
        Command::Base64Text(args) => base64_text::run(args),
        Command::Base64Image(args) => base64_image::run(args),
        Command::Base64File(args) => base64_file::run(args),
        Command::Bytes(args) => bytes_converter::run(args),
        Command::Certificate(args) => certificate_decoder::run(args),
        Command::GZip(args) => gzip::run(args),
        Command::Html(args) => html::run(args),
        Command::Jwt(args) => jwt_cli::run(args),
        Command::QrCode(args) => qr_code::run(args),
        Command::Unicode(args) => unicode_inspector::run(args),
        Command::Url(args) => url::run(args),
    }
}
