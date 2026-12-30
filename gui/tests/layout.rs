//! No writing on top of other writing: in no view, window size or language, even with the
//! longest texts and the largest sums.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use eframe::egui::{self, Color32, Key, Pos2, Rect, accesskit::Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use openava_core::Store;
use openava_core::i18n::Lang;

const SIZES: [[f32; 2]; 4] = [[900.0, 520.0], [1100.0, 700.0], [1360.0, 820.0], [2200.0, 1200.0]];

/// Looks at the current view in every size and language and leaves it as it was.
fn look(window: &mut Window, view: &str) {
    for lang in [Lang::En, Lang::De] {
        window.state_mut().set_language(lang);
        for size in SIZES.iter().rev().chain([&SIZES[2]]) {
            window.set_size(vec2(size[0], size[1]));
            window.run();
            let found = overlaps(&window.output().shapes);
            assert!(found.is_empty(), "{view}, {lang:?}, {size:?}:\n{}", found.join("\n"));
        }
    }
}

fn first_row(window: &mut Window, oz: &str) {
    window.get_by_label(oz).click();
    window.run();
}

#[test]
fn empty_application() {
    let mut w = window(Store::open_in_memory().unwrap());
    look(&mut w, "nothing there");
    press(&mut w, "Katalog");
    look(&mut w, "empty catalogue");
}

#[test]
fn lv() {
    for (name, store) in [("large", large()), ("crowded", crowded())] {
        let mut w = window(store);
        if name == "large" {
            press(&mut w, "LV 01  Rohbauarbeiten");
        }
        look(&mut w, &format!("{name}: nothing selected"));
        let title = if name == "large" { "02.01" } else { "01.01" };
        first_row(&mut w, title);
        look(&mut w, &format!("{name}: title"));
        let item = if name == "large" { "02.01.0010" } else { "01.01.01.01.0010" };
        first_row(&mut w, item);
        look(&mut w, &format!("{name}: position"));

        w.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("Prüfung"))).click();
        w.run();
        look(&mut w, &format!("{name}: findings"));
        enter(&mut w, &format!("EP € {item}"), "falsch");
        look(&mut w, &format!("{name}: refused input"));
    }
}

#[test]
fn tenders() {
    for (name, xml) in [("tender", tender::TENDER.to_owned()), ("crowded tender", crowded_tender())] {
        let mut w = window(small());
        open_tender(&mut w, &format!("{name}.x83"), &xml);
        look(&mut w, &format!("{name}: import"));
        press(&mut w, "Einlesen");
        look(&mut w, name);
        // The first row is the client's note.
        let note = |n: &egui_kittest::kittest::AccessKitNode<'_>| {
            n.role() == Role::Label && n.value().is_some_and(|v| v == "Vertragsbedingungen")
        };
        w.get_by(note).click();
        w.run();
        look(&mut w, &format!("{name}: note"));
        let item = if name == "tender" { "01.01.0010" } else { "04.0001" };
        first_row(&mut w, item);
        look(&mut w, &format!("{name}: position"));
        w.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("Prüfung"))).click();
        w.run();
        look(&mut w, &format!("{name}: findings"));
        if name == "tender" {
            press(&mut w, "Angebot …");
            write(&mut w, "Firmenname", "Musterbau");
            press(&mut w, "Speichern");
            press(&mut w, "GAEB speichern …");
            look(&mut w, "tender: offer refused for want of an address");
            press(&mut w, "Abbrechen");
        } else {
            enter(&mut w, "EP € 04.0001", "99.999,99");
            enter(&mut w, "Zuschlag % 04.0100", "999,999999");
            first_row(&mut w, "04.0100");
            look(&mut w, "largest surcharge");
        }
    }
}

#[test]
fn catalogue() {
    let mut w = window(crowded());
    press(&mut w, "Katalog");
    look(&mut w, "catalogue");
    w.get_by_label("Betonstahl B500B").click();
    w.run();
    look(&mut w, "entry");
    w.get_by(|n| n.role() == Role::Label && n.value().is_some_and(|v| v.starts_with("{Breite}"))).click();
    w.run();
    look(&mut w, "long entry");
}

