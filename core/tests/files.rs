//! The database as a file: reopening, foreign files, several users at once.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::thread;

use openava_core::i18n::Lang;
use openava_core::model::{NewBoq, NewItem, SectionKind};
use openava_core::{Error, Store};

/// A folder that disappears with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("openava-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("test.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn data_survives_reopening() {
    let folder = Folder::new("reopen");
    let project = Store::open(&folder.file()).unwrap().create_project("Größe & Maß", "").unwrap();
    assert_eq!(Store::open(&folder.file()).unwrap().projects().unwrap(), [project]);
}

/// A file from every earlier version is brought up to date and keeps its contents.
#[test]
fn older_files_are_upgraded() {
    let folder = Folder::new("older");
    let old = rusqlite::Connection::open(folder.file()).unwrap();
    old.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
    old.execute_batch(
        "PRAGMA user_version = 1; PRAGMA application_id = 0x4F415641;
         INSERT INTO projects (name) VALUES ('Musterhaus');
         INSERT INTO boqs (project_id, name, title) VALUES (1, 'LV 01', 'Rohbau');",
    )
    .unwrap();
    drop(old);
    let mut store = Store::open(&folder.file()).unwrap();
    let project = store.projects().unwrap().remove(0);
    assert_eq!(project.name, "Musterhaus");
    let boq = store.boqs(project.id).unwrap().remove(0).id;
    let offer = store.offer(boq, Lang::De).unwrap();
    store.save_offer(boq, &offer).unwrap();
    assert_eq!(Store::open(&folder.file()).unwrap().offer(boq, Lang::De).unwrap(), offer);
}

#[test]
fn other_files_are_refused_and_left_alone() {
    let folder = Folder::new("foreign");
    let text =
        b"This is not a database, and it is longer than one hundred bytes so that SQLite really looks at the header.";
    std::fs::write(folder.file(), text).unwrap();
    assert!(matches!(Store::open(&folder.file()), Err(Error::NotOpenAva)));
    assert_eq!(std::fs::read(folder.file()).unwrap(), text);

    std::fs::remove_file(folder.file()).unwrap();
    rusqlite::Connection::open(folder.file()).unwrap().execute_batch("CREATE TABLE notes (text)").unwrap();
    let before = std::fs::read(folder.file()).unwrap();
    assert!(matches!(Store::open(&folder.file()), Err(Error::NotOpenAva)));
    assert_eq!(std::fs::read(folder.file()).unwrap(), before);
}

#[test]
fn a_newer_file_is_refused() {
    let folder = Folder::new("newer");
    drop(Store::open(&folder.file()).unwrap());
    rusqlite::Connection::open(folder.file()).unwrap().pragma_update(None, "user_version", 999).unwrap();
    assert!(matches!(Store::open(&folder.file()), Err(Error::NewerSchema)));
}

/// Desktop application and MCP server work on the same file.
#[test]
fn several_connections_write_at_the_same_time() {
    let folder = Folder::new("parallel");
    let path = folder.file();
    // All of them find an empty file and want to create the tables.
    let workers: Vec<_> = (0..4)
        .map(|worker| {
            let path = path.clone();
            thread::spawn(move || {
                let mut store = Store::open(&path).unwrap();
                store.create_project(&format!("Projekt {worker}"), "").unwrap();
            })
        })
        .collect();
    workers.into_iter().for_each(|w| w.join().unwrap());

    let mut store = Store::open(&path).unwrap();
    let projects = store.projects().unwrap();
    assert_eq!(projects.len(), 4);
    let boq = store.create_boq(projects[0].id, &NewBoq::new("LV", "Titel")).unwrap().id;
    let title = store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id;
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let path = path.clone();
            thread::spawn(move || {
                let mut store = Store::open(&path).unwrap();
                for _ in 0..25 {
                    store.add_item(title, &NewItem::default()).unwrap();
                }
            })
        })
        .collect();
    workers.into_iter().for_each(|w| w.join().unwrap());

    // Nobody was given a number twice, and none was skipped.
    let tree = store.boq_tree(boq).unwrap();
    assert_eq!(tree.items().len(), 100);
    assert_eq!(tree.items()[99].item.number, "1000");
}

#[test]
fn a_missing_folder_is_created() {
    let folder = Folder::new("folder");
    let path = folder.0.join("a/b/test.db");
    Store::open(&path).unwrap();
    assert!(path.exists());
}

/// How the application notices that the assistant has written something.
#[test]
fn changes_of_others_are_noticed() {
    let folder = Folder::new("version");
    let mut mine = Store::open(&folder.file()).unwrap();
    let mut other = Store::open(&folder.file()).unwrap();
    let before = mine.data_version().unwrap();
    mine.create_project("Eigenes", "").unwrap();
    assert_eq!(mine.data_version().unwrap(), before);
    other.create_project("Fremdes", "").unwrap();
    assert_ne!(mine.data_version().unwrap(), before);
}
