//! The window driven like a user drives it: by clicking on what is written there and by typing.
//! All data is invented.
#![allow(dead_code, clippy::unwrap_used)]

mod overlap;
/// The same invented tenders as in the tests of the core.
#[path = "../../../core/tests/tender/mod.rs"]
pub mod tender;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::channel;

use eframe::egui::{Key, Modifiers, accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use openava_core::din276::CostGroup;
use openava_core::model::*;
use openava_core::{Quantity, Store, UnitPrice};
use openava_gui::{App, Request};

#[allow(unused_imports)]
pub use overlap::overlaps;

pub type Window = Harness<'static, App>;

pub fn window(store: Store) -> Window {
    window_at(store, 1.0)
}

/// On a screen with this many pixels per point.
pub fn window_at(store: Store, pixels: f32) -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(1360.0, 820.0))
        .with_pixels_per_point(pixels)
        .with_step_dt(0.05)
        .with_max_steps(200)
        .build_eframe(move |cc| App::new(cc, store));
    window.run();
    window
}

pub fn press(window: &mut Window, label: &str) {
    window.get_by_role_and_label(Role::Button, label).click();
    window.run();
}

/// For a dialog whose button is called like one behind it.
pub fn press_last(window: &mut Window, label: &str) {
    window.get_all_by_role_and_label(Role::Button, label).last().unwrap().click();
    window.run();
}

/// Replaces the content of a field and leaves it with Enter.
pub fn enter(window: &mut Window, label: &str, text: &str) {
    write(window, label, text);
    window.key_press(Key::Enter);
    window.run();
}

/// Replaces the content of a field; the cursor stays in it.
pub fn write(window: &mut Window, label: &str, text: &str) {
    let field = window.get_by(|node| is_field(node) && node.label().as_deref() == Some(label));
    field.focus();
    window.run();
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    window.run();
    window.get_by(|node| is_field(node) && node.label().as_deref() == Some(label)).type_text(text);
    window.run();
}

pub fn value(window: &Window, label: &str) -> String {
    window.get_by(|node| is_field(node) && node.label().as_deref() == Some(label)).value().unwrap_or_default()
}

fn is_field(node: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
    matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
}

/// Answers the file dialog with this path, and notes what was asked.
pub fn choose(window: &mut Window, path: Option<PathBuf>) -> Rc<RefCell<Vec<Request>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let notes = asked.clone();
    window.state_mut().set_chooser(Box::new(move |request, _, _| {
        notes.borrow_mut().push(request.clone());
        let (sender, receiver) = channel();
        sender.send(path.clone()).unwrap();
        receiver
    }));
    asked
}

/// A name in the folder for temporary files that no other test uses.
pub fn temporary(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("openava-{}-{name}", std::process::id()))
}

/// Opens the dialog for importing this file.
pub fn open_tender(window: &mut Window, name: &str, xml: &str) {
    let path = temporary(name);
    std::fs::write(&path, xml).unwrap();
    choose(window, Some(path.clone()));
    press(window, "Ausschreibung einlesen …");
    std::fs::remove_file(path).unwrap();
}

