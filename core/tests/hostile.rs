//! Whatever is put in, by a person, an assistant or a broken program: nothing panics, and what
//! is stored stays sound. All data is invented.
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, HashMap};

mod tender;

use openava_core::gaeb::GaebError;
use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::pdf::offer_pdf;
use openava_core::*;

const LANGS: [Lang; 2] = [Lang::De, Lang::En];

fn hostile_texts() -> Vec<String> {
    let mut texts: Vec<String> = [
        "",
        " ",
        "\0",
        "\n\r\t",
        "\u{FFFE}\u{FFFF}",
        "\u{202E}umgedreht",
        "e\u{301}\u{301}\u{301}",
        "👷🏽‍♀️",
        "'; DROP TABLE items; --",
        "%_\\",
        "<BoQ>&amp;]]>",
        "{",
        "{{}}",
        "{Dicke",
        "{Ä}{Ä}",
        "0",
        "-0",
        "-1",
        "00",
        "1e9",
        "NaN",
        "inf",
        "١٢٣",
        "1,",
        ",",
        ".",
        "1.2.3",
        "1,2,3",
        "9223372036854775807",
        "-9223372036854775808",
        "99999999999999999999999999",
        "0,0000000000000000000000001",
        "2026-02-30",
        "0000-00-00",
        "9999-12-31",
        "..",
        "31.12.99999",
        "LV 01",
        "0010",
    ]
    .map(str::to_owned)
    .to_vec();
    texts.push("ß".repeat(1_001));
    texts.push("{x}".repeat(2_000));
    texts.push("Langtext\n".repeat(12_000));
    texts
}

struct Ids {
    project: ProjectId,
    boq: BoqId,
    section: SectionId,
    item: ItemId,
    entry: CatalogEntryId,
}

/// Something real, so that the hostile values get past the first check.
fn filled(store: &mut Store) -> Ids {
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Rohbau")).unwrap().id;
    let section = store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id;
    let item = store.add_item(section, &NewItem::default()).unwrap().id;
    let text = CatalogText { short_text: "Wand {Dicke}".into(), unit: "m²".into(), ..CatalogText::default() };
    let entry = store.add_catalog_entry(&text, None).unwrap().id;
    Ids { project, boq, section, item, entry }
}

/// Everything that is stored can be read, checked, shown and written to XML.
fn assert_sound(store: &Store) {
    let can_offer = !store.company().unwrap().name.is_empty();
    let xml_safe =
        |text: &str| text.chars().all(|c| c == '\n' || !c.is_control() && c != '\u{FFFE}' && c != '\u{FFFF}');
    for project in store.projects().unwrap() {
        assert!(xml_safe(&project.name) && !project.name.is_empty());
        for boq in store.boqs(project.id).unwrap() {
            let tree = store.boq_tree(boq.id).unwrap();
            for node in tree.items() {
                let item = &node.item;
                assert!(node.oz.len() <= 14 + 4, "{}", node.oz); // digits and the points between them
                assert!(xml_safe(&item.short_text) && xml_safe(&item.long_text) && xml_safe(&item.unit));
                assert!(!item.short_text.contains('\n'));
                let filled = item.surcharge.map_or(item.unit_price.is_some(), |s| s.percent.is_some());
                assert_eq!(node.total().is_some(), filled);
            }
            if can_offer {
                offer_pdf(store, boq.id, Lang::De).unwrap();
            }
            // An address without a town or an enormous sum is refused, everything else gives sound XML.
            match gaeb::offer_x84(store, boq.id) {
                Ok(file) => assert!(roxmltree::Document::parse(std::str::from_utf8(&file).unwrap()).is_ok()),
                Err(error) => {
                    let known = matches!(error, Error::Gaeb(GaebError::Address | GaebError::NotFromTender));
                    assert!(known || matches!(error, Error::CompanyMissing | Error::TotalTooLarge), "{error}");
                }
            }
            match gaeb::tender_x83(store, boq.id) {
                Ok(file) => assert!(roxmltree::Document::parse(std::str::from_utf8(&file).unwrap()).is_ok()),
                Err(error) => {
                    assert!(matches!(error, Error::Gaeb(GaebError::Address | GaebError::FromTender)), "{error}");
                }
            }
            for finding in store.check_boq(boq.id).unwrap() {
                assert!(LANGS.iter().all(|&lang| !finding.message(lang).is_empty()));
            }
        }
    }
    for entry in store.search_catalog("", usize::MAX).unwrap() {
        assert!(xml_safe(&entry.short_text) && !entry.short_text.is_empty() && !entry.unit.is_empty());
        store.catalog_prices(entry.id).unwrap();
    }
}

fn quiet<T>(result: Result<T>) {
    if let Err(error) = result {
        assert!(LANGS.iter().all(|&lang| !error.message(lang).is_empty()));
    }
}

