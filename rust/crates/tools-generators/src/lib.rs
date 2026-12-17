pub mod hash_checksum;
pub mod json_to_code;
pub mod key_pair;
pub mod lorem_ipsum;
pub mod password;
pub mod password_hasher;
pub mod random_string;
pub mod uuid_generator;

use devtoys_api::{GroupInfo, Icon, ToolEntry};

pub const GROUP: GroupInfo = GroupInfo {
    id: "Generators",
    icon: Icon::tools('\u{0126}'),
    strings: "Generators",
};

pub const TOOLS: &[ToolEntry] = &[
    hash_checksum::ENTRY,
    json_to_code::ENTRY,
    key_pair::ENTRY,
    lorem_ipsum::ENTRY,
    password::ENTRY,
    password_hasher::ENTRY,
    random_string::ENTRY,
    uuid_generator::ENTRY,
];

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(name = "checksum", alias = "hash")]
    HashAndChecksum(hash_checksum::Args),
    #[command(name = "jsontypes")]
    JsonToCode(json_to_code::Args),
    #[command(name = "keypair")]
    KeyPair(key_pair::Args),
    #[command(name = "loremipsum", alias = "li")]
    LoremIpsum(lorem_ipsum::Args),
    #[command(name = "password", alias = "pwd")]
    Password(password::Args),
    #[command(name = "passwordhash", alias = "ph")]
    PasswordHash(password_hasher::Args),
    #[command(name = "randomstring", alias = "rs")]
    RandomString(random_string::Args),
    #[command(name = "uuid", alias = "guid")]
    Uuid(uuid_generator::Args),
}

pub fn run(command: Command) -> anyhow::Result<i32> {
    match command {
        Command::HashAndChecksum(args) => hash_checksum::run(args),
        Command::JsonToCode(args) => json_to_code::run(args),
        Command::KeyPair(args) => key_pair::run(args),
        Command::LoremIpsum(args) => lorem_ipsum::run(args),
        Command::Password(args) => password::run(args),
        Command::PasswordHash(args) => password_hasher::run(args),
        Command::RandomString(args) => random_string::run(args),
        Command::Uuid(args) => uuid_generator::run(args),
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
            "devtoys checksum -i hello",
            "devtoys hash --input hello --algorithm Sha512 --uppercase --hmac key --checksum abc --silent",
            "devtoys loremipsum",
            "devtoys li -c LeBateauIvre -t Words -l 5",
            "devtoys li --corpus tierrayluna --type characters --length 20",
            "devtoys password",
            "devtoys pwd -l 12 -u false -m -d true -s false -e abc",
            "devtoys password --mode passphrase -w 5 --separator . --capitalization first-letter",
            "devtoys randomstring -l 32 -n 2 -s -a",
            "devtoys passwordhash -p secret -a argon2id -m 65536 -t 3 --parallelism 4",
            "devtoys ph -p - -v $2b$12$abcdefghijklmnopqrstuv",
            "devtoys hash -i hello -a sha3-256 -e base64",
            "devtoys uuid",
            "devtoys guid -h false -v Seven -u",
            "devtoys uuid --hyphens --version one --uppercase false",
        ] {
            if let Err(error) = Cli::try_parse_from(line.split(' ')) {
                panic!("{line}: {error}");
            }
        }
    }
}
