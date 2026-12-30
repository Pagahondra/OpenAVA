//! Renders the window to pictures, for looking at it without a screen:
//! `OPENAVA_PICTURES=<folder> cargo test -p openava-gui --test pictures -- --ignored`
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use eframe::egui::{Event, Theme, accesskit::Role};
use egui_kittest::kittest::Queryable;
use openava_core::Store;
use openava_core::din276::CostGroup;
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::pdf::offer_pdf;
use std::path::PathBuf;

fn folder() -> PathBuf {
    let folder = PathBuf::from(std::env::var_os("OPENAVA_PICTURES").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn picture(window: &mut Window, name: &str) {
    let folder = folder();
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
    let backup = temporary("picture.openava");
    window.state().store().back_up(&backup).unwrap();
    choose(&mut window, Some(backup.clone()));
    press(&mut window, "Daten");
    picture(&mut window, "19-data");
    press(&mut window, "Sicherung wiederherstellen …");
    picture(&mut window, "20-restore");
    std::fs::remove_file(backup).unwrap();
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

/// The LV on the landing page. Everything in it is invented.
fn showcase() -> Store {
    // Title, Kurztext, Langtext, quantity, unit, EP, cost group, kind
    let rows = [
        (0, "Baustelle einrichten", "Baustelle einrichten, vorhalten und räumen.", "1", "psch", "8.400,00", 391),
        (0, "Bauzaun aufstellen, Höhe 2 m", "Bauzaun aufstellen und vorhalten.", "140", "m", "9,60", 391),
        (1, "Oberboden abtragen, 20 cm", "Oberboden abtragen und lagern.", "62,5", "m³", "11,80", 511),
        (1, "Baugrube ausheben, bis 3 m", "Boden lösen, laden und abfahren.", "418", "m³", "18,45", 311),
        (1, "Boden verdichtet einbauen", "Gelagerten Boden lagenweise einbauen.", "96", "m³", "21,30", 311),
        (2, "Streifenfundament C25/30", "Fundamente aus Ortbeton, mit Schalung.", "24,75", "m³", "214,00", 322),
        (2, "Bodenplatte C25/30, 25 cm", "Bodenplatte aus Ortbeton, Oberfläche eben.", "285", "m²", "68,40", 322),
        (
            3,
            "Stahlbetonwand C25/30, 25 cm",
            "Wand aus Ortbeton C25/30, beidseitig geschalt.\n\nDicke: 25 cm\nHöhe: bis 3,00 m\nOberfläche: glatt",
            "186,4",
            "m²",
            "118,70",
            331,
        ),
        (3, "Wand als Fertigteil, 25 cm", "Wand aus Stahlbetonfertigteilen.", "186,4", "m²", "124,50", 331),
        (3, "Betonstahl B500B", "Betonstahl schneiden, biegen und verlegen.", "4,86", "t", "1.980,00", 351),
        (4, "Mauerwerk Hochlochziegel, 36,5 cm", "Außenwand in Dünnbettmörtel.", "212", "m²", "96,30", 331),
        (4, "Innenwand Kalksandstein, 17,5 cm", "Tragende Innenwand.", "164", "m²", "62,90", 341),
        (4, "Stundenlohn Facharbeiter", "Nur auf Anordnung.", "20", "h", "64,00", 331),
    ];
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&company()).unwrap();
    let project = store.create_project("Kita am Beispielweg", "Erfundenes Beispiel").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Rohbauarbeiten")).unwrap();
    store.create_boq(project.id, &NewBoq::new("LV 02", "Estricharbeiten")).unwrap();
    let other = store.create_project("Lagerhalle Musterstadt", "").unwrap();
    store.create_boq(other.id, &NewBoq::new("LV 01", "Erdarbeiten")).unwrap();
    let mut title = |parent, name: &str| store.add_section(boq.id, parent, SectionKind::Title, None, name).unwrap().id;
    let site = title(None, "Baustelleneinrichtung");
    let earth = title(None, "Erdarbeiten");
    let concrete = title(None, "Beton- und Stahlbetonarbeiten");
    let foundation = title(Some(concrete), "Gründung");
    let walls = title(Some(concrete), "Wände");
    let titles = [site, earth, foundation, walls, title(None, "Mauerarbeiten")];
    let trades = ["Baustelleneinrichtung", "Erdarbeiten", "Betonarbeiten", "Betonarbeiten", "Mauerarbeiten"];
    for (place, short, long, amount, unit, euros, group) in rows {
        let text = CatalogText {
            short_text: short.into(),
            long_text: long.into(),
            unit: unit.into(),
            trade: trades[place].into(),
            cost_group: Some(CostGroup::new(group).unwrap()),
        };
        let new = NewCatalogPrice {
            price: price(euros),
            valid_from: Some("2026-10-01".into()),
            source: PriceSource::Calculation,
            note: String::new(),
        };
        let entry = store.add_catalog_entry(&text, Some(&new)).unwrap().id;
        let item = store.insert_from_catalog(titles[place], entry, quantity(amount), &Default::default()).unwrap().id;
        let kind = match short {
            "Wand als Fertigteil, 25 cm" => ItemKind::Alternative,
            "Stundenlohn Facharbeiter" => ItemKind::Optional,
            _ => continue,
        };
        store.update_item(item, &ItemPatch { kind: Some(kind), ..ItemPatch::default() }).unwrap();
    }
    store
}

/// The pictures of the landing page, for `scripts/readme-pictures.sh`.
#[test]
#[ignore = "writes pictures; needs OPENAVA_PICTURES"]
fn for_the_readme() {
    // Without a pointer.
    let shot = |window: &mut Window, name: &str| {
        window.event(Event::PointerGone);
        window.run();
        picture(window, name);
    };
    let mut window = window_at(showcase(), 1.5);
    window.ctx.set_theme(Theme::Light);
    window.run();
    press(&mut window, "LV 01  Rohbauarbeiten");
    window.get_by_label("03.02.0010").click();
    window.run();
    shot(&mut window, "lv");
    window.ctx.set_theme(Theme::Dark);
    shot(&mut window, "lv-dark");
    window.ctx.set_theme(Theme::Light);
    press(&mut window, "Katalog");
    window.get_by_label("Betonstahl B500B").click();
    window.run();
    shot(&mut window, "catalogue");
    press(&mut window, "Leistungsverzeichnis");
    press(&mut window, "Angebot …");
    write(
        &mut window,
        "Empfänger, wie auf dem Umschlag",
        "Bauherrengemeinschaft Beispiel\nMusterallee 12\n54321 Beispielhausen",
    );
    shot(&mut window, "offer");

    let mut store = showcase();
    let project = store.projects().unwrap().into_iter().find(|p| p.name.starts_with("Kita")).unwrap();
    let boq = store.boqs(project.id).unwrap().remove(0);
    let offer = Offer {
        client: "Bauherrengemeinschaft Beispiel\nMusterallee 12\n54321 Beispielhausen".into(),
        ..store.offer(boq.id, Lang::De).unwrap()
    };
    store.save_offer(boq.id, &offer).unwrap();
    std::fs::write(folder().join("offer.pdf"), offer_pdf(&store, boq.id, Lang::De).unwrap()).unwrap();

    let mut window = window_at(small(), 1.5);
    window.ctx.set_theme(Theme::Light);
    open_tender(&mut window, "readme.x83", tender::TENDER);
    shot(&mut window, "import");
    press(&mut window, "Einlesen");
    for (oz, price) in [("01.01.0010", "84,50"), ("01.01.0010.A", "92"), ("02.0010", "12.500")] {
        enter(&mut window, &format!("EP € {oz}"), price);
    }
    for (oz, percent) in [("02.0020", "5"), ("02.0030", "2,5")] {
        enter(&mut window, &format!("Zuschlag % {oz}"), percent);
    }
    window.get_by_label("02.0030").click();
    window.run();
    shot(&mut window, "tender");
}
