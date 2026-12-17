#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod terminal;

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(windows)]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == devtoys_cli::APP_CLI_ARGUMENT)
    {
        terminal::attach_to_parent();
    }
    if let Some(code) = devtoys_cli::run_app_command(std::env::args_os().collect()) {
        return code;
    }
    devtoys_app_lib::run();
    ExitCode::SUCCESS
}
