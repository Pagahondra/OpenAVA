//! Large amounts of data stay quick. The limits are far above what is usual, so that a slow
//! runner passes and only a real mistake fails, such as a query per row or a missing index.
//!
//! Real times: `cargo test --release -p openava-core --test speed -- --nocapture`
#![allow(clippy::unwrap_used)]

mod tender;

use std::time::{Duration, Instant};

use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::pdf::offer_pdf;
use openava_core::{Quantity, Store, UnitPrice, gaeb};

fn timed<T>(what: &str, limit: Duration, work: impl FnOnce() -> T) -> T {
    let begun = Instant::now();
    let result = work();
    let took = begun.elapsed();
    println!("{what}: {took:?}");
    assert!(took < limit, "{what} took {took:?}, at most {limit:?} are allowed");
    result
}

#[test]
fn a_large_lv() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Gesamt")).unwrap().id;
    let new = NewItem {
        short_text: "Wand".into(),
        long_text: "Mauerwerk herstellen. ".repeat(40),
        quantity: Quantity::parse("2").unwrap(),
        unit: "m²".into(),
        unit_price: Some(UnitPrice::parse("3").unwrap()),
        ..NewItem::default()
    };
    timed("adding 5,000 positions", Duration::from_secs(30), || {
        for _ in 0..25 {
            let title = store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id;
            for _ in 0..200 {
                store.add_item(title, &new).unwrap();
            }
        }
    });
    let tree = timed("reading them", Duration::from_secs(3), || store.boq_tree(boq).unwrap());
    assert_eq!(tree.items().len(), 5_000);
    assert_eq!(tree.sums().net.to_de(), "30.000,00");
    timed("checking them", Duration::from_secs(3), || store.check_boq(boq).unwrap());
    timed("exporting them", Duration::from_secs(5), || gaeb::tender_x83(&store, boq).unwrap());
    let backup = std::env::temp_dir().join(format!("openava-{}-speed.openava", std::process::id()));
    timed("backing up", Duration::from_secs(5), || store.back_up(&backup).unwrap());
    let read = timed("reading the backup", Duration::from_secs(5), || Store::read_backup(&backup).unwrap());
    std::fs::remove_file(&backup).unwrap();
    timed("restoring", Duration::from_secs(5), || store.restore(&read).unwrap());
    let id = tree.items()[0].item.id;
    timed("changing one 100 times", Duration::from_secs(3), || {
        for n in 0..100 {
            let patch = ItemPatch { quantity: Some(Quantity::from_milli(n).unwrap()), ..ItemPatch::default() };
            store.update_item(id, &patch).unwrap();
        }
    });
}

#[test]
fn a_large_tender() {
    let titles: String = (1..=25)
        .map(|n| {
            let items: String = (1..=200).map(|i| tender::item(&format!("{i:04}"), "2", "Wand &amp; Decke")).collect();
            format!(
                r#"<BoQCtgy ID="C{n}" RNoPart="{n:02}"><LblTx><span>Titel</span></LblTx>
                   <BoQBody><Itemlist>{items}</Itemlist></BoQBody></BoQCtgy>"#
            )
        })
        .collect();
    // Surcharges on many positions; one of them on each position 25 times.
    let numbers: Vec<_> = (1..=200).map(|i| format!("{i:04}")).cycle().take(5_000).collect();
    let on: Vec<_> = numbers.iter().map(|number| (number.as_str(), Some("1"))).collect();
    let surcharges: String = (1..=1_000).map(|n| tender::surcharge(&n.to_string(), "AllInCat", &[])).collect();
    let last = format!(
        r#"<BoQCtgy ID="C99" RNoPart="99"><LblTx><span>Zuschläge</span></LblTx>
           <BoQBody><Itemlist>{}{surcharges}</Itemlist></BoQBody></BoQCtgy>"#,
        tender::surcharge("0", "ListInSubQty", &on)
    );
    let file = tender::around(&(titles + &last));
    let tender = timed("reading a tender", Duration::from_secs(10), || gaeb::read(file.as_bytes()).unwrap());
    let mut store = Store::open_in_memory().unwrap();
    let boq = timed("storing it", Duration::from_secs(10), || store.import_tender(None, &tender).unwrap().id);
    let tree = timed("showing it", Duration::from_secs(3), || store.boq_tree(boq).unwrap());
    assert_eq!(tree.items().len(), 6_001);
    let long_text = &tree.items()[5_000].item.long_text;
    assert!(long_text.ends_with("- Position 25.0200, Menge 1,000\n- und 4800 weitere"), "{long_text}");
    timed("checking it", Duration::from_secs(3), || store.check_boq(boq).unwrap());
    let address = "Beispielweg 1\n12345 Musterstadt".into();
    store.save_company(&Company { name: "Musterbau".into(), address, ..Company::default() }).unwrap();
    timed("answering it", Duration::from_secs(10), || gaeb::offer_x84(&store, boq).unwrap());
}

#[test]
fn a_large_catalogue() {
    let mut store = Store::open_in_memory().unwrap();
    for n in 0..5_000 {
        let text = CatalogText {
            short_text: format!("Stahlbetonwand Nummer {n}"),
            long_text: "Wand aus Ortbeton. ".repeat(40),
            unit: "m²".into(),
            ..CatalogText::default()
        };
        store.add_catalog_entry(&text, None).unwrap();
    }
    // This runs with every letter typed into the search.
    let hits =
        timed("searching 5,000 entries", Duration::from_secs(3), || store.search_catalog("wand 4999", 500).unwrap());
    assert_eq!(hits.len(), 1);
}

#[test]
fn a_long_offer() {
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&Company { name: "Musterbau".into(), ..Company::default() }).unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Gesamt")).unwrap().id;
    for _ in 0..5 {
        let title = store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id;
        for _ in 0..200 {
            let long_text = "Mauerwerk herstellen. ".repeat(40);
            store.add_item(title, &NewItem { short_text: "Wand".into(), long_text, ..NewItem::default() }).unwrap();
        }
    }
    let pdf = timed("a PDF of 1,000 positions", Duration::from_secs(40), || offer_pdf(&store, boq, Lang::De).unwrap());
    assert!(pdf.len() < 1_000_000, "{} bytes", pdf.len());
}
