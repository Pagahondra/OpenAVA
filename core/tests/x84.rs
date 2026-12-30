//! The offer as X84. All tenders are invented.
//!
//! With `OPENAVA_GAEB_SCHEMAS=<folder>`, filled by `scripts/gaeb-schemas.sh`, every file is also
//! checked with `xmllint` against the official schemas. The Linux runner does so.
#![allow(clippy::unwrap_used, clippy::panic)]

mod tender;

use std::path::PathBuf;
use std::process::Command;

use openava_core::gaeb::{self, GaebError, offer_x84};
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::*;
use tender::{TENDER, around, item, surcharge};

fn company() -> Company {
    Company { name: "Musterbau GmbH".into(), address: "Beispielweg 1\n12345 Musterstadt".into(), ..Company::default() }
}

/// Imports a tender and fills in one value per position: a price, or a percentage for a surcharge.
fn priced(xml: &str, values: &[Option<&str>]) -> (Store, BoqId) {
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&company()).unwrap();
    let id = store.import_tender(None, &gaeb::read(xml.as_bytes()).unwrap()).unwrap().id;
    let tree = store.boq_tree(id).unwrap();
    assert_eq!(tree.items().len(), values.len());
    for (node, value) in tree.items().into_iter().zip(values) {
        let Some(value) = value else { continue };
        let patch = match node.item.surcharge {
            Some(_) => {
                ItemPatch { percent: Some(Some(Percent::parse_in(value, Lang::En).unwrap())), ..ItemPatch::default() }
            }
            None => ItemPatch { unit_price: Some(Some(UnitPrice::parse(value).unwrap())), ..ItemPatch::default() },
        };
        store.update_item(node.item.id, &patch).unwrap();
    }
    (store, id)
}

/// The X84, checked against the schema of its version if that is at hand.
fn exported(store: &Store, id: BoqId, name: &str) -> String {
    let file = String::from_utf8(offer_x84(store, id).unwrap()).unwrap();
    valid(&file, "84", name);
    file
}

fn valid(xml: &str, phase: &str, name: &str) {
    if let Some(Err(faults)) = checked(xml, phase, name) {
        panic!("{name}: {faults}");
    }
}

/// What `xmllint` says, or nothing without the schemas.
fn checked(xml: &str, phase: &str, name: &str) -> Option<std::result::Result<(), String>> {
    let schemas = std::env::var_os("OPENAVA_GAEB_SCHEMAS").map(PathBuf::from)?;
    let (version, date) = if xml.contains("<Version>3.2<") { ("3.2", "2013-10") } else { ("3.3", "2021-05") };
    let schema = schemas.join(version).join(format!("GAEB_DA_XML_{phase}_{version}_{date}.xsd"));
    let path = std::env::temp_dir().join(format!("openava-{}-{name}.x{phase}", std::process::id()));
    std::fs::write(&path, xml).unwrap();
    let result = Command::new("xmllint").arg("--noout").arg("--schema").args([&schema, &path]).output().unwrap();
    std::fs::remove_file(&path).unwrap();
    let faults = String::from_utf8_lossy(&result.stderr).into_owned();
    Some(if result.status.success() { Ok(()) } else { Err(faults) })
}

fn part<'a>(xml: &'a str, from: &str, to: &str) -> &'a str {
    let start = xml.find(from).unwrap();
    &xml[start..start + xml[start..].find(to).unwrap() + to.len()]
}

