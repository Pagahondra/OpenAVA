//! The database as a file: reopening, foreign files, several users at once.
#![allow(clippy::unwrap_used)]

mod tender;

use std::path::{Path, PathBuf};
use std::thread;

use openava_core::i18n::Lang;
use openava_core::model::{Company, NewBoq, NewItem, SectionKind};
use openava_core::{Error, Store, gaeb};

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

/// Everything there is, as text, to compare two databases.
fn contents(store: &Store) -> String {
    let mut all = format!("{:?}{:?}", store.company().unwrap(), store.search_catalog("", usize::MAX).unwrap());
    for project in store.projects().unwrap() {
        all += &format!("{project:?}");
        for boq in store.boqs(project.id).unwrap() {
            all += &format!("{:?}{:?}", store.boq_tree(boq.id).unwrap(), store.offer(boq.id, Lang::De).unwrap());
        }
    }
    all
}

fn fill(store: &mut Store, name: &str) {
    let company = Company { name: "Musterbau".into(), logo: None, ..Company::default() };
    store.save_company(&company).unwrap();
    let project = store.create_project(name, "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Rohbau")).unwrap().id;
    let title = store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id;
    for n in 0..50 {
        store.add_item(title, &NewItem { short_text: format!("Wand {n}"), ..NewItem::default() }).unwrap();
    }
    store.import_tender(None, &gaeb::read(tender::TENDER.as_bytes()).unwrap()).unwrap();
}

