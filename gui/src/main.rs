// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "openava [file]     opens the window, with another database than the usual one if a file is named\n\
                     openava --version  prints the version";

fn main() -> ExitCode {
    let argument = std::env::args_os().nth(1);
    match argument.as_ref().and_then(|argument| argument.to_str()) {
        Some("--version" | "-V") => {
            println!("OpenAVA {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        // Not the name of a database: a mistyped option would otherwise create one.
        Some(option) if option.starts_with('-') => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        _ => {}
    }
    let path = argument.map_or_else(openava_core::database_path, PathBuf::from);
    match openava_gui::run(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            openava_gui::report(&error);
            ExitCode::FAILURE
        }
    }
}