#[test]
fn a_tender_is_answered_in_its_own_structure() {
    let values = [Some("84.50"), Some("92"), Some("55"), Some("10"), Some("12500"), Some("5"), Some("2.5")];
    let (mut store, id) = priced(TENDER, &values);
    let items: Vec<_> = store.boq_tree(id).unwrap().items().iter().map(|node| node.item.id).collect();
    let three = ItemPatch { quantity: Some(Quantity::parse("3").unwrap()), ..ItemPatch::default() };
    store.update_item(items[3], &three).unwrap();
    store.fill_in(items[0], 1, "Muster & Söhne <Typ 7>\nblau").unwrap();
    let offer = Offer { date: "2027-02-01".into(), valid_until: None, ..store.offer(id, Lang::De).unwrap() };
    store.save_offer(id, &offer).unwrap();
    let xml = exported(&store, id, "tender");

    assert!(xml.contains(r#"<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA84/3.3">"#));
    let info = part(&xml, "<GAEBInfo>", "</GAEBInfo>");
    assert!(info.contains("<ProgName>OpenAVA</ProgName>"), "the program that made this file: {info}");
    // Worked out by hand: 125,5 × 84,50 = 10.604,75; 125,5 × 92,00 = 11.546,00 is an alternative;
    // the hours only have a unit price; 3 × 10,00 = 30,00; 5 % of 12.500,00 = 625,00;
    // 2,5 % of 10 × 84,50 + 12.500,00 = 13.345,00 are 333,63. Position 01.01.0030 has another VAT
    // rate, so there is no single one for the whole.
    let expected = r#"<PrjInfo>
<NamePrj>Musterschule</NamePrj>
<LblPrj>Neubau einer erfundenen Schule</LblPrj>
</PrjInfo>
<Award>
<DP>84</DP>
<AwardInfo>
<Cur>EUR</Cur>
<BidDate>2027-02-01</BidDate>
</AwardInfo>
<CTR>
<Address>
<Name1>Musterbau GmbH</Name1>
<Street>Beispielweg 1</Street>
<PCode>12345</PCode>
<City>Musterstadt</City>
</Address>
<AwardNo>M-2027-04</AwardNo>
</CTR>
<BoQ ID="BOQ">
<BoQInfo>
<Name>Rohbau</Name>
<BoQBkdn>
<Type>BoQLevel</Type>
<Length>2</Length>
<Num>Yes</Num>
</BoQBkdn>
<BoQBkdn>
<Type>BoQLevel</Type>
<Length>2</Length>
<Num>Yes</Num>
</BoQBkdn>
<BoQBkdn>
<Type>Item</Type>
<Length>4</Length>
<Num>Yes</Num>
</BoQBkdn>
<BoQBkdn>
<Type>Index</Type>
<Length>1</Length>
<Num>No</Num>
</BoQBkdn>
<Totals>
<Total>24093.38</Total>
</Totals>
</BoQInfo>
<BoQBody>
<BoQCtgy ID="C1" RNoPart="01">
<BoQBody>
<BoQCtgy ID="C11" RNoPart="01">
<BoQBody>
<Itemlist>
<Item ID="I1" RNoPart="0010">
<UP>84.50</UP>
<IT>10604.75</IT>
<Description>
<CompleteText>
<DetailTxt>
<TextComplement MarkLbl="1" Kind="Bidder">
<ComplBody><p><span>Muster &amp; Söhne &lt;Typ 7&gt;</span></p><p><span>blau</span></p></ComplBody>
</TextComplement>
</DetailTxt>
</CompleteText>
</Description>
</Item>
<Item ID="I2" RNoPart="0010" RNoIndex="A">
<UP>92.00</UP>
<IT>11546.00</IT>
</Item>
<Item ID="I3" RNoPart="0020">
<UP>55.00</UP>
</Item>
<Item ID="I4" RNoPart="0030">
<Qty>3</Qty>
<UP>10.00</UP>
<IT>30.00</IT>
</Item>
</Itemlist>
</BoQBody>
<Totals>
<Total>10634.75</Total>
</Totals>
</BoQCtgy>
</BoQBody>
<Totals>
<Total>10634.75</Total>
</Totals>
</BoQCtgy>
<BoQCtgy ID="C2" RNoPart="02">
<BoQBody>
<Itemlist>
<Item ID="I5" RNoPart="0010">
<UP>12500.00</UP>
<IT>12500.00</IT>
</Item>
<MarkupItem ID="M1" RNoPart="0020">
<ITMarkup>12500.00</ITMarkup>
<Markup>5</Markup>
<IT>625.00</IT>
</MarkupItem>
<MarkupItem ID="M2" RNoPart="0030">
<ITMarkup>13345.00</ITMarkup>
<Markup>2.5</Markup>
<IT>333.63</IT>
</MarkupItem>
</Itemlist>
</BoQBody>
<Totals>
<Total>13458.63</Total>
</Totals>
</BoQCtgy>
</BoQBody>
</BoQ>
</Award>
</GAEB>
"#;
    let written = &xml[xml.find("<PrjInfo>").unwrap()..];
    for (n, (written, expected)) in written.lines().zip(expected.lines()).enumerate() {
        assert_eq!(written, expected, "line {}", n + 1);
    }
    assert_eq!(written.len(), expected.len());
}

#[test]
fn what_is_not_priced_is_not_offered() {
    let list = [item("1", "2", "a"), item("2", "3", "b"), surcharge("3", "AllInCat", &[])].concat();
    let (mut store, id) = priced(&around(&format!("<Itemlist>{list}</Itemlist>")), &[Some("0"), None, None]);
    let xml = exported(&store, id, "gaps");
    assert!(xml.contains("DA84/3.2") && xml.contains("<VersDate>2013-10</VersDate>"), "the version of the tender");
    // A price of 0 is a price.
    assert_eq!(
        part(&xml, "<Item ", "</Item>"),
        "<Item ID=\"I1\" RNoPart=\"1\">\n<UP>0.00</UP>\n<IT>0.00</IT>\n</Item>"
    );
    assert!(xml.contains("<Item ID=\"I2\" RNoPart=\"2\">\n<NotOffered>Yes</NotOffered>\n</Item>"));
    assert!(xml.contains("<MarkupItem ID=\"M3\" RNoPart=\"3\">\n<ITMarkup>0.00</ITMarkup>\n</MarkupItem>"));

    // 2 × 1,55 = 3,10; 7 % of it are 0,217
    let boq = store.boq_tree(id).unwrap();
    let price = ItemPatch { unit_price: Some(Some(UnitPrice::parse("1.55").unwrap())), ..ItemPatch::default() };
    store.update_item(boq.items()[0].item.id, &price).unwrap();
    store.update_boq(id, "LV", "anders", 700).unwrap();
    let xml = exported(&store, id, "vat");
    let totals = "<Totals>\n<Total>3.10</Total>\n<VAT>7</VAT>\n<TotalNet>3.10</TotalNet>\n\
                  <VATAmount>0.22</VATAmount>\n<TotalGross>3.32</TotalGross>\n</Totals>";
    assert_eq!(part(&xml, "<Totals>", "</Totals>"), totals);
    assert!(xml.contains("<Name>LV 01</Name>"), "the client's name of the LV, not the own one");
}

/// Lots with a group, one that is an alternative, and one that is dropped.
#[test]
fn lots_and_alternative_areas() {
    let lot = |number: u8, more: &str, items: &str| {
        format!(
            r#"<BoQCtgy ID="L{number}" RNoPart="{number}"><LblTx><p><span>Los</span></p></LblTx>{more}
               <BoQBody><Itemlist>{items}</Itemlist></BoQBody></BoQCtgy>"#
        )
    };
    let items = |ids: [&str; 3]| {
        let bedarf = item(ids[1], "1", "b").replace("<Qty>", "<Provis>WithoutTotal</Provis><Qty>");
        [item(ids[0], "2", "a"), bedarf, surcharge(ids[2], "AllInCat", &[])].concat()
    };
    let area = |serial: u8| format!("<ALNBGroupNo>1</ALNBGroupNo><ALNBSerNo>{serial}</ALNBSerNo>");
    let lots = [
        lot(1, &area(0), &items(["11", "12", "13"])),
        lot(2, &area(1), &items(["21", "22", "23"])),
        lot(3, "<NotApplBoQ>Yes</NotApplBoQ>", &item("31", "1", "c")),
        lot(4, "", &item("41", "1", "d")),
    ];
    let xml = around(&lots.concat())
        .replace("<BoQBkdn><Type>Item", "<BoQBkdn><Type>Lot</Type><Length>1</Length><Num>Yes</Num></BoQBkdn><BoQBkdn><Type>Item")
        .replace("</BoQBody>\n    </BoQ>", r#"</BoQBody><LotGrp ID="G1"><LotGrNo>A</LotGrNo><RefLotNo IDRef="L1"/><RefLotNo IDRef="L4"/></LotGrp></BoQ>"#);
    assert!(xml.contains("LotGrp") && xml.contains("<Type>Lot<"));
    valid(&xml, "83", "lots");

    let values = [Some("100"), Some("1000"), Some("10"), Some("90"), Some("1000"), Some("10"), Some("7")];
    let (store, id) = priced(&xml, &values);
    // Lot 1: 200,00 + 10 % = 220,00; lot 4: 7,00. Lot 2 has a sum of its own, 180,00 + 18,00, which does not count.
    assert_eq!(store.boq_tree(id).unwrap().sums().net.to_de(), "227,00");
    let answer = exported(&store, id, "lots");
    let total = |from: &str, to: &str| {
        let part = part(&answer, from, to);
        let start = part.rfind("<Total>").unwrap() + 7;
        part[start..start + part[start..].find('<').unwrap()].to_owned()
    };
    assert_eq!(total("<BoQCtgy ID=\"L1\"", "</BoQCtgy>"), "220.00");
    assert_eq!(total("<BoQCtgy ID=\"L2\"", "</BoQCtgy>"), "198.00");
    assert_eq!(total("<LotGrp ID=\"G1\"", "</LotGrp>"), "227.00");
    assert!(!answer.contains("L3") && !answer.contains("I31"), "nobody offers what was dropped");
    assert_eq!(answer.matches("<IT>").count(), 5, "no amount where the client only wants a unit price");
}

#[test]
fn what_is_missing_for_a_file_is_said() {
    let (mut store, id) = priced(&around(&format!("<Itemlist>{}</Itemlist>", item("1", "1", "a"))), &[None]);
    let refused = |store: &Store, id| match offer_x84(store, id) {
        Err(Error::Gaeb(e)) => e,
        other => panic!("expected a refusal, got {other:?}"),
    };
    store.save_company(&Company { address: "Musterstadt".into(), ..company() }).unwrap();
    assert_eq!(refused(&store, id), GaebError::Address);
    store.save_company(&company()).unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let own = store.create_boq(project, &NewBoq::new("LV 01", "Rohbau")).unwrap().id;
    assert_eq!(refused(&store, own), GaebError::NotFromTender);
    assert!(matches!(offer_x84(&store, BoqId(-1)), Err(Error::NotFound(Entity::Boq))));
    assert!(matches!(offer_x84(&Store::open_in_memory().unwrap(), id), Err(Error::NotFound(Entity::Boq))));
}

#[test]
fn the_sample_tenders_are_valid() {
    valid(TENDER, "83", "sample");
    valid(&around(&format!("<Itemlist>{}</Itemlist>", item("1", "1", "a"))), "83", "small sample");
    // The check itself must notice an element that is out of place.
    if let Some(result) = checked(&TENDER.replace("<Qty>10</Qty>", "<UP>10</UP>"), "83", "wrong sample") {
        assert!(result.unwrap_err().contains("UP"), "the wrong element is named");
    }
}
