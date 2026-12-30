//! Asking for a file with the dialog of the operating system.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use openava_core::BACKUP_ENDING;
use openava_core::i18n::Lang;

use crate::texts;

/// What is to be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Where to store a finished file, with a suggested name.
    Save(FileKind, String),
    OpenPicture,
    OpenTender,
    /// Where to store all data, with a suggested name.
    SaveBackup(String),
    OpenBackup,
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
    match request {
        Request::Save(kind, name) => {
            let (label, endings) = match kind {
                FileKind::Pdf => ("PDF", vec!["pdf"]),
                FileKind::X83 => (texts::GAEB_TENDER.get(lang), vec!["X83", "x83"]),
                FileKind::X84 => (texts::GAEB_OFFER.get(lang), vec!["X84", "x84"]),
            };
            wait_for(dialog.add_filter(label, &endings).set_file_name(name).save_file())
        }
        Request::SaveBackup(name) => {
            wait_for(dialog.add_filter(texts::BACKUP.get(lang), &[BACKUP_ENDING]).set_file_name(name).save_file())
        }
        Request::OpenPicture => {
            wait_for(dialog.add_filter(texts::PICTURE.get(lang), &["png", "jpg", "jpeg"]).pick_file())
        }
        Request::OpenTender => {
            // Some systems distinguish capital letters.
            let endings = ["x83", "X83", "x82", "X82", "x81", "X81", "xml", "XML"];
            let dialog = dialog.add_filter(texts::GAEB_FILE.get(lang), &endings);
            wait_for(dialog.add_filter(texts::ALL_FILES.get(lang), &["*"]).pick_file())
        }
        Request::OpenBackup => {
            let dialog = dialog.add_filter(texts::BACKUP.get(lang), &[BACKUP_ENDING, "db"]);
            wait_for(dialog.add_filter(texts::ALL_FILES.get(lang), &["*"]).pick_file())
        }
    }
}

/// macOS wants the dialog to be made by the window; only the waiting is done elsewhere.
fn wait_for(answer: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static) -> Receiver<Option<PathBuf>> {
    let (sender, receiver) = channel();
    // If the window is gone in the meantime, nobody needs the answer.
    std::thread::spawn(move || sender.send(pollster::block_on(answer).map(|file| file.path().to_owned())));
    receiver
}

/// `Angebot 2026/17` becomes `Angebot 2026-17.pdf`.
pub fn name(title: &str, kind: FileKind) -> String {
    let safe = |c: char| if c.is_alphanumeric() || " -_.,".contains(c) { c } else { '-' };
    let title = title.chars().map(safe).collect::<String>();
    format!("{}.{}", title.trim_matches([' ', '.']), kind.ending())
}

/// Where to write, with the ending that not every file dialog adds by itself. If it is added here, nobody
/// was asked about a file that has this name already, so that one is left alone.
pub fn target(chosen: PathBuf, ending: &str) -> std::io::Result<PathBuf> {
    // A portal hands on this one name only. A file with another name would seem to be saved, but stay hidden.
    if from_portal(&chosen) || chosen.extension().is_some_and(|there| there.eq_ignore_ascii_case(ending)) {
        return Ok(chosen);
    }
    let mut name = chosen.into_os_string();
    name.push(".");
    name.push(ending);
    let path = PathBuf::from(name);
    if path.exists() { Err(std::io::ErrorKind::AlreadyExists.into()) } else { Ok(path) }
}

/// Whether the file lies outside the sandbox of a Flatpak and was handed in by the file dialog.
fn from_portal(path: &Path) -> bool {
    let mut folders = path.iter().skip(1);
    folders.next().is_some_and(|name| name == "run")
        && match folders.next() {
            Some(name) if name == "user" => folders.nth(1).is_some_and(|name| name == "doc"),
            Some(name) if name == "flatpak" => folders.next().is_some_and(|name| name == "doc"),
            _ => false,
        }
}

/// How to name a saved file to a person. The path of a portal means nothing to anybody.
pub fn shown(path: &Path) -> String {
    match path.file_name() {
        Some(name) if from_portal(path) => name.to_string_lossy().into_owned(),
        _ => path.display().to_string(),
    }
}

/// Writes the file and returns where it went.
pub fn save(chosen: PathBuf, kind: FileKind, data: &[u8]) -> std::io::Result<PathBuf> {
    let path = target(chosen, kind.ending())?;
    std::fs::write(&path, data)?;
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

    // Tried out with Flatpak 1.18: `offer.X84` beside the chosen `offer` became `.xdp-offer.X84-7R3oPQ`.
    #[test]
    fn a_file_from_a_portal_keeps_its_name() {
        for portal in ["/run/user/1000/doc/Y_zsc/offer", "/run/flatpak/doc/Y_zsc/offer"] {
            assert_eq!(target(portal.into(), "X84").unwrap(), Path::new(portal));
            assert_eq!(shown(Path::new(portal)), "offer");
        }
        for other in ["/home/name/doc/offer", "/run/user/1000/gvfs/share/offer", "/run/media/name/doc/offer", "offer"] {
            assert_eq!(target(other.into(), "X84").unwrap(), PathBuf::from(format!("{other}.X84")));
            assert_eq!(shown(Path::new(other)), other);
        }
    }
}
