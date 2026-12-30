//! The Leistungskatalog and the checks. All texts and prices are invented.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;

use openava_core::check::Severity;
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::{Error, Field, Problem, Quantity, Store, UnitPrice};

fn price(text: &str) -> UnitPrice {
    UnitPrice::parse(text).unwrap()
}

fn dated(text: &str, valid_from: Option<&str>) -> NewCatalogPrice {
    NewCatalogPrice {
        price: price(text),
        valid_from: valid_from.map(str::to_owned),
        source: PriceSource::Calculation,
        note: String::new(),
    }
}

fn entry(short_text: &str, trade: &str) -> CatalogText {
    CatalogText {
        short_text: short_text.to_owned(),
        unit: "m²".to_owned(),
        trade: trade.to_owned(),
        ..CatalogText::default()
    }
}

fn with_title() -> (Store, BoqId, SectionId) {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV", "Ausbau")).unwrap().id;
    let title = store.add_section(boq, None, SectionKind::Title, None, "Estrich").unwrap().id;
    (store, boq, title)
}

#[test]
fn the_latest_price_that_has_begun_applies() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_catalog_entry(&entry("Estrich", ""), None).unwrap().id;
    assert_eq!(store.catalog_entry(id).unwrap().price, None);

    store.add_catalog_price(id, &dated("20", Some("2024-01-01"))).unwrap();
    store.add_catalog_price(id, &dated("22", Some("2025-01-01"))).unwrap();
    store.add_catalog_price(id, &dated("18", Some("2023-01-01"))).unwrap();
    store.add_catalog_price(id, &dated("99", Some("2999-01-01"))).unwrap();
    assert_eq!(store.catalog_entry(id).unwrap().price, Some(price("22")));

    // Two on the same day: the one entered last counts.
    store.add_catalog_price(id, &dated("23", None)).unwrap();
    let last = store.add_catalog_price(id, &dated("24", None)).unwrap();
    assert_eq!(store.catalog_entry(id).unwrap().price, Some(price("24")));
    store.delete_catalog_price(last.id).unwrap();
    assert_eq!(store.catalog_entry(id).unwrap().price, Some(price("23")));

    let history: Vec<_> = store.catalog_prices(id).unwrap().iter().map(|p| p.price.to_string()).collect();
    assert_eq!(history, ["99.00", "23.00", "22.00", "20.00", "18.00"]);
}

#[test]
fn only_real_dates() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.add_catalog_entry(&entry("Estrich", ""), None).unwrap().id;
    for bad in ["2025-02-30", "2025-13-01", "01.02.2025", "2025-1-1", "", "now", "2025-01-01 10:00"] {
        let result = store.add_catalog_price(id, &dated("1", Some(bad)));
        assert!(matches!(result, Err(Error::Invalid(Field::Date, Problem::NotADate))), "{bad:?}");
    }
    assert!(store.add_catalog_price(id, &dated("1", Some("2024-02-29"))).is_ok());
}

#[test]
fn search_finds_words_in_any_order_and_inside_compounds() {
    let mut store = Store::open_in_memory().unwrap();
    for (text, trade) in
        [("Stahlbetonwand C25/30", "Rohbau"), ("Öffnung schließen", "Rohbau"), ("Fliesen 100% matt", "Fliesen")]
    {
        store.add_catalog_entry(&entry(text, trade), None).unwrap();
    }
    let mut hidden = entry("Sockel", "Putz");
    hidden.long_text = "auf Beton".to_owned();
    store.add_catalog_entry(&hidden, None).unwrap();

    let find = |query: &str| -> Vec<String> {
        store.search_catalog(query, 10).unwrap().into_iter().map(|e| e.short_text).collect()
    };
    assert_eq!(find("BETON"), ["Stahlbetonwand C25/30", "Sockel"], "short text first");
    assert_eq!(find("rohbau wand"), ["Stahlbetonwand C25/30"]);
    assert_eq!(find("öffnung SCHLIESSEN"), ["Öffnung schließen"]);
    assert_eq!(find("100%"), ["Fliesen 100% matt"]);
    assert_eq!(find("%"), ["Fliesen 100% matt"], "no wildcard");
    assert!(find("' OR 1=1 --").is_empty());
    assert_eq!(find("").len(), 4);
    assert_eq!(store.search_catalog("", 2).unwrap().len(), 2);
    assert_eq!(store.search_catalog("", usize::MAX).unwrap().len(), 4);
}

