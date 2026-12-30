//! Work in the window from the first project to the priced LV. All data is invented.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use eframe::App as _;
use eframe::egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::Queryable;
use openava_core::din276::CostGroup;
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::{Money, Store};
use openava_gui::{FileKind, Request};

#[test]
fn from_nothing_to_a_priced_lv() {
    let mut w = window(Store::open_in_memory().unwrap());
    press(&mut w, "Neues Projekt");
    write(&mut w, "Name", "Musterhaus");
    press(&mut w, "Anlegen");

    press(&mut w, "Menü für Musterhaus");
    press(&mut w, "Neues LV");
    assert_eq!(value(&w, "Name"), "LV 01");
    // Enter confirms a dialog.
    enter(&mut w, "Bezeichnung", "Rohbau");

    press(&mut w, "+ Titel");
    enter(&mut w, "Titel 01", "Mauerarbeiten");
    press(&mut w, "+ Position");
    enter(&mut w, "Kurztext 01.0010", "Wand 24 cm");
    enter(&mut w, "Menge 01.0010", "12,5");
    enter(&mut w, "Einheit 01.0010", "m²");
    enter(&mut w, "EP € 01.0010", "1.080,00");

    let tree = tree(&w);
    assert_eq!(tree.sections[0].section.title, "Mauerarbeiten");
    let item = &tree.sections[0].items[0].item;
    assert_eq!((item.short_text.as_str(), item.unit.as_str()), ("Wand 24 cm", "m²"));
    // 12.5 × 1080 = 13500; 19 % of it 2565
    assert_eq!(item.total(), Some(Money::from_cents(1_350_000)));
    for shown in ["13.500,00 €", "2.565,00 €", "16.065,00 €"] {
        w.get_by_label(shown);
    }
}

#[test]
fn enter_goes_down_the_column() {
    let mut w = window(small());
    enter(&mut w, "EP € 01.0010", "51");
    // The cursor is in the next price, and typing replaces what is there.
    w.get_by(|n| n.role() == Role::TextInput && n.is_focused()).type_text("30,5");
    w.run();
    w.key_press(Key::Enter);
    w.run();
    let prices: Vec<_> = tree(&w).items().iter().map(|i| i.item.unit_price).collect();
    assert_eq!(prices, [Some(price("51")), Some(price("30,50"))]);
}

#[test]
fn what_the_core_refuses_stays_visible_until_corrected() {
    let mut w = window(small());
    enter(&mut w, "EP € 01.0010", "12.5");
    assert_eq!(value(&w, "EP € 01.0010"), "12.5");
    assert_eq!(tree(&w).items()[0].item.unit_price, Some(price("50")));
    w.get_by_label("Einheitspreis: ist keine gültige Zahl");

    // Work goes on elsewhere, and the wrong price is not forgotten.
    enter(&mut w, "Menge 01.0020", "7");
    assert_eq!(value(&w, "EP € 01.0010"), "12.5");

    enter(&mut w, "EP € 01.0010", "12,5");
    assert_eq!(value(&w, "EP € 01.0010"), "12,50");
    assert_eq!(tree(&w).items()[0].item.unit_price, Some(price("12,50")));
    assert!(w.query_by_label("Einheitspreis: ist keine gültige Zahl").is_none());
}

#[test]
fn escape_gives_up_the_input() {
    let mut w = window(small());
    write(&mut w, "Kurztext 01.0010", "Unsinn");
    w.key_press(Key::Escape);
    w.run();
    assert_eq!(value(&w, "Kurztext 01.0010"), "Wand 24 cm");
    assert_eq!(tree(&w).items()[0].item.short_text, "Wand 24 cm");
}

#[test]
fn an_emptied_price_is_no_price() {
    let mut w = window(small());
    write(&mut w, "EP € 01.0010", "x");
    w.key_press(Key::Backspace);
    w.run();
    w.key_press(Key::Enter);
    w.run();
    assert_eq!(tree(&w).items()[0].item.unit_price, None);
    w.get_by_label("2 Positionen ohne Preis");
}

