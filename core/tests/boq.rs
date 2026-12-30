//! Projects, LVs, titles and positions through the public interface. All data is invented.
#![allow(clippy::unwrap_used)]

use openava_core::din276::CostGroup;
use openava_core::model::*;
use openava_core::{Entity, Error, Field, Money, Problem, Quantity, Store, UnitPrice};

fn store() -> (Store, BoqId) {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap();
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Rohbau")).unwrap();
    (store, boq.id)
}

fn title(store: &mut Store, boq: BoqId, parent: Option<SectionId>, name: &str) -> SectionId {
    store.add_section(boq, parent, SectionKind::Title, None, name).unwrap().id
}

fn item(text: &str, quantity: &str, price: Option<&str>) -> NewItem {
    NewItem {
        short_text: text.to_owned(),
        quantity: Quantity::parse(quantity).unwrap(),
        unit: "m²".to_owned(),
        unit_price: price.map(|p| UnitPrice::parse(p).unwrap()),
        ..NewItem::default()
    }
}

#[test]
fn numbers_sums_and_vat() {
    let (mut store, boq) = store();
    let earth = title(&mut store, boq, None, "Erdarbeiten");
    let walls = title(&mut store, boq, None, "Mauerwerk");
    let inner = title(&mut store, boq, Some(walls), "Innenwände");
    store.add_item(earth, &item("Aushub", "10.5", Some("12.345"))).unwrap();
    store.add_item(earth, &item("Verfüllen", "3", Some("33.33"))).unwrap();
    store.add_item(inner, &item("Wand", "20", None)).unwrap();

    let tree = store.boq_tree(boq).unwrap();
    let oz: Vec<_> = tree.items().iter().map(|i| i.oz.clone()).collect();
    assert_eq!(oz, ["01.0010", "01.0020", "02.01.0010"]);
    // 10.5 × 12.345 = 129.6225 → 129.62; 3 × 33.33 = 99.99
    assert_eq!(tree.sections[0].sums(), Sums { net: Money::from_cents(22_961), unpriced: 0 });
    assert_eq!(tree.sums(), Sums { net: Money::from_cents(22_961), unpriced: 1 });
    assert_eq!(tree.vat(), Money::from_cents(4_363));
    assert_eq!(tree.gross(), Money::from_cents(27_324));
}

#[test]
fn a_position_fits_in_between_and_order_follows_the_number() {
    let (mut store, boq) = store();
    let t = title(&mut store, boq, None, "Titel");
    store.add_item(t, &item("eins", "1", None)).unwrap();
    store.add_item(t, &item("drei", "1", None)).unwrap();
    store.add_item(t, &NewItem { number: Some("15".into()), ..item("zwei", "1", None) }).unwrap();
    let tree = store.boq_tree(boq).unwrap();
    let texts: Vec<_> = tree.items().iter().map(|i| i.item.short_text.as_str()).collect();
    assert_eq!(texts, ["eins", "zwei", "drei"]);

    let twice = store.add_item(t, &NewItem { number: Some("0015".into()), ..item("x", "1", None) });
    assert!(matches!(twice, Err(Error::NumberTaken(n)) if n == "0015"));
}

#[test]
fn positions_only_live_on_the_lowest_level() {
    let (mut store, boq) = store();
    let outer = title(&mut store, boq, None, "außen");
    let inner = title(&mut store, boq, Some(outer), "innen");
    assert!(matches!(store.add_item(outer, &item("x", "1", None)), Err(Error::SectionHasSubsections)));
    store.add_item(inner, &item("x", "1", None)).unwrap();
    let below = store.add_section(boq, Some(inner), SectionKind::Title, None, "zu tief");
    assert!(matches!(below, Err(Error::SectionHasItems)));
}

#[test]
fn lots_only_on_top_and_not_beside_titles() {
    let (mut store, boq) = store();
    let lot = store.add_section(boq, None, SectionKind::Lot, None, "Los 1").unwrap().id;
    let nested = store.add_section(boq, Some(lot), SectionKind::Lot, None, "Los im Los");
    assert!(matches!(nested, Err(Error::LotNotOnTopLevel)));
    let beside = store.add_section(boq, None, SectionKind::Title, None, "Titel");
    assert!(matches!(beside, Err(Error::LotsAndTitlesMixed)));
    title(&mut store, boq, Some(lot), "Titel im Los");
}

#[test]
fn depth_ends_where_the_number_gets_too_long() {
    let (mut store, boq) = store();
    let mut parent = None;
    for _ in 0..5 {
        parent = Some(title(&mut store, boq, parent, "Ebene"));
    }
    let sixth = store.add_section(boq, parent, SectionKind::Title, None, "Ebene 6");
    assert!(matches!(sixth, Err(Error::TooDeep)));

    // 3 + 3 + 3 + 6 digits are more than 14.
    let project = store.projects().unwrap()[0].id;
    let layout = OzLayout { level_digits: 3, item_digits: 6 };
    let wide = store.create_boq(project, &NewBoq { layout, ..NewBoq::new("LV 02", "Breit") }).unwrap().id;
    let one = title(&mut store, wide, None, "1");
    let two = title(&mut store, wide, Some(one), "2");
    let three = store.add_section(wide, Some(two), SectionKind::Title, None, "3");
    assert!(matches!(three, Err(Error::TooDeep)));
}

#[test]
fn a_title_cannot_hang_below_another_lv() {
    let (mut store, first) = store();
    let foreign = title(&mut store, first, None, "Titel");
    let project = store.projects().unwrap()[0].id;
    let second = store.create_boq(project, &NewBoq::new("LV 02", "Ausbau")).unwrap().id;
    let result = store.add_section(second, Some(foreign), SectionKind::Title, None, "x");
    assert!(matches!(result, Err(Error::NotFound(Entity::Section))));
}

