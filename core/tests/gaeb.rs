//! Importing a client's tender. All tenders are invented.
#![allow(clippy::unwrap_used, clippy::panic)]

mod tender;

use openava_core::check::Code;
use openava_core::gaeb::{self, GaebError, Notice, NoticeCode};
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::*;
use tender::{TENDER, around, item, surcharge};

fn imported(xml: &str) -> (Store, BoqTree) {
    let mut store = Store::open_in_memory().unwrap();
    let boq = store.import_tender(None, &gaeb::read(xml.as_bytes()).unwrap()).unwrap();
    let tree = store.boq_tree(boq.id).unwrap();
    (store, tree)
}

/// Everything in the order of the LV, with the number where there is one.
fn outline(tree: &BoqTree) -> Vec<String> {
    fn add(entries: Vec<Entry<'_>>, lines: &mut Vec<String>) {
        for entry in entries {
            match entry {
                Entry::Note(note) => lines.push(format!("- {}", note.title)),
                Entry::Item(node) => lines.push(format!("{} {}", node.oz, node.item.short_text)),
                Entry::Section(node) => {
                    lines.push(format!("{} {}", node.oz, node.section.title));
                    add(node.entries(), lines);
                }
            }
        }
    }
    let mut lines = Vec::new();
    add(tree.entries(), &mut lines);
    lines
}

