// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

/// `openava [file]` opens another database than the usual one.
fn main() -> eframe::Result {
    let path = std::env::args_os().nth(1).map_or_else(openava_core::database_path, PathBuf::from);
    openava_gui::run(&path)
}
