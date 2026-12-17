use std::process::ExitCode;

fn main() -> ExitCode {
    devtoys_cli::run(std::env::args_os().collect())
}