#[test]
fn nothing_typed_is_lost_when_leaving() {
    // To the catalogue …
    let mut w = window(small());
    write(&mut w, "Kurztext 01.0010", "Wand 30 cm");
    press(&mut w, "Katalog");
    assert_eq!(tree(&w).items()[0].item.short_text, "Wand 30 cm");

    // … by selecting another row, with a text of the details …
    press(&mut w, "Leistungsverzeichnis");
    write(&mut w, "Langtext", "Mauerwerk herstellen");
    w.get_by_label("01.0020").click();
    w.run();
    assert_eq!(value(&w, "Langtext"), "");
    assert_eq!(tree(&w).items()[0].item.long_text, "Mauerwerk herstellen");

    // … by closing the window.
    write(&mut w, "Menge 01.0020", "33");
    w.state_mut().on_exit();
    assert_eq!(tree(&w).items()[1].item.quantity, quantity("33"));
}

#[test]
fn a_refused_text_keeps_the_lv_open_once() {
    let mut w = window(small());
    write(&mut w, "Einheit 01.0010", "Stück");
    press(&mut w, "Katalog");
    w.get_by_label("Einheit: höchstens 4 Zeichen erlaubt");
    assert_eq!(value(&w, "Einheit 01.0010"), "Stück");
    // Whoever insists may go.
    press(&mut w, "Katalog");
    assert_eq!(value(&w, "Suchen"), "");
}

