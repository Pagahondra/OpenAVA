//! Renders the window to pictures, for looking at it without a screen:
//! `OPENAVA_PICTURES=<folder> cargo test -p openava-gui --test pictures -- --ignored`
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use eframe::egui::{Theme, accesskit::Role};
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;

fn picture(window: &mut Window, name: &str) {
    let folder = PathBuf::from(std::env::var_os("OPENAVA_PICTURES").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    window.render().unwrap().save(folder.join(format!("{name}.png"))).unwrap();
}

#[test]
#[ignore = "writes pictures; needs OPENAVA_PICTURES"]
fn all_views() {
    let mut window = window(large());
    window.ctx.set_theme(Theme::Light);
    window.run();
    press(&mut window, "LV 01  Rohbauarbeiten");
    picture(&mut window, "1-lv");
    window.get_by_label("Kurztext 02.02.0010").click();
    window.run();
    press(&mut window, "Prüfung: 1 Fehler, 1 Warnung, 1 Hinweis");
    picture(&mut window, "2-position");
    write(&mut window, "EP € 03.0020", "12.5");
    window.key_press(eframe::egui::Key::Tab);
    window.run();
    picture(&mut window, "3-refused");
    for (oz, kind) in [("01.0020", "Bedarfsposition ohne Gesamtbetrag"), ("03.0020", "Alternativposition")] {
        window.get_by_label(oz).click();
        window.run();
        window.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Normalposition")).click();
        window.run();
        press(&mut window, kind);
    }
    picture(&mut window, "12-kinds");
    press(&mut window, "Aus Katalog …");
    window.get_by_role_and_label(Role::Button, "Stahlbetonwand C25/30, Dicke {Dicke} cm 118,70 € / m²").click();
    window.run();
    picture(&mut window, "4-insert");
    press(&mut window, "Abbrechen");
    press(&mut window, "Katalog");
    window.get_by_label("Betonstahl B500B").click();
    window.run();
    picture(&mut window, "5-catalogue");
    press(&mut window, "Leistungsverzeichnis");
    press(&mut window, "Angebot …");
    write(&mut window, "Firmenname", "Musterbau GmbH");
    write(&mut window, "Anschrift", "Beispielweg 1\n12345 Musterstadt");
    picture(&mut window, "10-company");
    press(&mut window, "Speichern");
    write(
        &mut window,
        "Empfänger, wie auf dem Umschlag",
        "Bauherrengemeinschaft Beispiel\nMusterallee 12\n54321 Beispielhausen",
    );
    picture(&mut window, "11-offer");
    press(&mut window, "Abbrechen");
    window.ctx.set_theme(Theme::Dark);
    press(&mut window, "Leistungsverzeichnis");
    picture(&mut window, "6-dark");
    window.set_size(eframe::egui::vec2(900.0, 520.0));
    window.run();
    picture(&mut window, "7-small");

    let mut window = common::window(crowded());
    window.ctx.set_theme(Theme::Light);
    window.set_size(eframe::egui::vec2(1100.0, 700.0));
    window.run();
    window.get_by_label("01.01.01.01.0010").click();
    window.run();
    picture(&mut window, "8-crowded");
    press(&mut window, "Aus Katalog …");
    write(&mut window, "Suchen", "breite");
    window.get_by(|n| n.label().is_some_and(|l| l.starts_with("{Breite}"))).click();
    window.run();
    picture(&mut window, "9-crowded-dialog");

    let mut window = common::window(small());
    window.ctx.set_theme(Theme::Light);
    open_tender(&mut window, "picture.x83", tender::TENDER);
    picture(&mut window, "13-import");
    press(&mut window, "Einlesen");
    for (oz, price) in [("01.01.0010", "84,50"), ("01.01.0010.A", "92"), ("02.0010", "12.500")] {
        enter(&mut window, &format!("EP € {oz}"), price);
    }
    window.get_by_label("01.01.0010").click();
    window.run();
    window.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("Prüfung"))).click();
    window.run();
    picture(&mut window, "14-tender");
    window.get_by_label("Vorbemerkungen").click();
    window.run();
    picture(&mut window, "15-note");
    for (oz, percent) in [("02.0020", "5"), ("02.0030", "2,5")] {
        enter(&mut window, &format!("Zuschlag % {oz}"), percent);
    }
    window.get_by_label("02.0030").click();
    window.run();
    picture(&mut window, "17-surcharge");
    press(&mut window, "Angebot …");
    write(&mut window, "Firmenname", "Musterbau GmbH");
    write(&mut window, "Anschrift", "Beispielweg 1\n12345 Musterstadt");
    press(&mut window, "Speichern");
    picture(&mut window, "18-answer");

    let mut window = common::window(small());
    window.ctx.set_theme(Theme::Light);
    window.set_size(eframe::egui::vec2(1100.0, 700.0));
    open_tender(&mut window, "crowded picture.x83", &crowded_tender());
    picture(&mut window, "16-crowded-import");
}
