//! Asking for a file with the dialog of the operating system.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use openava_core::i18n::Lang;

use crate::texts;

/// What is to be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Where to store a finished file, with a suggested name.
    Save(FileKind, String),
    OpenPicture,
    OpenTender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Pdf,
    /// An LV of one's own without prices, in GAEB DA XML.
    X83,
    /// The offer in GAEB DA XML.
    X84,
}

impl FileKind {
    /// GAEB writes its endings with a capital letter.
    pub const fn ending(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::X83 => "X83",
            Self::X84 => "X84",
        }
    }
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
        Request::Save(kind, name) => {
            let (label, endings) = match kind {
                FileKind::Pdf => ("PDF", vec!["pdf"]),
                FileKind::X83 => (texts::GAEB_TENDER.get(lang), vec!["X83", "x83"]),
                FileKind::X84 => (texts::GAEB_OFFER.get(lang), vec!["X84", "x84"]),
            };
            let answer = dialog.add_filter(label, &endings).set_file_name(name).save_file();
            std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
        }
        Request::OpenPicture => {
            let answer = dialog.add_filter(texts::PICTURE.get(lang), &["png", "jpg", "jpeg"]).pick_file();
            std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
        }
        Request::OpenTender => {
            // Some systems distinguish capital letters.
            let endings = ["x83", "X83", "x82", "X82", "x81", "X81", "xml", "XML"];
            let dialog = dialog.add_filter(texts::GAEB_FILE.get(lang), &endings);
            let answer = dialog.add_filter(texts::ALL_FILES.get(lang), &["*"]).pick_file();
            std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
        }
    }
    receiver
}

/// `Angebot 2026/17` becomes `Angebot 2026-17.pdf`.
pub fn name(title: &str, kind: FileKind) -> String {
    let safe = |c: char| if c.is_alphanumeric() || " -_.,".contains(c) { c } else { '-' };
    let title = title.chars().map(safe).collect::<String>();
    format!("{}.{}", title.trim_matches([' ', '.']), kind.ending())
}

/// Writes the file and returns where it went. Not every file dialog adds the ending by itself. If it is
/// added here, nobody was asked about a file that has this name already, so that one is left alone.
pub fn save(chosen: PathBuf, kind: FileKind, data: &[u8]) -> std::io::Result<PathBuf> {
    if chosen.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(kind.ending())) {
        std::fs::write(&chosen, data)?;
        return Ok(chosen);
    }
    let mut name = chosen.into_os_string();
    name.push(".");
    name.push(kind.ending());
    let path = PathBuf::from(name);
    std::fs::File::create_new(&path)?.write_all(data)?;
    Ok(path)
}

pub const LARGEST_PICTURE: usize = 5 * 1024 * 1024;

/// Reads a file, but no more of a wrongly chosen huge one than is needed to refuse it.
pub fn read(path: &Path, largest: usize) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(largest as u64 + 1).read_to_end(&mut data)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        assert_eq!(name("Angebot 2026/17", FileKind::Pdf), "Angebot 2026-17.pdf");
        assert_eq!(name("Angebot ..\\..\\x:*?", FileKind::Pdf), "Angebot ..-..-x---.pdf");
        assert_eq!(name("Angebot Ä 1. ", FileKind::X84), "Angebot Ä 1.X84");
    }
}