#[test]
fn changes_from_outside_appear_without_disturbing() {
    let folder = std::env::temp_dir().join(format!("openava-gui-test-{}", std::process::id()));
    let path = folder.join("test.db");
    let mut other = Store::open(&path).unwrap();
    let project = other.create_project("Musterhaus", "").unwrap();
    let boq = other.create_boq(project.id, &NewBoq::new("LV 01", "Rohbau")).unwrap();
    let title = other.add_section(boq.id, None, SectionKind::Title, None, "Titel").unwrap();
    let item = other.add_item(title.id, &NewItem { short_text: "Wand".into(), ..NewItem::default() }).unwrap();

    let mut w = window(Store::open(&path).unwrap());
    write(&mut w, "Kurztext 01.0010", "Wand, verputzt");
    let patch = ItemPatch { unit_price: Some(Some(price("42"))), ..ItemPatch::default() };
    other.update_item(item.id, &patch).unwrap();
    other.add_item(title.id, &NewItem { short_text: "Decke".into(), ..NewItem::default() }).unwrap();
    w.run_steps(30);
    assert_eq!(value(&w, "Kurztext 01.0020"), "Decke");
    assert_eq!(value(&w, "Kurztext 01.0010"), "Wand, verputzt");
    w.key_press(Key::Enter);
    w.run();
    let item = other.item(item.id).unwrap();
    assert_eq!((item.short_text.as_str(), item.unit_price), ("Wand, verputzt", Some(price("42"))));

    // Even the open LV may disappear.
    other.delete_project(project.id).unwrap();
    w.run_steps(30);
    w.get_by_label("Noch kein Projekt");
    drop((w, other));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn deleting_asks_first() {
    let mut w = window(small());
    w.get_by_label("01.0010").click();
    w.run();
    press(&mut w, "Löschen");
    w.get_by_label("Position 01.0010 Wand 24 cm");
    // Enter must not destroy anything.
    w.key_press(Key::Enter);
    w.run();
    press(&mut w, "Abbrechen");
    assert_eq!(tree(&w).items().len(), 2);

    press(&mut w, "Löschen");
    press_last(&mut w, "Löschen");
    assert_eq!(tree(&w).items().len(), 1);
}

#[test]
fn a_dialog_with_a_wrong_answer_stays_open() {
    let mut w = window(small());
    press(&mut w, "Menü für Musterhaus");
    press(&mut w, "Neues LV");
    write(&mut w, "Bezeichnung", "Ausbau");
    write(&mut w, "Name", "LV 01");
    press(&mut w, "Anlegen");
    w.get_by_label("Im Projekt gibt es schon ein LV „LV 01“");
    write(&mut w, "Name", "LV 02");
    write(&mut w, "Umsatzsteuer %", "neunzehn");
    press(&mut w, "Anlegen");
    w.get_by_label("Umsatzsteuer: ist keine gültige Zahl");
    write(&mut w, "Umsatzsteuer %", "0");
    press(&mut w, "Anlegen");
    w.get_by_role_and_label(Role::Button, "LV 02  Ausbau");
    w.get_by_label("USt. 0 %");
}

#[test]
fn titles_lots_and_positions_go_where_expected() {
    let mut w = window(Store::open_in_memory().unwrap());
    press(&mut w, "Neues Projekt");
    enter(&mut w, "Name", "Musterhaus");
    press(&mut w, "Menü für Musterhaus");
    press(&mut w, "Neues LV");
    enter(&mut w, "Bezeichnung", "Rohbau");

    press(&mut w, "+ Los");
    press(&mut w, "+ Titel"); // in the selected Los
    press(&mut w, "+ Titel"); // next to the selected title
    press(&mut w, "+ Untertitel");
    press(&mut w, "+ Position");
    w.key_press_modifiers(Modifiers::COMMAND, Key::N);
    w.run();
    w.key_press_modifiers(Modifiers::COMMAND, Key::D);
    w.run();
    let tree = tree(&w);
    assert_eq!(tree.sections[0].section.kind, SectionKind::Lot);
    let titles: Vec<_> = tree.sections[0].children.iter().map(|node| node.oz.as_str()).collect();
    assert_eq!(titles, ["01.01", "01.02"]);
    let items: Vec<_> = tree.items().iter().map(|node| node.oz.clone()).collect();
    assert_eq!(items, ["01.02.01.0010", "01.02.01.0020", "01.02.01.0030"]);
}

#[test]
fn a_cost_group_is_found_and_set() {
    let mut w = window(small());
    w.get_by_label("01.0010").click();
    w.run();
    press(&mut w, "Kostengruppe (DIN 276): Keine");
    write(&mut w, "Nummer oder Bezeichnung", "tragende außen");
    press(&mut w, "331 Tragende Außenwände");
    assert_eq!(tree(&w).items()[0].item.cost_group, Some(CostGroup::new(331).unwrap()));
    w.get_by_label("331");
}

#[test]
fn a_finding_leads_to_its_position() {
    let mut w = window(small());
    press(&mut w, "Prüfung: 1 Warnung, 2 Hinweise");
    press(&mut w, "Warnung  01.0020  Der Einheitspreis fehlt");
    w.get_by_label("Position 01.0020");
}

#[test]
fn from_the_catalogue_with_placeholders() {
    let mut store = small();
    let text = CatalogText { short_text: "Estrich {Dicke} mm".into(), unit: "m²".into(), ..CatalogText::default() };
    let new = NewCatalogPrice {
        price: price("21,50"),
        valid_from: None,
        source: PriceSource::Calculation,
        note: String::new(),
    };
    store.add_catalog_entry(&text, Some(&new)).unwrap();
    let mut w = window(store);
    w.get_by_label("01.0010").click();
    w.run();
    press(&mut w, "Aus Katalog …");
    write(&mut w, "Suchen", "estri");
    press(&mut w, "Estrich {Dicke} mm 21,50 € / m²");
    write(&mut w, "Dicke", "65");
    w.get_by_label("Estrich 65 mm");
    write(&mut w, "Menge (m²)", "viel");
    press(&mut w, "Einfügen");
    w.get_by_label("Menge: ist keine gültige Zahl");
    enter(&mut w, "Menge (m²)", "80");
    let tree = tree(&w);
    let item = &tree.items()[2].item;
    assert_eq!((item.short_text.as_str(), item.quantity), ("Estrich 65 mm", quantity("80")));
    assert_eq!(item.unit_price, Some(price("21,50")));
    // The new position is selected.
    w.get_by_label("Position 01.0030");
}

#[test]
fn a_position_goes_to_the_catalogue_and_gets_new_prices() {
    let mut w = window(small());
    w.get_by_label("01.0010").click();
    w.run();
    press(&mut w, "In den Katalog übernehmen …");
    enter(&mut w, "Gewerk", "Mauerarbeiten");
    press(&mut w, "Katalog");
    write(&mut w, "Langtext", "Mauerwerk aus {Stein}");
    press(&mut w, "+ Preis");
    write(&mut w, "Einheitspreis €", "49,90");
    write(&mut w, "Gültig ab", "30.02.2024");
    press(&mut w, "Anlegen");
    w.get_by_label("Datum: ist kein gültiges Datum");
    write(&mut w, "Gültig ab", "1.3.2024");
    press(&mut w, "Anlegen");

    let store = w.state().store();
    let entry = store.search_catalog("", 10).unwrap().remove(0);
    assert_eq!((entry.trade.as_str(), entry.long_text.as_str()), ("Mauerarbeiten", "Mauerwerk aus {Stein}"));
    assert_eq!(entry.price, Some(price("50")));
    let prices = store.catalog_prices(entry.id).unwrap();
    assert_eq!((prices.len(), prices[1].valid_from.as_str()), (2, "2024-03-01"));

    press(&mut w, "Preis löschen 01.03.2024");
    press_last(&mut w, "Löschen");
    assert_eq!(w.state().store().catalog_prices(entry.id).unwrap().len(), 1);
}

#[test]
fn english_uses_its_own_notation() {
    let mut w = window(small());
    press(&mut w, "DE");
    assert_eq!(value(&w, "Quantity 01.0010"), "10");
    enter(&mut w, "EP € 01.0010", "1234.5");
    assert_eq!(value(&w, "EP € 01.0010"), "1234.50");
    assert_eq!(tree(&w).items()[0].item.unit_price, Some(price("1.234,50")));
}

/// The smallest window, the largest texts: nothing may overlap or panic.
#[test]
fn a_small_window_still_shows_the_sums() {
    let mut w = window(large());
    w.set_size(eframe::egui::vec2(900.0, 520.0));
    w.run();
    press(&mut w, "LV 01  Rohbauarbeiten");
    let net = w.get_by_label("Netto").rect();
    let check = w.get_by_label("Prüfung: 1 Fehler, 1 Warnung, 1 Hinweis").rect();
    assert!(check.right() <= net.left(), "{check} {net}");
    assert!(w.get_by_label("71.364,51 €").rect().right() <= 900.0);
}

/// Enter on a hit picks it. It must not insert it before the questions are answered.
#[test]
fn picking_by_keyboard_does_not_confirm() {
    let mut w = window(large());
    press(&mut w, "LV 01  Rohbauarbeiten");
    w.get_by_label("01.0010").click();
    w.run();
    press(&mut w, "Aus Katalog …");
    w.get_by_role_and_label(Role::Button, "Fundamentbeton C25/30 214,00 € / m³").focus();
    w.run();
    w.key_press(Key::Enter);
    w.run();
    assert_eq!(value(&w, "Menge (m³)"), "");
    enter(&mut w, "Menge (m³)", "3");
    assert_eq!(value(&w, "Menge 01.0030"), "3,000");
}

#[test]
fn from_the_company_to_the_pdf() {
    let mut w = window(small());
    let path = temporary("offer");
    let asked = choose(&mut w, Some(path.clone()));

    // The company comes first, then the offer that was asked for.
    press(&mut w, "Angebot …");
    write(&mut w, "Firmenname", "Musterbau GmbH");
    write(&mut w, "Anschrift", "Beispielweg 1");
    press(&mut w, "Speichern");
    write(&mut w, "Angebotsnummer", "2026/17");
    write(&mut w, "Datum", "30.12.2026");
    write(&mut w, "Gültig bis", "29.12.2026");
    write(&mut w, "Empfänger, wie auf dem Umschlag", "Max Mustermann");
    press(&mut w, "PDF speichern …");
    w.get_by_label("Gültig bis: liegt vor dem Angebotsdatum");
    assert!(asked.borrow().is_empty());

    write(&mut w, "Gültig bis", " ");
    press(&mut w, "PDF speichern …");
    assert_eq!(*asked.borrow(), [Request::Save(FileKind::Pdf, "Angebot 2026-17.pdf".into())]);
    let written = path.with_extension("pdf");
    assert!(std::fs::read(&written).unwrap().starts_with(b"%PDF-"));
    std::fs::remove_file(&written).unwrap();
    w.get_by_label(&format!("Gespeichert: {}", written.display()));

    let store = w.state().store();
    assert_eq!(store.company().unwrap().name, "Musterbau GmbH");
    let offer = store.offer(tree(&w).boq.id, Lang::De).unwrap();
    assert_eq!((offer.number.as_str(), offer.date.as_str(), offer.valid_until), ("2026/17", "2026-12-30", None));
    assert_eq!(offer.client, "Max Mustermann");
}

#[test]
fn an_offer_without_a_file() {
    let mut store = small();
    store.save_company(&company()).unwrap();
    let mut w = window(store);
    let asked = choose(&mut w, None);
    press(&mut w, "Angebot …");
    w.get_by_label("Vor dem Versenden noch zu klären:");
    w.get_by_label("01.0020  Der Einheitspreis fehlt");
    write(&mut w, "Angebotsnummer", "A 7");
    press(&mut w, "Speichern");
    assert!(asked.borrow().is_empty());
    assert_eq!(w.state().store().offer(tree(&w).boq.id, Lang::De).unwrap().number, "A 7");

    // The file dialog can be given up, and a folder that does not exist is reported.
    press(&mut w, "Angebot …");
    press(&mut w, "PDF speichern …");
    assert_eq!(asked.borrow().len(), 1);
    choose(&mut w, Some(temporary("missing").join("a.pdf")));
    press(&mut w, "Angebot …");
    press(&mut w, "PDF speichern …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die Datei konnte nicht gespeichert werden:")));
}