/// The tender with texts as long as a file may bring them, and a notice for every position.
pub fn crowded_tender() -> String {
    let long = "Außenwandbekleidungen und Innenwandanstriche, ".repeat(12);
    let items: String = (1..60).map(|n| tender::item(&format!("{n:04}"), "99999999.999", &long)).collect();
    // The second row, so that it is on screen.
    let surcharge = tender::surcharge("0100", "AllInCat", &[]).replace("Zuschlag<", &format!("{long}<"));
    let items = items.replacen(r#"<Item ID="I0002""#, &format!(r#"{surcharge}<Item ID="I0002""#), 1);
    let more = format!(
        r#"<BoQCtgy ID="X" RNoPart="04"><LblTx><span>{long}</span></LblTx><BoQBody><Itemlist>{}</Itemlist></BoQBody></BoQCtgy>"#,
        items.replace("<QU>m</QU>", "<QU>Kubikmeter</QU>")
    );
    let mut xml = tender::TENDER.to_owned();
    for (short, long) in [
        ("Musterschule", long.as_str()),
        ("Hochbauamt", &long),
        ("M-2027-04", &long),
        ("Rohbauarbeiten Schule", &long),
        ("Fabrikat der Schalung", &long),
        ("Vorbemerkungen", &long),
        ("Alle Maße sind am Bau zu prüfen.", &long),
        ("C25/30, 25 cm", &long),
    ] {
        xml = xml.replace(short, long);
    }
    xml.replacen(r#"<BoQCtgy ID="C1""#, &format!(r#"{more}<BoQCtgy ID="C1""#), 1)
}

pub fn price(text: &str) -> UnitPrice {
    UnitPrice::parse_de(text).unwrap()
}

pub fn quantity(text: &str) -> Quantity {
    Quantity::parse_de(text).unwrap()
}

/// The only LV of the store.
pub fn tree(window: &Window) -> BoqTree {
    let store = window.state().store();
    let project = store.projects().unwrap().remove(0);
    store.boq_tree(store.boqs(project.id).unwrap().remove(0).id).unwrap()
}

pub fn company() -> Company {
    Company {
        name: "Musterbau GmbH".into(),
        address: "Beispielweg 1\n12345 Musterstadt".into(),
        contact: "Telefon 01234 567890\nwww.example.com".into(),
        footer: "Steuernummer 00/000/00000 · Musterbank".into(),
        logo: None,
    }
}

/// An empty LV with one title.
pub fn small() -> Store {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Rohbau")).unwrap();
    let title = store.add_section(boq.id, None, SectionKind::Title, None, "Mauerarbeiten").unwrap();
    for (text, quantity, price) in [("Wand 24 cm", "10", Some("50")), ("Wand 11,5 cm", "20", None)] {
        let new = NewItem {
            short_text: text.into(),
            quantity: Quantity::parse(quantity).unwrap(),
            unit: "m²".into(),
            unit_price: price.map(|p| UnitPrice::parse(p).unwrap()),
            ..NewItem::default()
        };
        store.add_item(title.id, &new).unwrap();
    }
    store
}

/// A larger LV with everything that can appear in the window.
pub fn large() -> Store {
    let mut store = Store::open_in_memory().unwrap();
    let mut add = |short: &str, long: &str, unit: &str, trade: &str, group: u16, euros: &str| {
        let text = CatalogText {
            short_text: short.into(),
            long_text: long.into(),
            unit: unit.into(),
            trade: trade.into(),
            cost_group: Some(CostGroup::new(group).unwrap()),
        };
        let new = |euros: &str, date: Option<&str>, source| NewCatalogPrice {
            price: price(euros),
            valid_from: date.map(str::to_owned),
            source,
            note: String::new(),
        };
        let entry = store.add_catalog_entry(&text, Some(&new(euros, None, PriceSource::Calculation))).unwrap();
        store.add_catalog_price(entry.id, &new("9,50", Some("2024-03-01"), PriceSource::Supplier)).unwrap();
        entry.id
    };
    let entries = [
        add(
            "Oberboden abtragen, {Dicke} cm",
            "Oberboden profilgerecht abtragen und seitlich lagern.\nAbtragsdicke {Dicke} cm.",
            "m³",
            "Erdarbeiten",
            511,
            "11,80",
        ),
        add(
            "Baugrubenaushub, Bodenklasse {Klasse}",
            "Boden lösen, laden und abfahren.",
            "m³",
            "Erdarbeiten",
            311,
            "18,45",
        ),
        add(
            "Fundamentbeton C25/30",
            "Streifenfundamente aus Ortbeton herstellen, einschließlich Schalung.",
            "m³",
            "Betonarbeiten",
            322,
            "214,00",
        ),
        add(
            "Stahlbetonwand C25/30, Dicke {Dicke} cm",
            "Wand aus Ortbeton, beidseitig geschalt.",
            "m²",
            "Betonarbeiten",
            331,
            "118,70",
        ),
        add(
            "Betonstahl B500B",
            "Betonstahl liefern, schneiden, biegen und verlegen.",
            "t",
            "Betonarbeiten",
            351,
            "1.980,00",
        ),
        add(
            "Mauerwerk Hochlochziegel, Dicke {Dicke} cm",
            "Außenwand aus Hochlochziegeln in Dünnbettmörtel.",
            "m²",
            "Mauerarbeiten",
            331,
            "96,30",
        ),
    ];
    let project = store.create_project("Musterhaus am Beispielweg", "Erfundenes Beispiel").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Rohbauarbeiten")).unwrap();
    store.create_boq(project.id, &NewBoq::new("LV 02", "Estricharbeiten")).unwrap();
    let other = store.create_project("Lagerhalle Musterstadt", "").unwrap();
    store.create_boq(other.id, &NewBoq::new("LV 01", "Erdarbeiten und Außenanlagen")).unwrap();

    let mut title = |parent, name: &str| store.add_section(boq.id, parent, SectionKind::Title, None, name).unwrap().id;
    let earth = title(None, "Erdarbeiten");
    let concrete = title(None, "Beton- und Stahlbetonarbeiten");
    let foundation = title(Some(concrete), "Gründung");
    let walls = title(Some(concrete), "Wände");
    let masonry = title(None, "Mauerarbeiten");
    let values = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
        pairs.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect()
    };
    let mut insert = |section, entry: usize, amount: &str, pairs: &[(&str, &str)]| {
        store.insert_from_catalog(section, entries[entry], quantity(amount), &values(pairs)).unwrap().id
    };
    insert(earth, 0, "62,5", &[("Dicke", "20")]);
    insert(earth, 1, "418", &[]);
    insert(foundation, 2, "24,75", &[]);
    insert(foundation, 4, "1,86", &[]);
    insert(walls, 3, "186,4", &[("Dicke", "25")]);
    insert(masonry, 5, "212", &[("Dicke", "36,5")]);
    let new = NewItem {
        short_text: "Öffnungen anlegen, Einzelgröße bis 2,5 m²".into(),
        quantity: quantity("14"),
        unit: "St".into(),
        ..NewItem::default()
    };
    store.add_item(masonry, &new).unwrap();
    store
}

/// As long as the core allows, and sums in the millions.
pub fn crowded() -> Store {
    let mut store = large();
    store.save_company(&company()).unwrap();
    let long = |length: usize| {
        "Außenwandbekleidungen und Innenwandanstriche, ".chars().cycle().take(length).collect::<String>()
    };
    let project = store.create_project(&format!("AA {}", long(55)), &long(100)).unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01 Nachtrag 12 AB", long(58))).unwrap();
    let mut parent = None;
    for _ in 0..4 {
        parent = Some(store.add_section(boq.id, parent, SectionKind::Title, None, &long(200)).unwrap().id);
    }
    for n in 0..40 {
        let new = NewItem {
            short_text: long(300),
            long_text: long(3_000),
            quantity: quantity("99.999.999,999"),
            unit: "Psch".into(),
            unit_price: (n % 3 > 0).then(|| price("987,654")),
            cost_group: Some(CostGroup::new(331).unwrap()),
            ..NewItem::default()
        };
        let id = store.add_item(parent.unwrap(), &new).unwrap().id;
        let patch = ItemPatch { kind: Some(ItemKind::ALL[n % 4]), ..ItemPatch::default() };
        store.update_item(id, &patch).unwrap();
    }
    let text = CatalogText {
        short_text: format!("{{Breite}} {{Höhe}} {}", long(300)),
        long_text: long(3_000),
        unit: "Psch".into(),
        trade: long(80),
        cost_group: None,
    };
    let new = NewCatalogPrice {
        price: price("9.999.999.999,999"),
        valid_from: None,
        source: PriceSource::Calculation,
        note: String::new(),
    };
    store.add_catalog_entry(&text, Some(&new)).unwrap();
    store
}

/// 3,000 positions with long texts, as in a large tender.
pub fn huge() -> Store {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Gesamtes Bauvorhaben")).unwrap();
    for _ in 0..20 {
        let title = store.add_section(boq.id, None, SectionKind::Title, None, "Gewerk").unwrap().id;
        for _ in 0..150 {
            let new = NewItem {
                short_text: "Wand aus Mauerwerk herstellen".into(),
                long_text: "Mauerwerk nach Plan herstellen. ".repeat(25),
                quantity: quantity("12,5"),
                unit: "m²".into(),
                unit_price: Some(price("96,30")),
                ..NewItem::default()
            };
            store.add_item(title, &new).unwrap();
        }
    }
    store
}
