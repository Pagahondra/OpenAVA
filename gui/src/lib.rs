//! The desktop interface of OpenAVA. It shows what the core returns and passes on what a
//! person enters; rules, calculations and storage are the core's business.

mod app;
mod boq_view;
mod catalog_view;
mod dialogs;
mod fields;
mod files;
mod texts;
mod theme;
mod widgets;

use std::path::Path;

use eframe::egui;
use openava_core::i18n::Lang;
use openava_core::{Error, Store};

pub use app::App;
pub use files::{Chooser, FileKind, Request};

/// Name of the application for the desktop: the packages, the desktop entry and the Flatpak use the same.
pub const APP_ID: &str = "io.github.pagahondra.openava";

/// Opens the window and returns when it is closed.
pub fn run(path: &Path) -> eframe::Result {
    let store = Store::open(path);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_icon(icon())
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([900.0, 520.0]),
        // Size and place of the window, kept beside the data.
        persistence_path: Some(openava_core::database_path().with_file_name("window.ron")),
        ..Default::default()
    };
    let path = path.display().to_string();
    eframe::run_native(
        "OpenAVA",
        options,
        Box::new(move |cc| {
            Ok(match store {
                Ok(store) => Box::new(App::new(cc, store)),
                Err(error) => {
                    theme::apply(&cc.egui_ctx);
                    let lang = Lang::default();
                    let mut text = format!("{}\n\n{path}", error.message(lang));
                    if matches!(error, Error::Database(_) | Error::NotOpenAva) {
                        text = format!("{text}\n\n{}", texts::CANNOT_OPEN.get(lang));
                    }
                    Box::new(Failure(text))
                }
            })
        }),
    )
}

/// Drawn by build.rs. On macOS the icon comes from the application bundle, and an empty one leaves it alone.
fn icon() -> egui::IconData {
    if cfg!(target_os = "macos") {
        return egui::IconData::default();
    }
    egui::IconData { rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(), width: 256, height: 256 }
}

/// Says that the window did not open. A program without a console would otherwise just not appear.
pub fn report(error: &eframe::Error) {
    let text = format!("{}\n\n{error}", texts::NO_WINDOW.get(Lang::default()));
    eprintln!("{text}");
    if cfg!(any(windows, target_os = "macos")) {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("OpenAVA").set_description(text).show();
    }
}

/// Shown instead of the application when the database cannot be opened.
struct Failure(String);

impl eframe::App for Failure {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_max_width(700.0_f32.min(ui.available_width()));
            ui.add_space(40.0);
            ui.label(egui::RichText::new(&self.0).size(16.0));
        });
    }
}