#[test]
fn a_logo_is_chosen_and_removed() {
    let mut store = small();
    store.save_company(&company()).unwrap();
    let mut w = window(store);
    let path = temporary("logo.png");
    image::RgbaImage::new(40, 20).save(&path).unwrap();
    choose(&mut w, Some(path.clone()));
    press(&mut w, "Firma");
    press(&mut w, "Bild auswählen …");
    w.get_by_label("Logo: ist hinterlegt");
    press(&mut w, "Speichern");
    assert_eq!(w.state().store().company().unwrap().logo, Some(std::fs::read(&path).unwrap()));

    std::fs::write(&path, "kein Bild").unwrap();
    press(&mut w, "Firma");
    press(&mut w, "Bild auswählen …");
    press(&mut w, "Speichern");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Logo: ist kein lesbares PNG- oder JPEG-Bild")));
    press(&mut w, "Entfernen");
    press(&mut w, "Speichern");
    assert_eq!(w.state().store().company().unwrap().logo, None);
    std::fs::remove_file(&path).unwrap();
}

/// The file dialog asks before it replaces a file, but only for the name it knows.
#[test]
fn an_added_ending_replaces_nothing() {
    let mut store = small();
    store.save_company(&company()).unwrap();
    let mut w = window(store);
    let path = temporary("existing");
    let existing = path.with_extension("pdf");
    std::fs::write(&existing, "wichtig").unwrap();
    choose(&mut w, Some(path));
    press(&mut w, "Angebot …");
    press(&mut w, "PDF speichern …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die Datei konnte nicht gespeichert werden:")));
    assert_eq!(std::fs::read(&existing).unwrap(), b"wichtig");

    // With its full name the person has already agreed to replacing it.
    choose(&mut w, Some(existing.clone()));
    press(&mut w, "Angebot …");
    press(&mut w, "PDF speichern …");
    assert!(std::fs::read(&existing).unwrap().starts_with(b"%PDF-"));
    std::fs::remove_file(&existing).unwrap();
}

