#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    if let Some(code) = devtoys_cli::run_app_command(std::env::args_os().collect()) {
        return code;
    }
    devtoys_app_lib::run();
    ExitCode::SUCCESS
}