fn refused(xml: &str) -> GaebError {
    match gaeb::read(xml.as_bytes()) {
        Err(Error::Gaeb(e)) => e,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn a_tender_arrives_complete_and_in_order() {
    let (store, tree) = imported(TENDER);
    assert_eq!(
        outline(&tree),
        [
            "- Angaben zur Vergabe",
            "- Vertragsbedingungen",
            "- Vorbemerkungen",
            "01 Betonarbeiten",
            "- Ausführungsbeschreibung 3 Sichtbeton",
            "01.01 Wände",
            "01.01.0010 Wand C25/30, 25 cm",
            "01.01.0010.A Wand als Fertigteil",
            "- Die folgenden Positionen nur auf Anordnung",
            "01.01.0020 Stundenlohn Facharbeiter",
            "01.01.0030 Einbauteile",
            "02 Baustelleneinrichtung",
            "02.0010 Baustelle einrichten",
            "02.0020 Zuschlag für Winterbau",
            "02.0030 Zuschlag für Nachtarbeit",
            "- 03 Abbruch: entfällt",
        ]
    );
    assert_eq!(
        tree.notes[0].text,
        "Voraussichtlicher Beginn der Ausführung: 03.05.2027\nVoraussichtliches Ende der Ausführung: 30.11.2027\n\
         Ort der Abgabe: Rathaus, Zimmer 7\nAusführungsort: Baufeld am Musterplatz"
    );
    assert_eq!(tree.notes[1].text, "Es gilt die VOB.");
    assert_eq!(tree.notes[2].text, "Alle Maße sind am Bau zu prüfen.");

    let project = store.project(tree.boq.project_id).unwrap();
    assert_eq!(
        (project.name.as_str(), project.description.as_str()),
        ("Musterschule", "Neubau einer erfundenen Schule")
    );
    let boq = &tree.boq;
    assert_eq!(
        (boq.name.as_str(), boq.title.as_str(), boq.vat_basis_points),
        ("Rohbau", "Rohbauarbeiten Schule", 1_900)
    );
    let info = boq.tender.as_ref().unwrap();
    assert_eq!(info.award_number, "M-2027-04");
    assert_eq!(info.client, "Stadt Musterstadt\nHochbauamt\nBeispielweg 1\n00000 Musterstadt");
    assert_eq!((info.opening.as_deref(), info.opening_time.as_deref()), (Some("2027-02-15"), Some("10:30")));
    assert_eq!(store.offer(boq.id, Lang::De).unwrap().client, info.client, "the offer goes to the client");
}

#[test]
fn positions_keep_texts_quantities_and_kinds() {
    let (store, tree) = imported(TENDER);
    let items: Vec<_> = tree.items().into_iter().map(|node| &node.item).collect();
    let [wall, precast, hourly, parts, site, winter, night] = items.as_slice() else {
        panic!("{} positions", items.len())
    };

    assert_eq!(
        wall.long_text,
        "Siehe: Ausführungsbeschreibung 3 Sichtbeton\n\nWand aus Ortbeton C25/30\n- Dicke 25 cm\n- Höhe bis 3 m\n\
         Fabrikat der Schalung [Bieterangabe 1]"
    );
    assert_eq!((wall.quantity, wall.unit.as_str()), (Quantity::parse("125.5").unwrap(), "m²"));
    assert_eq!(wall.alternatives, Some(Alternatives { group: 1, serial: 0 }));
    assert_eq!(precast.kind, ItemKind::Alternative);
    assert_eq!(tree.base_of(precast).unwrap().oz, "01.01.0010");
    assert_eq!(hourly.kind, ItemKind::Optional);
    assert_eq!(hourly.long_text, "Wiederholungsbeschreibung, siehe: Position 01.01.0010");
    assert_eq!((parts.kind, parts.quantity_open), (ItemKind::OptionalCounted, true));
    assert_eq!((site.quantity, site.unit.as_str()), (Quantity::parse("1").unwrap(), "psch"), "lump sum");
    assert_eq!(site.long_text, "Baustelle einrichten\nund wieder räumen\n\nUnterbeschreibung 1 (1 St):\nKran");

    assert_eq!(winter.surcharge, Some(Surcharge { on: SurchargeOn::Preceding, percent: None }));
    assert_eq!(night.surcharge, Some(Surcharge { on: SurchargeOn::Listed, percent: None }));
    assert_eq!(night.long_text, "Zuschlag auf:\n- Position 01.01.0010, Menge 10,000\n- Position 02.0010");

    let gaps = store.bidder_texts(tree.boq.id).unwrap();
    let gap = BidderText { mark: 1, caption: "Fabrikat der Schalung".into(), value: String::new() };
    assert_eq!((gaps.len(), &gaps[&wall.id]), (1, &vec![gap]));
}

#[test]
fn what_cannot_be_shown_is_named() {
    let (store, tree) = imported(TENDER);
    let notices: Vec<_> =
        store.tender_notices(tree.boq.id).unwrap().into_iter().map(|n| (n.code, n.oz, n.detail)).collect();
    let expect = |code, oz: &str, detail: &str| (code, oz.to_owned(), detail.to_owned());
    assert_eq!(
        notices,
        [
            expect(NoticeCode::AreaVoid, "03", ""),
            expect(NoticeCode::PriceBreakdown, "", "1"),
            expect(NoticeCode::OtherVat, "01.01.0030", "7 %"),
        ]
    );
    let findings = store.check_boq(tree.boq.id).unwrap();
    let of = |code: Code| findings.iter().filter(|f| f.code == code).map(|f| f.oz.as_str()).collect::<Vec<_>>();
    assert_eq!(of(Code::Tender(NoticeCode::OtherVat)), ["01.01.0030"]);
    assert_eq!(of(Code::QuantityOpen), ["01.01.0030"]);
    assert_eq!(of(Code::BidderTextMissing), ["01.01.0010"]);
    assert_eq!(of(Code::PriceMissing).len(), 5);
    assert_eq!(of(Code::SurchargeMissing), ["02.0020", "02.0030"]);
    assert_eq!(of(Code::LongTextMissing), [""; 0], "the texts are the client's");

    // Pictures, long units, unknown elements and alternative areas.
    let odd = r#"<BoQCtgy ID="A" RNoPart="1"><LblTx><span>A</span></LblTx><ALNBGroupNo>1</ALNBGroupNo><ALNBSerNo>1</ALNBSerNo>
        <BoQBody><Itemlist><Item ID="I" RNoPart="1"><Qty>1</Qty><QU>Stück</QU><Neues>x</Neues><Description><CompleteText>
        <DetailTxt><Text><Image Type="image/png">AAAA</Image></Text></DetailTxt></CompleteText></Description></Item></Itemlist></BoQBody></BoQCtgy>"#;
    let tender = gaeb::read(around(odd).replace("3.2", "3.1").as_bytes()).unwrap();
    let codes: Vec<_> = tender.notices.iter().map(|n| (n.code, n.oz.as_str(), n.detail.as_str())).collect();
    assert_eq!(
        codes,
        [
            (NoticeCode::Version, "", "3.1"),
            (NoticeCode::AreaAlternative, "1", ""),
            (NoticeCode::Picture, "1.1", ""),
            (NoticeCode::UnitCut, "1.1", "Stück"),
            (NoticeCode::Ignored, "1.1", "Neues"),
        ]
    );
}

#[test]
fn only_what_the_client_left_open_can_be_changed() {
    let (mut store, tree) = imported(TENDER);
    let boq = tree.boq.id;
    let section = tree.sections[1].section.id;
    let items: Vec<ItemId> = tree.items().iter().map(|node| node.item.id).collect();
    let locked = |result: Result<()>| assert!(matches!(result, Err(Error::Locked)), "{result:?}");
    let patch = ItemPatch::default;

    locked(store.add_section(boq, None, SectionKind::Title, None, "neu").map(drop));
    locked(store.rename_section(section, "neu").map(drop));
    locked(store.delete_section(section));
    locked(store.add_item(section, &NewItem::default()).map(drop));
    locked(store.duplicate_item(items[0]).map(drop));
    locked(store.delete_item(items[0]));
    let entry = CatalogText { short_text: "Wand".into(), unit: "m²".into(), ..CatalogText::default() };
    let entry = store.add_catalog_entry(&entry, None).unwrap().id;
    locked(store.insert_from_catalog(section, entry, Quantity::ZERO, &Default::default()).map(drop));
    let quantity = Quantity::parse("3").unwrap();
    for forbidden in [
        ItemPatch { number: Some("0099".into()), ..patch() },
        ItemPatch { short_text: Some("neu".into()), ..patch() },
        ItemPatch { long_text: Some("neu".into()), ..patch() },
        ItemPatch { unit: Some("St".into()), ..patch() },
        ItemPatch { quantity: Some(quantity), ..patch() },
        ItemPatch { kind: Some(ItemKind::Optional), ..patch() },
    ] {
        locked(store.update_item(items[0], &forbidden).map(drop));
    }
    assert_eq!(store.boq_tree(boq).unwrap(), tree, "nothing has changed");

    // Prices: 125,5 × 100,00 = 12.550,00; the alternative and the hours do not count;
    // 3 × 10,00 = 30,00; 1 × 500,00 = 500,00. Surcharges: 5 % of 500,00 = 25,00;
    // 2,5 % of 10 × 100,00 + 500,00 = 37,50.
    let price = |text: &str| ItemPatch { unit_price: Some(Some(UnitPrice::parse(text).unwrap())), ..patch() };
    for (id, text) in items.iter().zip(["100", "90", "55", "10", "500"]) {
        store.update_item(*id, &price(text)).unwrap();
    }
    store.update_item(items[3], &ItemPatch { quantity: Some(quantity), ..patch() }).unwrap();
    store.fill_in(items[0], 1, " Musterschalung \n").unwrap();
    for (id, text) in [(items[5], "5"), (items[6], "2.5")] {
        let percent = Percent::parse_in(text, Lang::En).unwrap();
        store.update_item(id, &ItemPatch { percent: Some(Some(percent)), ..patch() }).unwrap();
        locked(store.update_item(id, &price("1")).map(drop));
        locked(store.update_item(id, &ItemPatch { quantity: Some(quantity), ..patch() }).map(drop));
    }
    let percent = ItemPatch { percent: Some(None), ..patch() };
    assert!(matches!(store.update_item(items[0], &percent), Err(Error::NotFound(Entity::Surcharge))));
    let sums = store.boq_tree(boq).unwrap().sums();
    assert_eq!((sums.net.to_de().as_str(), sums.unpriced), ("13.142,50", 0));
    let findings = store.check_boq(boq).unwrap();
    assert!(findings.iter().all(|f| matches!(f.code, Code::Tender(_))), "{findings:?}");

    assert!(store.update_item(items[0], &price("1.005")).is_err(), "the client wants two decimals");
    assert!(matches!(store.fill_in(items[0], 2, "x"), Err(Error::NotFound(Entity::BidderText))));
    store.delete_boq(boq).unwrap();
}

/// The rules are those of the GAEB documentation for `MarkupItem`.
#[test]
fn surcharges_apply_to_what_stands_before_them() {
    let marked =
        |number: &str, quantity: &str| item(number, quantity, "x").replace("<Qty>", "<MarkupIt>Yes</MarkupIt><Qty>");
    let first = [
        marked("0010", "10"),
        item("0020", "1", "x"),
        surcharge("0030", "IdentAsMark", &[]),
        surcharge("0040", "IdentAsMark", &[]),
        marked("0050", "2"),
        marked("0060", "1").replace("<MarkupIt>", "<Provis>WithoutTotal</Provis><MarkupIt>"),
        surcharge("0070", "IdentAsMark", &[]),
        surcharge("0080", "AllInCat", &[]),
        item("0090", "1", "after all surcharges"),
    ];
    let second = [
        surcharge("0100", "ListInSubQty", &[("0010", Some("4")), ("0050", None), ("0060", None)]),
        surcharge("0110", "AllInCat", &[]),
    ];
    let title = |number: u8, items: &[String]| {
        format!(
            r#"<BoQCtgy ID="C{number}" RNoPart="{number}"><LblTx><p><span>Titel</span></p></LblTx>
               <BoQBody><Itemlist>{}</Itemlist></BoQBody></BoQCtgy>"#,
            items.concat()
        )
    };
    let (mut store, tree) = imported(&around(&[title(1, &first), title(2, &second)].concat()));
    assert_eq!(store.tender_notices(tree.boq.id).unwrap(), []);
    let fill = [
        ("1.0010", "3.33", "33,30"),
        ("1.0020", "100", "100,00"),
        ("1.0030", "10%", "3,33"), // of 33,30: only what is marked
        ("1.0040", "20%", "6,66"), // directly behind another one: of 33,30 as well
        ("1.0050", "50", "100,00"),
        ("1.0060", "1000", "1.000,00"), // not in the sum, so it bears no surcharge
        ("1.0070", "5%", "5,00"),       // of 100,00: only since the surcharge before
        ("1.0080", "1%", "2,33"),       // of 33,30 + 100,00 + 100,00, but not of the surcharges
        ("1.0090", "7", "7,00"),
        ("2.0100", "2.5%", "2,83"), // of 4 × 3,33 + 100,00 = 113,32
        ("2.0110", "50%", "0,00"),  // nothing stands before it in its title
    ];
    for (node, (oz, value, _)) in tree.items().into_iter().zip(fill) {
        assert_eq!(node.oz, oz);
        let patch = match value.strip_suffix('%') {
            Some(value) => {
                ItemPatch { percent: Some(Some(Percent::parse_in(value, Lang::En).unwrap())), ..ItemPatch::default() }
            }
            None => ItemPatch { unit_price: Some(Some(UnitPrice::parse(value).unwrap())), ..ItemPatch::default() },
        };
        store.update_item(node.item.id, &patch).unwrap();
    }
    let tree = store.boq_tree(tree.boq.id).unwrap();
    for (node, (oz, _, total)) in tree.items().into_iter().zip(fill) {
        assert_eq!(node.total().unwrap().to_de(), total, "{oz}");
    }
    // 33,30 + 100,00 + 3,33 + 6,66 + 100,00 + 5,00 + 2,33 + 7,00
    assert_eq!(tree.sections[0].sums().net.to_de(), "257,62");
    assert_eq!(tree.sums().net.to_de(), "260,45");

    // A reference that leads nowhere, or to another surcharge, is pointed out.
    for on in [&[("77", None)][..], &[]] {
        let list = [item("1", "1", "x"), surcharge("2", "ListInSubQty", on)].concat();
        let read = gaeb::read(around(&format!("<Itemlist>{list}</Itemlist>")).as_bytes()).unwrap();
        assert_eq!(read.notices, [Notice { code: NoticeCode::Surcharge, oz: "2".into(), detail: String::new() }]);
    }
}

#[test]
fn an_lv_without_titles_and_numbers_out_of_order() {
    let items = [item("9", "1", "neun"), item("10", "2.5", "zehn"), item("2", "+3", "zwei")].concat();
    let (mut store, tree) = imported(&around(&format!("<Itemlist>{items}</Itemlist>")));
    assert_eq!(outline(&tree), [" Erfundene Arbeiten", "9 neun", "10 zehn", "2 zwei"], "the order of the file");
    assert!(tree.boq.tender.unwrap().opening.is_none());

    // The same file again gets a name of its own.
    let tender = gaeb::read(around("<Itemlist/>").as_bytes()).unwrap();
    assert_eq!(tender.positions(), 0);
    let project = tree.boq.project_id;
    let names: Vec<_> = (0..2).map(|_| store.import_tender(Some(project), &tender).unwrap().name).collect();
    assert_eq!(names, ["LV 01 (2)", "LV 01 (3)"]);
}

#[test]
fn files_that_would_lead_to_a_wrong_offer_are_refused() {
    let list = |items: &str| around(&format!("<Itemlist>{items}</Itemlist>"));
    let quantity = |text: &str| refused(&list(&item("1", text, "x")));
    for bad in ["-1", "1,5", "1.0005", "123456789", "viel", "1e3", "NaN"] {
        assert_eq!(quantity(bad), GaebError::Quantity { oz: "1".into(), text: bad.into() });
    }
    assert_eq!(
        refused(&list(&[item("1", "1", "a"), item("1", "1", "b")].concat())),
        GaebError::NumberTwice("1".into())
    );
    assert_eq!(
        refused(&list(&surcharge("1", "Anders", &[]))),
        GaebError::Surcharge { oz: "1".into(), text: "Anders".into() }
    );
    assert_eq!(
        refused(&list(&surcharge("1", "ListInSubQty", &[("2", Some("-1"))]))),
        GaebError::Quantity { oz: "1".into(), text: "-1".into() }
    );
    assert!(matches!(refused(&list(&item("", "1", "a"))), GaebError::BadNumber(_)));
    assert!(matches!(refused(&list(&item("1/2", "1", "a"))), GaebError::BadNumber(_)));
    assert_eq!(refused(&TENDER.replace(">EUR<", ">CHF<")), GaebError::Currency("CHF".into()));
    assert_eq!(refused(&TENDER.replace("<DP>83</DP>", "<DP>84</DP>")), GaebError::NotATender("84".into()));
    assert_eq!(refused("<GAEB><Award><DP>83</DP></Award></GAEB>"), GaebError::NoBoq);
    assert_eq!(refused("<html/>"), GaebError::NotGaeb);
    assert_eq!(refused("%PDF-1.7"), GaebError::NotGaeb);
    assert_eq!(refused(""), GaebError::NotGaeb);
    assert_eq!(refused("#begin[GAEB]\n#end[GAEB]"), GaebError::OldFormat);
    assert_eq!(refused(&format!("{:<80}\n", "00        83L")), GaebError::OldFormat);
    assert!(matches!(refused(&TENDER[..TENDER.len() / 2]), GaebError::Broken(_)));
    for lang in [Lang::De, Lang::En] {
        assert!(!Error::from(quantity("-1")).message(lang).is_empty());
    }
}

/// Files made to do harm, and files damaged at random.
#[test]
fn hostile_files_do_no_harm() {
    let laughs = r#"<!DOCTYPE a [<!ENTITY a "ha"><!ENTITY b "&a;&a;&a;&a;">]><GAEB>&b;</GAEB>"#;
    assert!(matches!(refused(laughs), GaebError::Broken(_)));
    let secret = r#"<!DOCTYPE a [<!ENTITY a SYSTEM "file:///etc/passwd">]><GAEB>&a;</GAEB>"#;
    assert!(matches!(refused(secret), GaebError::Broken(_)));
    for name in ["BoQBody", "span"] {
        let deep = format!("{}{}", format!("<{name}>").repeat(200_000), format!("</{name}>").repeat(200_000));
        assert!(matches!(refused(&around(&deep)), GaebError::Broken(_)), "{name}");
    }
    assert_eq!(refused(&around(&"<a/>".repeat(2_100_000))), GaebError::TooLarge);
    assert_eq!(refused(&" ".repeat(65 * 1024 * 1024)), GaebError::TooLarge);

    let mut random = 7_u32;
    let mut next = |max: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % max
    };
    let mut read = 0;
    let mut store = Store::open_in_memory().unwrap();
    let address = "Beispielweg 1\n12345 Musterstadt".into();
    store.save_company(&Company { name: "Musterbau".into(), address, ..Company::default() }).unwrap();
    for _ in 0..3_000 {
        let mut bytes = TENDER.as_bytes().to_vec();
        match next(3) {
            0 => {
                let at = next(bytes.len());
                bytes[at] = next(256) as u8;
            }
            1 => {
                let at = next(bytes.len() - 30);
                bytes.drain(at..at + next(30));
            }
            _ => {
                // Exchanges the content of an element for something it was not made for.
                let text = String::from_utf8(bytes).unwrap();
                let at = text.match_indices('>').nth(next(400)).unwrap().0 + 1;
                let strange = ["-1", "99999999999999999999", "\u{202E}", "ä".repeat(3_000).as_str(), "&#x9;", "0"]
                    [next(6)]
                .to_owned();
                bytes = format!("{}{strange}{}", &text[..at], &text[at..]).into_bytes();
            }
        }
        let Ok(tender) = gaeb::read(&bytes) else { continue };
        read += 1;
        // It may be refused, but what is stored can be read again.
        if let Ok(boq) = store.import_tender(None, &tender) {
            assert_eq!(store.boq_tree(boq.id).unwrap().items().len(), tender.positions());
            store.check_boq(boq.id).unwrap();
            // Whatever could be read can also be answered.
            gaeb::offer_x84(&store, boq.id).unwrap();
        }
    }
    assert!(read > 500, "only {read} damaged files could be read, so little was tested");
}
