//! Bedarfs- and Alternativpositionen. All data is invented.
#![allow(clippy::unwrap_used)]

use openava_core::check::Code;
use openava_core::model::*;
use openava_core::{Error, Quantity, Store, UnitPrice};

/// A title with positions 0010, 0020, … of 100, 200, … euros.
fn title(store: &mut Store, boq: BoqId, count: i64) -> Vec<ItemId> {
    let title = store.add_section(boq, None, SectionKind::Title, None, "Wände").unwrap().id;
    let new = |n: i64| NewItem {
        short_text: format!("Wand {n}"),
        long_text: "Wand".into(),
        unit: "m²".into(),
        quantity: Quantity::parse("1").unwrap(),
        unit_price: Some(UnitPrice::from_milli(n * 100_000).unwrap()),
        ..NewItem::default()
    };
    (1..=count).map(|n| store.add_item(title, &new(n)).unwrap().id).collect()
}

fn start(count: i64) -> (Store, BoqId, Vec<ItemId>) {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Rohbau")).unwrap().id;
    let items = title(&mut store, boq, count);
    (store, boq, items)
}

fn set(store: &mut Store, id: ItemId, kind: ItemKind) -> Result<Item, Error> {
    store.update_item(id, &ItemPatch { kind: Some(kind), ..ItemPatch::default() })
}

fn number(store: &Store, id: ItemId) -> Option<(u16, u8)> {
    store.item(id).unwrap().alternatives.map(|a| (a.group, a.serial))
}

#[test]
fn only_what_counts_is_in_the_sum() {
    let (mut store, boq, items) = start(4);
    let net = |store: &Store| store.boq_tree(boq).unwrap().sums().net.to_de();
    assert_eq!(net(&store), "1.000,00");
    set(&mut store, items[1], ItemKind::Alternative).unwrap();
    assert_eq!(net(&store), "800,00");
    set(&mut store, items[2], ItemKind::Optional).unwrap();
    assert_eq!(net(&store), "500,00");
    set(&mut store, items[3], ItemKind::OptionalCounted).unwrap();
    assert_eq!(net(&store), "500,00");
    let tree = store.boq_tree(boq).unwrap();
    assert_eq!(tree.gross().to_de(), "595,00");
    // The GP of each is still there to be shown.
    assert_eq!(tree.items()[2].item.total().unwrap().to_de(), "300,00");
    set(&mut store, items[2], ItemKind::Normal).unwrap();
    assert_eq!(net(&store), "800,00");
}

#[test]
fn alternatives_belong_to_the_position_before_them() {
    let (mut store, boq, items) = start(5);
    assert!(matches!(set(&mut store, items[0], ItemKind::Alternative), Err(Error::NothingToReplace)));
    set(&mut store, items[1], ItemKind::Alternative).unwrap();
    set(&mut store, items[2], ItemKind::Alternative).unwrap();
    set(&mut store, items[4], ItemKind::Alternative).unwrap();
    let numbers: Vec<_> = items.iter().map(|&id| number(&store, id)).collect();
    assert_eq!(numbers, [Some((1, 0)), Some((1, 1)), Some((1, 2)), Some((2, 0)), Some((2, 1))]);

    let tree = store.boq_tree(boq).unwrap();
    let base = |n: usize| tree.base_of(&tree.items()[n].item).map(|node| node.oz.as_str());
    assert_eq!(
        [base(0), base(1), base(2), base(3), base(4)],
        [None, Some("01.0010"), Some("01.0010"), None, Some("01.0040")]
    );

    assert!(matches!(set(&mut store, items[3], ItemKind::Alternative), Err(Error::HasAlternatives)));
    set(&mut store, items[4], ItemKind::Normal).unwrap();
    assert_eq!(number(&store, items[4]), None);
    // Without alternatives of its own it can become one, of the first position in front of it that is none.
    set(&mut store, items[3], ItemKind::Alternative).unwrap();
    assert_eq!(number(&store, items[3]), Some((1, 3)));
}

#[test]
fn a_copy_keeps_the_kind() {
    let (mut store, _, items) = start(2);
    set(&mut store, items[1], ItemKind::Alternative).unwrap();
    let copy = store.duplicate_item(items[1]).unwrap();
    assert_eq!((copy.kind, copy.alternatives.unwrap().serial), (ItemKind::Alternative, 2));
    let copy = store.duplicate_item(items[0]).unwrap();
    assert_eq!((copy.kind, copy.alternatives), (ItemKind::Normal, None));
    // GAEB knows at most nine alternatives.
    for _ in 3..=9 {
        store.duplicate_item(items[1]).unwrap();
    }
    assert!(matches!(store.duplicate_item(items[1]), Err(Error::NumbersExhausted)));
}

#[test]
fn a_missing_base_is_reported() {
    let (mut store, boq, items) = start(2);
    set(&mut store, items[1], ItemKind::Alternative).unwrap();
    assert!(store.check_boq(boq).unwrap().is_empty());
    store.delete_item(items[0]).unwrap();
    let findings = store.check_boq(boq).unwrap();
    assert_eq!(findings.iter().map(|f| f.code).collect::<Vec<_>>(), [Code::BaseMissing]);
}
