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

/// Opens the window and returns when it is closed.
pub fn run(path: &Path) -> eframe::Result {
    let store = Store::open(path);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("openava")
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([900.0, 520.0]),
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