#[test]
fn hostile_texts_in_every_function() {
    for text in hostile_texts() {
        let t = text.as_str();
        let mut store = Store::open_in_memory().unwrap();
        let s = &mut store;
        let ids = filled(s);

        quiet(s.create_project(t, t));
        quiet(s.update_project(ids.project, t, t));
        quiet(s.create_boq(ids.project, &NewBoq::new(t, "Titel")));
        quiet(s.create_boq(ids.project, &NewBoq::new("LV 02", t)));
        quiet(s.update_boq(ids.boq, t, "Titel", 1_900));
        quiet(s.update_boq(ids.boq, "LV", t, 1_900));
        quiet(s.add_section(ids.boq, None, SectionKind::Title, Some(t), "Titel"));
        quiet(s.add_section(ids.boq, None, SectionKind::Title, None, t));
        quiet(s.rename_section(ids.section, t));
        quiet(s.add_item(ids.section, &NewItem { number: Some(text.clone()), ..NewItem::default() }));
        for patch in [
            ItemPatch { number: Some(text.clone()), ..ItemPatch::default() },
            ItemPatch { short_text: Some(text.clone()), ..ItemPatch::default() },
            ItemPatch { long_text: Some(text.clone()), ..ItemPatch::default() },
            ItemPatch { unit: Some(text.clone()), ..ItemPatch::default() },
        ] {
            quiet(s.update_item(ids.item, &patch));
        }
        quiet(s.duplicate_item(ids.item));
        quiet(s.save_item_to_catalog(ids.item, t));
        let entry = |short: &str, unit: &str| CatalogText {
            short_text: short.into(),
            long_text: text.clone(),
            unit: unit.into(),
            trade: text.clone(),
            cost_group: None,
        };
        quiet(s.add_catalog_entry(&entry(t, "m"), None));
        quiet(s.add_catalog_entry(&entry("Wand", t), None));
        quiet(s.update_catalog_entry(ids.entry, &entry(t, "m")));
        quiet(s.search_catalog(t, 10));
        let price = NewCatalogPrice {
            price: UnitPrice::ZERO,
            valid_from: Some(text.clone()),
            source: PriceSource::Other,
            note: text.clone(),
        };
        quiet(s.add_catalog_price(ids.entry, &price));
        let values = HashMap::from([("Dicke".to_owned(), text.clone()), (text.clone(), text.clone())]);
        quiet(s.insert_from_catalog(ids.section, ids.entry, Quantity::ZERO, &values));

        let company = |name: &str, block: &str| Company {
            name: name.into(),
            address: block.into(),
            contact: block.into(),
            footer: block.into(),
            logo: None,
        };
        quiet(s.save_company(&company(t, "")));
        quiet(s.save_company(&company("Musterbau", t)));
        quiet(s.save_company(&Company { logo: Some(t.into()), ..company("Musterbau", "") }));
        let offer = s.offer(ids.boq, Lang::De).unwrap();
        for hostile in [
            Offer { number: text.clone(), ..offer.clone() },
            Offer { date: text.clone(), ..offer.clone() },
            Offer { valid_until: Some(text.clone()), ..offer.clone() },
            Offer { client: text.clone(), ..offer.clone() },
            Offer { intro: text.clone(), closing: text.clone(), ..offer },
        ] {
            quiet(s.save_offer(ids.boq, &hostile));
            s.offer(ids.boq, Lang::En).unwrap();
        }

        quiet(gaeb::read(t.as_bytes()));
        let escaped = t.replace('&', "&amp;").replace('<', "&lt;");
        for number in ["1", t] {
            let items = tender::item(&number.replace(['&', '<', '"'], "?"), "1", &escaped);
            if let Ok(tender) = gaeb::read(tender::around(&format!("<Itemlist>{items}</Itemlist>")).as_bytes()) {
                quiet(s.import_tender(Some(ids.project), &tender));
            }
        }
        let boq = s.import_tender(None, &gaeb::read(tender::TENDER.as_bytes()).unwrap()).unwrap().id;
        let first = s.boq_tree(boq).unwrap().items()[0].item.id;
        quiet(s.fill_in(first, 1, t));
        assert!(s.bidder_texts(boq).unwrap()[&first].iter().all(|gap| gap.value.chars().count() <= 1_000));

        din276::search(t);
        placeholder::names(t);
        placeholder::fill(t, &values);
        for lang in LANGS {
            quiet(Quantity::parse_in(t, lang));
            quiet(UnitPrice::parse_in(t, lang));
            quiet(Percent::parse_in(t, lang));
            quiet(parse_percent(t, lang));
            format_date(&parse_date(t, lang), lang);
        }
        assert_sound(s);
    }
}

