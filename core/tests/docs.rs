//! The guides stay usable: every link leads somewhere, and the one for assistants stays short,
//! because it is read before every task.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

const MOST_WORDS: usize = 800;

fn guides() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let in_folder = |folder: PathBuf| {
        let files = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
        files.filter(|path| path.extension().is_some_and(|e| e == "md")).collect::<Vec<_>>()
    };
    [in_folder(root.clone()), in_folder(root.join("docs"))].concat()
}

/// The heading as GitHub turns it into a link target.
fn anchor(heading: &str) -> String {
    let kept = heading.trim().to_lowercase();
    kept.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).map(|c| if c == ' ' { '-' } else { c }).collect()
}

#[test]
fn links_lead_somewhere() {
    let mut checked = 0;
    for guide in guides() {
        let text = fs::read_to_string(&guide).unwrap();
        for link in text.split("](").skip(1).filter_map(|rest| rest.split(')').next()) {
            if link.contains("://") {
                continue;
            }
            let (file, heading) = link.split_once('#').unwrap_or((link, ""));
            let target = if file.is_empty() { guide.clone() } else { guide.parent().unwrap().join(file) };
            assert!(target.exists(), "{}: {link} does not exist", guide.display());
            if !heading.is_empty() {
                let text = fs::read_to_string(&target).unwrap();
                let mut headings =
                    text.lines().filter(|line| line.starts_with('#')).map(|l| anchor(l.trim_start_matches('#')));
                assert!(headings.any(|h| h == heading), "{}: no heading for {link}", guide.display());
            }
            checked += 1;
        }
    }
    assert!(checked >= 5, "only {checked} links found");
}

#[test]
fn the_guide_for_assistants_stays_short() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../AGENTS.md")).unwrap();
    let words = text.split_whitespace().count();
    assert!(words <= MOST_WORDS, "AGENTS.md has {words} words; move details to docs/");
}