#[test]
fn an_alternative_leaves_the_sum() {
    let mut w = window(small());
    enter(&mut w, "EP € 01.0020", "10");
    w.get_by_label("700,00 €");
    w.get_by_label("01.0020").click();
    w.run();
    let choose_kind = |w: &mut Window, from: &str, to: &str| {
        w.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(from)).click();
        w.run();
        press(w, to);
    };
    choose_kind(&mut w, "Normalposition", "Alternativposition");
    w.get_by_label("500,00 €");
    w.get_by_label("(200,00)");
    w.get_by_label("Alternative zu 01.0010 Wand 24 cm");

    // The first position is the one that could be replaced.
    w.get_by_label("01.0010").click();
    w.run();
    choose_kind(&mut w, "Normalposition", "Alternativposition");
    w.get_by_label("Zu dieser Position gibt es Alternativen; sie kann nicht selbst eine sein");
}

#[test]
fn a_tender_is_imported_and_priced() {
    let mut w = window(small());
    open_tender(&mut w, "tender.x83", tender::TENDER);
    for shown in ["Rohbau  Rohbauarbeiten Schule", "M-2027-04", "15.02.2027, 10:30 Uhr", "7", "Bitte beachten:"] {
        w.get_by_label(shown);
    }
    assert_eq!(w.state().store().projects().unwrap().len(), 1, "nothing is stored before it is confirmed");
    press(&mut w, "Einlesen");
    let projects = w.state().store().projects().unwrap();
    let project = projects.iter().find(|project| project.name == "Musterschule").unwrap().id;
    let boq = w.state().store().boqs(project).unwrap()[0].id;

    // There is nothing to change but what the client left open.
    assert!(w.query_by_role_and_label(Role::Button, "+ Titel").is_none());
    assert!(w.query_by_label("Kurztext 01.01.0010").is_none() && w.query_by_label("Menge 01.01.0010").is_none());
    w.key_press_modifiers(Modifiers::COMMAND, Key::D);
    w.run();
    enter(&mut w, "EP € 01.01.0010", "100");
    // Enter goes on to the next price, past the client's note.
    w.get_by(|n| n.role() == Role::TextInput && n.is_focused()).type_text("90,125");
    w.run();
    w.key_press(Key::Enter);
    w.run();
    w.get_by_label("Einheitspreis: höchstens 2 Nachkommastellen erlaubt");
    enter(&mut w, "EP € 01.01.0010.A", "90");
    assert_eq!(value(&w, "Menge 01.01.0030"), "", "the client leaves it open");
    enter(&mut w, "Menge 01.01.0030", "3");
    w.get_by_label("01.01.0010").click();
    w.run();
    enter(&mut w, "Bieterangabe 1: Fabrikat der Schalung", "Musterschalung");
    // From the last price Enter leads on to the percentage of the surcharges.
    enter(&mut w, "EP € 02.0010", "500");
    let field = |n: &egui_kittest::kittest::AccessKitNode<'_>| {
        n.role() == Role::TextInput && n.is_focused() && n.label().as_deref() == Some("Zuschlag % 02.0020")
    };
    w.get_by(field).type_text("5");
    w.run();
    w.key_press(Key::Enter);
    w.run();
    enter(&mut w, "Zuschlag % 02.0030", "2,5 %");
    w.get_by_label("02.0020").click();
    w.run();
    w.get_by_label("Zuschlag auf alle Positionen davor im Titel");
    w.get_by_label("Vorbemerkungen").click();
    w.run();
    w.get_by(|n| {
        n.role() == Role::MultilineTextInput && n.value().as_deref() == Some("Alle Maße sind am Bau zu prüfen.")
    });

    let store = w.state().store();
    let tree = store.boq_tree(boq).unwrap();
    // 125,5 × 100,00 + 500,00; the alternative does not count. Surcharges: 5 % of 500,00
    // and 2,5 % of 10 × 100,00 + 500,00
    assert_eq!(tree.sums().net.to_de(), "13.112,50");
    let items = tree.items();
    assert_eq!(items[3].item.quantity, quantity("3"));
    assert_eq!(store.bidder_texts(boq).unwrap()[&items[0].item.id][0].value, "Musterschalung");
}