#[test]
fn hostile_numbers_and_ids() {
    let mut store = Store::open_in_memory().unwrap();
    let ids = filled(&mut store);
    let address = "Beispielweg 1\n12345 Musterstadt".into();
    store.save_company(&Company { name: "Musterbau".into(), address, ..Company::default() }).unwrap();
    let numbers = [i64::MIN, i64::MIN + 1, -1, 0, 1, 99_999_999_999, 9_999_999_999_999, i64::MAX - 1, i64::MAX];
    for a in numbers {
        for b in numbers {
            let (Ok(quantity), Ok(price)) = (Quantity::from_milli(a), UnitPrice::from_milli(b)) else { continue };
            let patch = ItemPatch { quantity: Some(quantity), unit_price: Some(Some(price)), ..ItemPatch::default() };
            quiet(store.update_item(ids.item, &patch));
            assert_sound(&store);
        }
        Money::from_cents(a).plus(Money::from_cents(a)).percentage(u32::MAX);
        assert!(LANGS.iter().all(|&lang| !Money::from_cents(a).format(lang).is_empty()));

        quiet(store.project(ProjectId(a)));
        quiet(store.boqs(ProjectId(a)));
        quiet(store.boq(BoqId(a)));
        quiet(store.boq_tree(BoqId(a)));
        quiet(store.offer(BoqId(a), Lang::De));
        quiet(offer_pdf(&store, BoqId(a), Lang::De));
        quiet(gaeb::offer_x84(&store, BoqId(a)));
        quiet(gaeb::tender_x83(&store, BoqId(a)));
        quiet(store.item(ItemId(a)));
        quiet(store.catalog_entry(CatalogEntryId(a)));
        quiet(store.add_section(ids.boq, Some(SectionId(a)), SectionKind::Lot, None, "x"));
        if a != 1 {
            assert!(store.delete_project(ProjectId(a)).is_err());
            assert!(store.delete_boq(BoqId(a)).is_err());
            assert!(store.delete_section(SectionId(a)).is_err());
            assert!(store.delete_item(ItemId(a)).is_err());
            assert!(store.delete_catalog_entry(CatalogEntryId(a)).is_err());
            assert!(store.delete_catalog_price(CatalogPriceId(a)).is_err());
        }
    }
    // The largest prices with the largest surcharges on them.
    let boq = store.import_tender(None, &gaeb::read(tender::TENDER.as_bytes()).unwrap()).unwrap().id;
    let items: Vec<_> = store.boq_tree(boq).unwrap().items().iter().map(|node| node.item.clone()).collect();
    for number in numbers.into_iter().chain([999_999_999, -999_999_999]) {
        for item in &items {
            let percent = Percent::from_millionths(number).ok().filter(|_| item.surcharge.is_some());
            let unit_price = UnitPrice::from_milli(number / 10 * 10).ok().filter(|_| item.surcharge.is_none());
            for patch in [
                ItemPatch { percent: Some(percent), ..ItemPatch::default() },
                ItemPatch { unit_price: Some(unit_price), ..ItemPatch::default() },
            ] {
                quiet(store.update_item(item.id, &patch));
            }
        }
        assert_sound(&store);
    }
    for digits in [0, 1, 4, 5, 9, 10, usize::MAX] {
        for vat in [0, 10_000, 10_001, u32::MAX] {
            let layout = OzLayout { level_digits: digits, item_digits: digits };
            quiet(store.create_boq(
                ids.project,
                &NewBoq { layout, vat_basis_points: vat, ..NewBoq::new(format!("{digits:.9} {vat}"), "x") },
            ));
        }
    }
    assert_sound(&store);
}

/// A simple generator, so that a failure can be repeated from its seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }
}