fn files_in(folder: &Path) -> Vec<String> {
    let names = std::fs::read_dir(folder).into_iter().flatten().map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

#[test]
fn a_backup_brings_everything_back() {
    let folder = Folder::new("backup");
    let mut store = Store::open(&folder.file()).unwrap();
    fill(&mut store, "Musterhaus");
    let before = contents(&store);
    let backup = folder.0.join("Größe & Maß.openava");
    std::fs::write(&backup, "an earlier file, which is replaced").unwrap();
    store.back_up(&backup).unwrap();
    let saved = std::fs::read(&backup).unwrap();

    // Another process has the database open and sees the change.
    let other = Store::open(&folder.file()).unwrap();
    let seen = other.data_version().unwrap();
    store.create_project("Danach", "").unwrap();
    let after = contents(&store);
    let read = Store::read_backup(&backup).unwrap();
    assert_eq!(contents(&read), before);
    let kept = store.restore(&read).unwrap().unwrap();
    assert_eq!(contents(&store), before);
    assert_eq!(contents(&other), before);
    assert_ne!(other.data_version().unwrap(), seen);

    // What was there before is put aside, each time in a file of its own.
    // On macOS the temporary folder is a link, and the store names the folder behind it.
    let real = |path: &Path| path.canonicalize().unwrap();
    assert_eq!(real(kept.parent().unwrap()), real(&folder.0.join("Sicherungen")));
    assert!(kept.to_str().unwrap().ends_with("vor dem Wiederherstellen.openava"), "{kept:?}");
    assert_eq!(contents(&Store::read_backup(&kept).unwrap()), after);
    let second = store.restore(&read).unwrap().unwrap();
    assert!(second != kept && kept.exists() && second.exists());

    // The backup itself stays as it is, nothing is left behind, and work goes on.
    assert_eq!(std::fs::read(&backup).unwrap(), saved);
    let left: Vec<_> = files_in(&folder.0).into_iter().filter(|name| name.starts_with(".openava")).collect();
    assert_eq!(left, [""; 0]);
    store.create_project("Weiter", "").unwrap();
    drop((store, other));
    assert_eq!(Store::open(&folder.file()).unwrap().projects().unwrap().len(), 3);
}

#[test]
fn an_empty_database_takes_a_backup_without_keeping_a_copy() {
    let folder = Folder::new("fresh");
    let mut old = Store::open_in_memory().unwrap();
    fill(&mut old, "Musterhaus");
    let backup = folder.0.join("backup.openava");
    old.back_up(&backup).unwrap();
    let mut fresh = Store::open(&folder.file()).unwrap();
    assert_eq!(fresh.restore(&Store::read_backup(&backup).unwrap()).unwrap(), None);
    assert_eq!(contents(&fresh), contents(&old));
    assert!(!folder.0.join("Sicherungen").exists());
}

#[test]
fn what_is_no_sound_backup_is_refused() {
    let folder = Folder::new("unsound");
    let mut store = Store::open(&folder.file()).unwrap();
    fill(&mut store, "Musterhaus");
    let backup = folder.0.join("backup.openava");
    store.back_up(&backup).unwrap();
    let good = std::fs::read(&backup).unwrap();
    let refused = |change: &dyn Fn(&Path)| {
        std::fs::write(&backup, &good).unwrap();
        change(&backup);
        Store::read_backup(&backup).unwrap_err()
    };
    let sql =
        |sql: &'static str| move |path: &Path| rusqlite::Connection::open(path).unwrap().execute_batch(sql).unwrap();

    assert!(matches!(refused(&|path| std::fs::remove_file(path).unwrap()), Error::Database(_)));
    assert!(matches!(refused(&|path| std::fs::write(path, "").unwrap()), Error::NotOpenAva));
    assert!(matches!(refused(&|path| std::fs::write(path, "text ".repeat(100)).unwrap()), Error::NotOpenAva));
    assert!(matches!(refused(&|path| std::fs::write(path, &good[..good.len() / 2]).unwrap()), Error::DamagedBackup));
    let hole = |path: &Path| {
        let mut bytes = good.clone();
        bytes[4096 * 3..4096 * 6].fill(0x5A);
        std::fs::write(path, bytes).unwrap();
    };
    assert!(matches!(refused(&hole), Error::DamagedBackup));
    assert!(matches!(refused(&sql("PRAGMA user_version = 999")), Error::NewerSchema));
    assert!(matches!(refused(&sql("DROP TABLE tenders")), Error::DamagedBackup));
    assert!(matches!(refused(&sql("PRAGMA foreign_keys = 0; DELETE FROM projects")), Error::DamagedBackup));
    let trigger = "CREATE TRIGGER t AFTER INSERT ON projects BEGIN DELETE FROM boqs; END";
    assert!(matches!(refused(&sql(trigger)), Error::DamagedBackup));
}

#[test]
fn a_backup_that_cannot_be_written_harms_nothing() {
    let folder = Folder::new("unwritable");
    let mut store = Store::open(&folder.file()).unwrap();
    fill(&mut store, "Musterhaus");
    let missing = folder.0.join("not there/backup.openava");
    assert!(matches!(store.back_up(&missing), Err(Error::BackupFailed(_))));

    // Something else is in the place of the folder for copies: then the data are not replaced.
    let read = Store::open_in_memory().unwrap();
    std::fs::write(folder.0.join("Sicherungen"), "in the way").unwrap();
    let before = contents(&store);
    assert!(matches!(store.restore(&read), Err(Error::BackupFailed(_))));
    assert_eq!(contents(&store), before);
}

/// Without a copy there is no way back to the version before.
#[test]
fn a_copy_is_kept_before_an_upgrade() {
    let folder = Folder::new("upgrade");
    let old = |path: &Path| {
        let old = rusqlite::Connection::open(path).unwrap();
        old.execute_batch(include_str!("../migrations/0001_initial.sql")).unwrap();
        old.execute_batch(
            "PRAGMA user_version = 1; PRAGMA application_id = 0x4F415641; INSERT INTO projects (name) VALUES ('Alt');",
        )
        .unwrap();
    };
    old(&folder.file());
    std::fs::write(folder.0.join("Sicherungen"), "in the way").unwrap();
    assert!(matches!(Store::open(&folder.file()), Err(Error::NoCopyBeforeUpgrade(_))));
    let version = |path: &Path| {
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0)).unwrap()
    };
    assert_eq!(version(&folder.file()), 1, "nothing was changed");

    std::fs::remove_file(folder.0.join("Sicherungen")).unwrap();
    drop(Store::open(&folder.file()).unwrap());
    let copies = files_in(&folder.0.join("Sicherungen"));
    assert_eq!(copies.len(), 1);
    assert!(copies[0].starts_with("test ") && copies[0].ends_with(" vor der Umstellung.openava"), "{copies:?}");
    let copy = folder.0.join("Sicherungen").join(&copies[0]);
    assert_eq!(version(&copy), 1, "the copy has the old format");
    assert_eq!(Store::read_backup(&copy).unwrap().projects().unwrap()[0].name, "Alt");
    // Only once.
    drop(Store::open(&folder.file()).unwrap());
    assert_eq!(files_in(&folder.0.join("Sicherungen")).len(), 1);
}