#[test]
fn a_tender_is_answered_with_a_gaeb_file() {
    let mut store = small();
    store.save_company(&Company { address: "Musterstadt".into(), ..company() }).unwrap();
    let mut w = window(store);
    // An LV of one's own has nobody who would expect such a file.
    press(&mut w, "Angebot …");
    assert!(w.query_by_role_and_label(Role::Button, "GAEB speichern …").is_none());
    press(&mut w, "Abbrechen");

    open_tender(&mut w, "answer.x83", tender::TENDER);
    press(&mut w, "Einlesen");
    enter(&mut w, "EP € 02.0010", "12.500");
    let path = temporary("answer");
    let asked = choose(&mut w, Some(path.clone()));
    press(&mut w, "Angebot …");
    write(&mut w, "Angebotsnummer", "2027-4");
    press(&mut w, "GAEB speichern …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die GAEB-Datei braucht die Anschrift")));
    assert!(asked.borrow().is_empty());
    press(&mut w, "Abbrechen");
    press(&mut w, "Firma");
    write(&mut w, "Anschrift", "Beispielweg 1\n12345 Musterstadt");
    press(&mut w, "Speichern");

    press(&mut w, "Angebot …");
    press(&mut w, "GAEB speichern …");
    assert_eq!(*asked.borrow(), [Request::Save(FileKind::X84, "Angebot 2027-4.X84".into())]);
    let written = path.with_extension("X84");
    let xml = std::fs::read_to_string(&written).unwrap();
    std::fs::remove_file(&written).unwrap();
    assert!(xml.contains("<UP>12500.00</UP>") && xml.contains("<AwardNo>M-2027-04</AwardNo>"));
    w.get_by_label(&format!("Gespeichert: {}", written.display()));
}