/// Many random edits, with the books kept a second time beside the database in plain integers.
#[test]
fn random_edits_agree_with_a_second_calculation() {
    for seed in 1..=8 {
        let mut dice = Dice(seed);
        let mut store = Store::open_in_memory().unwrap();
        let project = store.create_project("Musterhaus", "").unwrap().id;
        let boq = store.create_boq(project, &NewBoq::new("LV", "Rohbau")).unwrap().id;
        let mut sections: Vec<SectionId> = Vec::new();
        // Position → (title, quantity in thousandths, price in thousandths, in the sum)
        let mut books: BTreeMap<ItemId, (SectionId, i64, Option<i64>, bool)> = BTreeMap::new();

        for step in 0..400 {
            let context = format!("seed {seed}, step {step}");
            let pick = |dice: &mut Dice| books.keys().nth(dice.roll(books.len().max(1))).copied();
            match dice.roll(11) {
                0 if sections.len() < 90 => {
                    sections.push(store.add_section(boq, None, SectionKind::Title, None, "Titel").unwrap().id);
                }
                1 if step % 7 == 0 && !sections.is_empty() => {
                    let gone = sections.swap_remove(dice.roll(sections.len()));
                    store.delete_section(gone).unwrap();
                    books.retain(|_, (section, ..)| *section != gone);
                }
                2 => {
                    if let Some(id) = pick(&mut dice) {
                        store.delete_item(id).unwrap();
                        books.remove(&id);
                    }
                }
                3 => {
                    if let Some(id) = pick(&mut dice)
                        && let Ok(copy) = store.duplicate_item(id)
                    {
                        books.insert(copy.id, books[&id]);
                    }
                }
                4 => {
                    if let Some(id) = pick(&mut dice) {
                        let kind = ItemKind::ALL[dice.roll(4)];
                        // An alternative may be refused, then nothing may have changed.
                        if store.update_item(id, &ItemPatch { kind: Some(kind), ..ItemPatch::default() }).is_ok() {
                            books.entry(id).and_modify(|entry| entry.3 = kind.counts());
                        } else {
                            assert_eq!(kind, ItemKind::Alternative);
                        }
                    }
                }
                5..=7 => {
                    if let Some(id) = pick(&mut dice) {
                        let quantity = dice.roll(5_000_000) as i64;
                        let price = (dice.roll(5) > 0).then(|| dice.roll(9_000_000) as i64 - 1_000_000);
                        let patch = ItemPatch {
                            quantity: Some(Quantity::from_milli(quantity).unwrap()),
                            unit_price: Some(price.map(|p| UnitPrice::from_milli(p).unwrap())),
                            ..ItemPatch::default()
                        };
                        store.update_item(id, &patch).unwrap();
                        books.insert(id, (books[&id].0, quantity, price, books[&id].3));
                    }
                }
                _ if !sections.is_empty() => {
                    let section = sections[dice.roll(sections.len())];
                    books.insert(store.add_item(section, &NewItem::default()).unwrap().id, (section, 0, None, true));
                }
                _ => {}
            }
            if step % 20 > 0 {
                continue;
            }

            let tree = store.boq_tree(boq).unwrap();
            assert_eq!(tree.items().len(), books.len(), "{context}");
            // Rounding written differently from the core's: whole cents towards zero, then look at the rest.
            let cents = |quantity: i64, price: i64| {
                let exact = i128::from(quantity) * i128::from(price);
                let (whole, rest) = (exact / 10_000, exact % 10_000);
                whole + if rest.abs() >= 5_000 { exact.signum() } else { 0 }
            };
            let net: i128 = books.values().filter(|b| b.3).filter_map(|&(_, q, p, _)| p.map(|p| cents(q, p))).sum();
            assert_eq!(i128::from(tree.sums().net.raw()), net, "{context}");
            assert_eq!(tree.sums().unpriced, books.values().filter(|(_, _, p, _)| p.is_none()).count(), "{context}");
            let numbers: Vec<&String> = tree.items().iter().map(|node| &node.oz).collect();
            assert!(numbers.is_sorted_by(|a, b| a < b), "{context}: {numbers:?}");
        }
        assert_sound(&store);
    }
}

/// A stick that forgets, a disk that dies: a backup with wrong bytes is refused, or what it contains can be read.
#[test]
fn damaged_backups() {
    let mut store = Store::open_in_memory().unwrap();
    filled(&mut store);
    store.import_tender(None, &gaeb::read(tender::TENDER.as_bytes()).unwrap()).unwrap();
    let file = std::env::temp_dir().join(format!("openava-{}-damaged.openava", std::process::id()));
    store.back_up(&file).unwrap();
    let good = std::fs::read(&file).unwrap();
    let mut dice = Dice(7);
    let mut refused = 0;
    for round in 0..400 {
        let mut bytes = good.clone();
        // The first page describes all others and gets its share.
        let room = if round % 4 == 0 { 4_096 } else { bytes.len() };
        for _ in 0..=dice.roll(8) {
            bytes[dice.roll(room)] = dice.roll(256) as u8;
        }
        if round % 10 == 0 {
            bytes.truncate(dice.roll(good.len()));
        }
        std::fs::write(&file, bytes).unwrap();
        let Ok(read) = Store::read_backup(&file).inspect_err(|e| assert!(!e.message(Lang::De).is_empty())) else {
            refused += 1;
            continue;
        };
        quiet(read.company());
        quiet(read.search_catalog("", 10));
        for project in read.projects().unwrap_or_default() {
            for boq in read.boqs(project.id).unwrap_or_default() {
                quiet(read.boq_tree(boq.id));
                quiet(read.check_boq(boq.id));
                quiet(gaeb::tender_x83(&read, boq.id));
            }
        }
    }
    std::fs::remove_file(file).unwrap();
    assert!(refused > 40, "only {refused} were refused");
}
