//! Asking for a file with the dialog of the operating system.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use openava_core::i18n::Lang;

use crate::texts;

/// What is to be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Where to store a PDF, with a suggested name.
    SavePdf(String),
    OpenPicture,
}

/// Opens a file dialog and sends the choice once it is made, or `None`. Tests put their own here.
pub type Chooser = Box<dyn FnMut(&Request, Lang, &eframe::Frame) -> Receiver<Option<PathBuf>>>;

/// The window goes on working while the dialog is open.
pub fn system_dialog(request: &Request, lang: Lang, window: &eframe::Frame) -> Receiver<Option<PathBuf>> {
    let dialog = rfd::AsyncFileDialog::new().set_parent(window);
    let (sender, receiver) = channel();
    // macOS wants the dialog to be made here; only the waiting is done elsewhere. If the window
    // is gone in the meantime, nobody needs the answer.
    match request {
        Request::SavePdf(name) => {
            let answer = dialog.add_filter("PDF", &["pdf"]).set_file_name(name).save_file();
            std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
        }
        Request::OpenPicture => {
            let answer = dialog.add_filter(texts::PICTURE.get(lang), &["png", "jpg", "jpeg"]).pick_file();
            std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
        }
    }
    receiver
}

/// `Angebot 2026/17` becomes `Angebot 2026-17.pdf`.
pub fn pdf_name(title: &str) -> String {
    let safe = |c: char| if c.is_alphanumeric() || " -_.,".contains(c) { c } else { '-' };
    format!("{}.pdf", title.chars().map(safe).collect::<String>().trim_matches([' ', '.']))
}

/// Not every file dialog adds the ending by itself.
pub fn with_pdf_ending(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("pdf")) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".pdf");
    name.into()
}

/// Reads a picture, but no more of a wrongly chosen huge file than is needed to refuse it.
pub fn read_picture(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(6 * 1024 * 1024).read_to_end(&mut data)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        assert_eq!(pdf_name("Angebot 2026/17"), "Angebot 2026-17.pdf");
        assert_eq!(pdf_name("Angebot ..\\..\\x:*?"), "Angebot ..-..-x---.pdf");
        assert_eq!(pdf_name("Angebot Ä 1. "), "Angebot Ä 1.pdf");
        assert_eq!(with_pdf_ending("a/Angebot 1.2".into()), PathBuf::from("a/Angebot 1.2.pdf"));
        assert_eq!(with_pdf_ending("a/x.PDF".into()), PathBuf::from("a/x.PDF"));
    }
}
