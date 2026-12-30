//! An LV of one's own as X83. Everything in it is invented.
//!
//! Every file is also checked against the official schemas, see `schema/mod.rs`.
#![allow(clippy::unwrap_used, clippy::panic)]

mod schema;
mod tender;

use openava_core::din276::CostGroup;
use openava_core::gaeb::{self, GaebError, tender_x83};
use openava_core::model::*;
use openava_core::*;
use schema::{checked, valid};

fn company() -> Company {
    Company { name: "Musterbau GmbH".into(), address: "Beispielweg 1\n12345 Musterstadt".into(), ..Company::default() }
}

fn exported(store: &Store, id: BoqId, name: &str) -> String {
    let file = String::from_utf8(tender_x83(store, id).unwrap()).unwrap();
    valid(&file, "83", name);
    file
}

fn position(short: &str, long: &str, quantity: &str, unit: &str) -> NewItem {
    NewItem {
        short_text: short.into(),
        long_text: long.into(),
        quantity: Quantity::parse(quantity).unwrap(),
        unit: unit.into(),
        unit_price: Some(UnitPrice::parse("4711.99").unwrap()),
        ..NewItem::default()
    }
}

/// Titles of different depth, all kinds of positions and texts that need care.
fn sample() -> (Store, BoqId) {
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&company()).unwrap();
    let project = store.create_project("Musterhaus <A> & \"B\"", "Erfundenes Beispiel").unwrap().id;
    let id = store.create_boq(project, &NewBoq::new("LV 01", "Rohbauarbeiten")).unwrap().id;
    let mut title = |parent, name: &str| store.add_section(id, parent, SectionKind::Title, None, name).unwrap().id;
    let earth = title(None, "Erdarbeiten");
    let concrete = title(None, "Beton & Stahl");
    let walls = title(Some(concrete), "Wände");
    title(None, "Noch leer");
    let mut add = |section, new: NewItem| store.add_item(section, &new).unwrap().id;
    add(earth, position("Oberboden abtragen", "", "62.5", "m³"));
    let hours = add(earth, position("Stundenlohn", "Nur auf Anordnung.", "10", "h"));
    let lamp = add(earth, position("Beleuchtung", "", "1", "psch"));
    let group = Some(CostGroup::new(331).unwrap());
    let text = "Wand < 3 m & glatt\n\n  - eingerückt\nEnde";
    add(walls, NewItem { cost_group: group, ..position("Wand C25/30, 25 cm", text, "186.4", "m²") });
    let instead = add(walls, position("Wand als Fertigteil", "", "186.4", "m²"));
    add(walls, NewItem::default());
    for (item, kind) in
        [(hours, ItemKind::Optional), (lamp, ItemKind::OptionalCounted), (instead, ItemKind::Alternative)]
    {
        store.update_item(item, &ItemPatch { kind: Some(kind), ..ItemPatch::default() }).unwrap();
    }
    (store, id)
}