#[test]
fn an_inserted_position_is_a_copy() {
    let (mut store, boq, title) = with_title();
    let mut text = entry("Zementestrich, {Dicke} mm", "Estrich");
    text.long_text = "Dicke {Dicke} mm, Festigkeit {Güte}".to_owned();
    let id = store.add_catalog_entry(&text, Some(&dated("21.50", None))).unwrap().id;

    let values = HashMap::from([("Dicke".to_owned(), "65".to_owned())]);
    let item = store.insert_from_catalog(title, id, Quantity::parse("80").unwrap(), &values).unwrap();
    assert_eq!(item.short_text, "Zementestrich, 65 mm");
    assert_eq!(item.long_text, "Dicke 65 mm, Festigkeit {Güte}");
    assert_eq!(item.total().unwrap().to_de(), "1.720,00");

    let codes = |store: &Store| -> Vec<&str> { store.check_boq(boq).unwrap().iter().map(|f| f.code.id()).collect() };
    assert_eq!(codes(&store), ["placeholder_open"]);

    // The catalogue moves on, the offer does not.
    store.update_catalog_entry(id, &entry("ganz anders", "")).unwrap();
    store.add_catalog_price(id, &dated("23", None)).unwrap();
    assert_eq!(store.item(item.id).unwrap(), item);
    let findings = store.check_boq(boq).unwrap();
    assert_eq!(findings[1].message(Lang::De), "Der Katalogpreis hat sich geändert, er beträgt jetzt 23,00 €");

    // Taking over the new price settles it.
    let patch = ItemPatch { unit_price: Some(Some(price("23"))), ..ItemPatch::default() };
    store.update_item(item.id, &patch).unwrap();
    assert_eq!(codes(&store), ["placeholder_open"]);

    store.delete_catalog_entry(id).unwrap();
    let kept = store.item(item.id).unwrap();
    assert_eq!((kept.short_text.as_str(), kept.catalog_entry_id), ("Zementestrich, 65 mm", None));
}

#[test]
fn a_failed_insertion_leaves_no_position_behind() {
    let (mut store, boq, title) = with_title();
    let id = store.add_catalog_entry(&entry("x", ""), Some(&dated("9999999999", None))).unwrap().id;
    let huge = Quantity::parse("99999999").unwrap();
    assert!(matches!(store.insert_from_catalog(title, id, huge, &HashMap::new()), Err(Error::TotalTooLarge)));
    assert!(store.boq_tree(boq).unwrap().items().is_empty());
}

#[test]
fn a_position_goes_to_the_catalogue_and_back() {
    let (mut store, _, title) = with_title();
    let new = NewItem {
        short_text: "Randdämmstreifen".to_owned(),
        long_text: "Höhe 10 cm".to_owned(),
        unit: "m".to_owned(),
        unit_price: Some(price("2.355")),
        ..NewItem::default()
    };
    let item = store.add_item(title, &new).unwrap();
    let saved = store.save_item_to_catalog(item.id, "Estrich").unwrap();
    assert_eq!((saved.price, saved.trade.as_str()), (new.unit_price, "Estrich"));
    assert_eq!(store.catalog_prices(saved.id).unwrap()[0].source, PriceSource::Offer);

    let without_unit = store.add_item(title, &NewItem { short_text: "x".into(), ..NewItem::default() }).unwrap();
    assert!(store.save_item_to_catalog(without_unit.id, "").is_err());
    assert_eq!(store.search_catalog("", 10).unwrap().len(), 1);
}

#[test]
fn the_check_names_what_is_missing() {
    let (mut store, boq, title) = with_title();
    let codes = |store: &Store| -> Vec<(String, &str)> {
        store.check_boq(boq).unwrap().iter().map(|f| (f.oz.clone(), f.code.id())).collect()
    };
    let found = |oz: &str, id: &'static str| (oz.to_owned(), id);
    assert_eq!(codes(&store), [found("", "empty_boq"), found("01", "empty_section")]);

    let id = store.add_item(title, &NewItem::default()).unwrap().id;
    let expected = ["short_text_missing", "long_text_missing", "unit_missing", "quantity_missing", "price_missing"];
    assert_eq!(codes(&store), expected.map(|c| found("01.0010", c)));
    assert!(store.check_boq(boq).unwrap().iter().any(|f| f.code.severity() == Severity::Error));

    let complete = ItemPatch {
        short_text: Some("Estrich".into()),
        long_text: Some("Estrich herstellen".into()),
        unit: Some("m²".into()),
        quantity: Quantity::parse("5").ok(),
        unit_price: Some(Some(price("20"))),
        ..ItemPatch::default()
    };
    store.update_item(id, &complete).unwrap();
    assert!(codes(&store).is_empty());
}

#[test]
fn a_copied_position_still_knows_its_catalogue_price() {
    let (mut store, boq, title) = with_title();
    let id = store.add_catalog_entry(&entry("Estrich", ""), Some(&dated("20", None))).unwrap().id;
    let original = store.insert_from_catalog(title, id, Quantity::parse("1").unwrap(), &HashMap::new()).unwrap();
    let copy = store.duplicate_item(original.id).unwrap();
    assert_eq!((copy.catalog_entry_id, copy.catalog_price), (Some(id), Some(price("20"))));

    store.add_catalog_price(id, &dated("25", None)).unwrap();
    assert_eq!(store.outdated_catalog_prices(boq).unwrap().len(), 2);
}