#[test]
fn a_patch_changes_only_what_it_names() {
    let (mut store, boq) = store();
    let t = title(&mut store, boq, None, "Titel");
    let new = NewItem { cost_group: CostGroup::new(331).ok(), ..item("Wand", "2", Some("50")) };
    let id = store.add_item(t, &new).unwrap().id;

    let price = |p| ItemPatch { unit_price: Some(p), ..ItemPatch::default() };
    let changed = store.update_item(id, &price(UnitPrice::parse("51.5").ok())).unwrap();
    assert_eq!(changed.total(), Some(Money::from_cents(10_300)));
    assert_eq!((changed.short_text.as_str(), changed.cost_group), ("Wand", new.cost_group));

    assert_eq!(store.update_item(id, &price(None)).unwrap().total(), None);
    assert_eq!(store.item(id).unwrap(), store.update_item(id, &ItemPatch::default()).unwrap());
}

#[test]
fn a_refused_change_leaves_everything_as_it_was() {
    let (mut store, boq) = store();
    let t = title(&mut store, boq, None, "Titel");
    let id = store.add_item(t, &item("Wand", "99999999", Some("1"))).unwrap().id;
    let before = store.boq_tree(boq).unwrap();
    let too_much = ItemPatch {
        short_text: Some("neu".into()),
        unit_price: Some(UnitPrice::parse("9999999999").ok()),
        ..ItemPatch::default()
    };
    assert!(matches!(store.update_item(id, &too_much), Err(Error::TotalTooLarge)));
    let long_unit = ItemPatch { unit: Some("Stück".into()), ..ItemPatch::default() };
    assert!(matches!(store.update_item(id, &long_unit), Err(Error::Invalid(Field::Unit, Problem::TooLong(4)))));
    assert_eq!(store.boq_tree(boq).unwrap(), before);
}

#[test]
fn deleting_takes_everything_below_with_it() {
    let (mut store, boq) = store();
    let t = title(&mut store, boq, None, "Titel");
    let inner = title(&mut store, boq, Some(t), "innen");
    let id = store.add_item(inner, &item("x", "1", None)).unwrap().id;
    store.delete_section(t).unwrap();
    assert!(matches!(store.item(id), Err(Error::NotFound(Entity::Item))));
    assert!(matches!(store.delete_section(t), Err(Error::NotFound(Entity::Section))));

    let project = store.projects().unwrap()[0].id;
    store.delete_project(project).unwrap();
    assert!(matches!(store.boq_tree(boq), Err(Error::NotFound(Entity::Boq))));
}

#[test]
fn names_follow_the_gaeb_limits() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(store.create_project(&"ä".repeat(60), "").is_ok());
    assert!(store.create_project(&"ä".repeat(61), "").is_err());
    let project = store.projects().unwrap()[0].id;
    assert!(store.create_boq(project, &NewBoq::new("x".repeat(21), "Titel")).is_err());
    store.create_boq(project, &NewBoq::new("LV", "Titel")).unwrap();
    let twice = store.create_boq(project, &NewBoq::new(" LV ", "Titel"));
    assert!(matches!(twice, Err(Error::NameTaken(_))));
}

#[test]
fn projects_and_lvs_can_be_renamed() {
    let (mut store, boq) = store();
    let project = store.projects().unwrap()[0].id;
    let renamed = store.update_project(project, " Neubau  Halle ", "Halle 3").unwrap();
    assert_eq!((renamed.name.as_str(), renamed.description.as_str()), ("Neubau Halle", "Halle 3"));
    assert!(store.update_project(project, " ", "").is_err());
    assert!(matches!(store.update_project(ProjectId(99), "x", ""), Err(Error::NotFound(Entity::Project))));

    let other = store.create_boq(project, &NewBoq::new("LV 02", "Ausbau")).unwrap().id;
    let taken = store.update_boq(other, "LV 01", "Ausbau", 1_900);
    assert!(matches!(taken, Err(Error::NameTaken(name)) if name == "LV 01"));
    assert!(matches!(store.update_boq(boq, "LV 01", "x", 10_001), Err(Error::Invalid(Field::Vat, _))));
    assert!(matches!(store.update_boq(BoqId(99), "LV", "x", 0), Err(Error::NotFound(Entity::Boq))));

    // Reverse charge: no VAT.
    let title = title(&mut store, boq, None, "Titel");
    store.add_item(title, &item("Wand", "2", Some("10"))).unwrap();
    store.update_boq(boq, "LV 01a", "Rohbau", 0).unwrap();
    let tree = store.boq_tree(boq).unwrap();
    assert_eq!(tree.boq.name, "LV 01a");
    assert_eq!(tree.gross(), Money::from_cents(2_000));
}

#[test]
fn a_copy_gets_its_own_number() {
    let (mut store, boq) = store();
    let title = title(&mut store, boq, None, "Titel");
    let new = NewItem {
        long_text: "Langtext".into(),
        cost_group: Some(CostGroup::new(331).unwrap()),
        ..item("Wand", "2", Some("10"))
    };
    let original = store.add_item(title, &new).unwrap();
    let copy = store.duplicate_item(original.id).unwrap();
    assert_ne!(copy.id, original.id);
    assert_ne!(copy.guid, original.guid);
    assert_eq!(copy.number, "0020");
    let same = Item { id: original.id, guid: original.guid.clone(), number: original.number.clone(), ..copy };
    assert_eq!(same, original);
    assert!(matches!(store.duplicate_item(ItemId(99)), Err(Error::NotFound(Entity::Item))));
}