#[test]
fn an_lv_becomes_a_tender_without_prices() {
    let (store, id) = sample();
    let xml = exported(&store, id, "own");
    assert!(xml.contains(r#"<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3">"#));
    assert!(xml.contains("<NamePrj>Musterhaus &lt;A&gt; &amp; &quot;B&quot;</NamePrj>"));
    assert!(xml.contains("<Name1>Musterbau GmbH</Name1>") && xml.contains("<City>Musterstadt</City>"));
    for secret in ["4711", "<UP>", "<IT>", "Total>"] {
        assert!(!xml.contains(secret), "{secret} does not belong into a tender");
    }
    let start = xml.find("<Itemlist>\n<Item ID=\"I4\"").unwrap();
    let expected = r#"<Itemlist>
<Item ID="I4" RNoPart="0010">
<ALNGroupNo>1</ALNGroupNo>
<ALNSerNo>0</ALNSerNo>
<Qty>186.4</Qty>
<QU>m²</QU>
<CtlgAssign>
<CtlgID>DIN276</CtlgID>
<CtlgCode>331</CtlgCode>
</CtlgAssign>
<VAT>19</VAT>
<Description>
<CompleteText>
<DetailTxt>
<Text><p><span>Wand &lt; 3 m &amp; glatt</span></p><p><span></span></p><p><span>  - eingerückt</span></p><p><span>Ende</span></p></Text>
</DetailTxt>
<OutlineText>
<OutlTxt>
<TextOutlTxt><p><span>Wand C25/30, 25 cm</span></p></TextOutlTxt>
</OutlTxt>
</OutlineText>
</CompleteText>
</Description>
</Item>
<Item ID="I5" RNoPart="0020">
<ALNGroupNo>1</ALNGroupNo>
<ALNSerNo>1</ALNSerNo>
"#;
    assert_eq!(&xml[start..start + expected.len()], expected);
    // The check itself must notice a price.
    if let Some(result) = checked(&xml.replace("<QU>h</QU>", "<QU>h</QU><UP>1</UP>"), "83", "own with price") {
        assert!(result.unwrap_err().contains("UP"), "the price is named");
    }
}

/// What another program would find in the file, as far as our own reader can tell.
#[test]
fn reading_it_again_gives_the_same_lv() {
    let (mut store, id) = sample();
    let tender = gaeb::read(exported(&store, id, "again").as_bytes()).unwrap();
    assert_eq!(tender.notices, [], "nothing in it is unusual");
    let again = store.import_tender(None, &tender).unwrap().id;
    let (own, read) = (store.boq_tree(id).unwrap(), store.boq_tree(again).unwrap());
    assert_eq!((&own.boq.title, own.boq.vat_basis_points), (&read.boq.title, read.boq.vat_basis_points));
    assert_eq!(own.items().len(), 6);
    let titles = |tree: &BoqTree| {
        let title = |node: &SectionNode| (node.oz.clone(), node.section.title.clone());
        tree.sections.iter().flat_map(|n| std::iter::once(title(n)).chain(n.children.iter().map(title))).collect()
    };
    let (before, after): (Vec<_>, Vec<_>) = (titles(&own), titles(&read));
    assert_eq!(before, after);
    assert_eq!(before.len(), 4);
    for (own, read) in own.items().into_iter().zip(read.items()) {
        let facts = |node: &ItemNode| {
            let Item { short_text, long_text, quantity, unit, kind, alternatives, .. } = node.item.clone();
            (node.oz.clone(), short_text, long_text, quantity, unit, kind, alternatives)
        };
        assert_eq!(facts(own), facts(read));
        assert_eq!(read.item.unit_price, None);
    }
}

#[test]
fn lots_letters_and_an_lv_without_anything() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let mut new = NewBoq::new("LV 01", "Gesamt");
    new.layout = OzLayout { level_digits: 1, item_digits: 3 };
    new.vat_basis_points = 700;
    let id = store.create_boq(project, &new).unwrap().id;
    // Without the own company there is just no sender.
    let empty = exported(&store, id, "empty");
    assert!(!empty.contains("OWN") && empty.contains("<OutlCompl>OutTxt</OutlCompl>"));

    let lot = store.add_section(id, None, SectionKind::Lot, None, "Los").unwrap().id;
    let title = store.add_section(id, Some(lot), SectionKind::Title, Some("A"), "Titel").unwrap().id;
    store.add_item(title, &NewItem { number: Some("7".into()), ..position("Tür", "", "0.001", "St") }).unwrap();
    let xml = exported(&store, id, "own lots");
    let level = |kind: &str, digits: u8, num: &str| {
        format!("<BoQBkdn>\n<Type>{kind}</Type>\n<Length>{digits}</Length>\n<Num>{num}</Num>\n</BoQBkdn>\n")
    };
    let levels = [level("Lot", 1, "Yes"), level("BoQLevel", 1, "No"), level("Item", 3, "Yes")].concat();
    assert!(xml.contains(&levels), "{xml}");
    assert!(xml.contains(r#"RNoPart="A""#) && xml.contains(r#"RNoPart="007""#));
    assert!(xml.contains("<Qty>0.001</Qty>") && xml.contains("<VAT>7</VAT>"));
    assert_eq!(gaeb::read(xml.as_bytes()).unwrap().positions(), 1);
}

#[test]
fn what_cannot_be_exported_is_refused() {
    let (mut store, id) = sample();
    let refused = |store: &Store, id| match tender_x83(store, id) {
        Err(Error::Gaeb(e)) => e,
        other => panic!("expected a refusal, got {other:?}"),
    };
    store.save_company(&Company { address: "Musterstadt".into(), ..company() }).unwrap();
    assert_eq!(refused(&store, id), GaebError::Address);
    let theirs = store.import_tender(None, &gaeb::read(tender::TENDER.as_bytes()).unwrap()).unwrap().id;
    assert_eq!(refused(&store, theirs), GaebError::FromTender);
    assert!(matches!(tender_x83(&store, BoqId(-1)), Err(Error::NotFound(Entity::Boq))));
}