#[test]
fn an_lv_of_ones_own_is_saved_as_a_tender() {
    let mut store = small();
    store.save_company(&Company { address: "Musterstadt".into(), ..company() }).unwrap();
    let mut w = window(store);
    let path = temporary("own");
    let asked = choose(&mut w, Some(path.clone()));
    press(&mut w, "Als GAEB speichern …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die GAEB-Datei braucht die Anschrift")));
    assert!(asked.borrow().is_empty());
    press(&mut w, "Firma");
    write(&mut w, "Anschrift", "Beispielweg 1\n12345 Musterstadt");
    press(&mut w, "Speichern");

    // What is still being typed belongs into the file.
    write(&mut w, "Kurztext 01.0010", "Wand 30 cm");
    press(&mut w, "Als GAEB speichern …");
    assert_eq!(*asked.borrow(), [Request::Save(FileKind::X83, "LV 01 Rohbau.X83".into())]);
    let written = path.with_extension("X83");
    let xml = std::fs::read_to_string(&written).unwrap();
    std::fs::remove_file(&written).unwrap();
    assert!(xml.contains("<DP>83</DP>") && xml.contains("Wand 30 cm") && !xml.contains("<UP>"));
    w.get_by_label(&format!("Gespeichert: {}", written.display()));

    // A client's LV is not ours to send out.
    open_tender(&mut w, "theirs.x83", tender::TENDER);
    press(&mut w, "Einlesen");
    assert!(w.query_by_role_and_label(Role::Button, "Als GAEB speichern …").is_none());
}

#[test]
fn a_tender_goes_into_an_existing_project_or_nowhere() {
    let mut w = window(small());
    open_tender(&mut w, "existing.x83", tender::TENDER);
    press(&mut w, "Abbrechen");
    assert_eq!(w.state().store().projects().unwrap().len(), 1);

    open_tender(&mut w, "existing.x83", tender::TENDER);
    w.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some("Neues Projekt: Musterschule")).click();
    w.run();
    press(&mut w, "Musterhaus");
    press(&mut w, "Einlesen");
    let store = w.state().store();
    let project = store.projects().unwrap().remove(0).id;
    assert_eq!(store.boqs(project).unwrap().len(), 2);

    // What is no tender is refused with a reason.
    open_tender(&mut w, "offer.x84", &tender::TENDER.replace("<DP>83</DP>", "<DP>84</DP>"));
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Nur Ausschreibungen (X81 bis X83)")));
    choose(&mut w, Some(temporary("not there")));
    press(&mut w, "Ausschreibung einlesen …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die Datei konnte nicht gelesen werden:")));
}

#[test]
fn all_data_are_saved_and_restored() {
    let mut store = small();
    store.save_company(&company()).unwrap();
    let mut w = window(store);
    let path = temporary("backup");
    let file = path.with_extension("openava");
    let asked = choose(&mut w, Some(path.clone()));
    let menu = |w: &mut Window, entry: &str| {
        press(w, "Daten");
        press(w, entry);
    };
    // What is still being typed belongs into the backup.
    write(&mut w, "Kurztext 01.0010", "Wand 30 cm");
    menu(&mut w, "Sicherung speichern …");
    let today = w.state().store().today().unwrap();
    assert_eq!(*asked.borrow(), [Request::SaveBackup(format!("OpenAVA {today}.openava"))]);
    w.get_by_label(&format!("Sicherung gespeichert: {}", file.display()));
    // Nobody was asked about replacing it.
    menu(&mut w, "Sicherung speichern …");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die Sicherung konnte nicht geschrieben werden")));

    enter(&mut w, "Kurztext 01.0010", "Etwas anderes");
    choose(&mut w, Some(file.clone()));
    menu(&mut w, "Sicherung wiederherstellen …");
    for line in ["Musterbau GmbH", "Musterhaus (1 LV)"] {
        w.get_by_label(line);
    }
    press(&mut w, "Abbrechen");
    assert_eq!(value(&w, "Kurztext 01.0010"), "Etwas anderes");
    menu(&mut w, "Sicherung wiederherstellen …");
    press(&mut w, "Wiederherstellen");
    assert_eq!(value(&w, "Kurztext 01.0010"), "Wand 30 cm");
    w.get_by(|n| n.value().is_some_and(|v| v.starts_with("Die Sicherung ist wiederhergestellt.")));

    std::fs::write(&file, "something else").unwrap();
    menu(&mut w, "Sicherung wiederherstellen …");
    w.get_by_label("Die Datei ist keine OpenAVA-Datenbank");
    std::fs::remove_file(file).unwrap();
}