#[test]
fn dialogs_and_menus() {
    let store = crowded();
    let backup = temporary("layout.openava");
    store.back_up(&backup).unwrap();
    let mut w = window(store);
    choose(&mut w, Some(backup.clone()));
    press(&mut w, "Daten");
    look(&mut w, "data menu");
    press(&mut w, "Sicherung wiederherstellen …");
    look(&mut w, "restore");
    std::fs::remove_file(backup).unwrap();
    press(&mut w, "Abbrechen");
    let item = "01.01.01.01.0010";
    for button in ["+ Neues Projekt", "LV bearbeiten", "LV löschen"] {
        press(&mut w, button);
        look(&mut w, button);
        press(&mut w, "Abbrechen");
    }
    press(&mut w, "Firma");
    look(&mut w, "company");
    press(&mut w, "Abbrechen");
    press(&mut w, "Angebot …");
    look(&mut w, "offer");
    write(&mut w, "Einleitung", &"Sehr lange Einleitung. ".repeat(60));
    enter(&mut w, "Gültig bis", "bald");
    look(&mut w, "refused offer");
    press(&mut w, "Abbrechen");
    press(&mut w, "Menü für Lagerhalle Musterstadt");
    look(&mut w, "menu");
    w.key_press(Key::Escape);
    w.run();
    first_row(&mut w, item);
    for button in ["Löschen", "In den Katalog übernehmen …", "Aus Katalog …"] {
        press(&mut w, button);
        look(&mut w, button);
        if button == "Aus Katalog …" {
            write(&mut w, "Suchen", "breite");
            w.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("{Breite}"))).click();
            w.run();
            look(&mut w, "insertion with questions");
        }
        press(&mut w, "Abbrechen");
    }
    press(&mut w, "Kostengruppe (DIN 276): 331 Tragende Außenwände");
    look(&mut w, "cost groups");
    w.key_press(Key::Escape);
    w.run();

    press(&mut w, "Katalog");
    press(&mut w, "+ Eintrag");
    look(&mut w, "new entry");
    press(&mut w, "Abbrechen");
    w.get_by_label("Betonstahl B500B").click();
    w.run();
    press(&mut w, "+ Preis");
    look(&mut w, "new price");
}

/// The check itself must see an overlap, and must not mistake a covered text for one.
#[test]
fn the_check_works() {
    let found = |cover: bool, second: Pos2| {
        let mut w = Harness::new_ui(move |ui| {
            let painter = ui.painter();
            let font = egui::FontId::proportional(14.0);
            painter.text(pos2(20.0, 20.0), egui::Align2::LEFT_TOP, "unten", font.clone(), Color32::WHITE);
            if cover {
                painter.rect_filled(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)), 0.0, Color32::BLACK);
            }
            painter.text(second, egui::Align2::LEFT_TOP, "oben", font, Color32::WHITE);
        });
        w.run();
        overlaps(&w.output().shapes).len()
    };
    assert_eq!(found(false, pos2(30.0, 24.0)), 1);
    assert_eq!(found(true, pos2(30.0, 24.0)), 0);
    assert_eq!(found(false, pos2(20.0, 60.0)), 0);
}

/// Whoever opens a dialog in a small window must be able to answer it.
#[test]
fn dialog_buttons_stay_within_the_window() {
    let mut w = window(crowded());
    first_row(&mut w, "01.01.01.01.0010");
    w.set_size(vec2(900.0, 520.0));
    w.run();
    press(&mut w, "Aus Katalog …");
    write(&mut w, "Suchen", "breite");
    w.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("{Breite}"))).click();
    w.run();
    let window_rect = Rect::from_min_size(Pos2::ZERO, vec2(900.0, 520.0));
    let within = |w: &mut Window, buttons: &[&str]| {
        for button in buttons {
            let rect = w.get_by_role_and_label(Role::Button, button).rect();
            assert!(window_rect.contains_rect(rect), "{button} at {rect}");
        }
        press(w, "Abbrechen");
    };
    within(&mut w, &["Einfügen", "Abbrechen"]);
    press(&mut w, "Firma");
    within(&mut w, &["Speichern", "Abbrechen"]);
    press(&mut w, "Angebot …");
    within(&mut w, &["PDF speichern …", "Speichern", "Abbrechen"]);
}
