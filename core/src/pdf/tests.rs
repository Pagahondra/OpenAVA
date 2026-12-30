//! Looks at the finished pages: nothing overlaps, nothing leaves the paper, nothing is lost.

use super::offer::{Content, lay_out};
use super::sheet::{HEIGHT, Page, WIDTH};
use crate::i18n::Lang;
use crate::model::*;
use crate::number::{Percent, Quantity, UnitPrice};
use crate::store::Store;

/// Left, top, right and bottom of the visible letters, roughly, sorted by the top.
fn boxes(page: &Page) -> Vec<([f32; 4], &str)> {
    let writings = page.writings.iter().map(|w| {
        let size = w.style.size;
        ([w.x, w.y - 0.75 * size, w.x + w.width, w.y + 0.2 * size], w.text.as_str())
    });
    let logo = page.logo.iter().map(|&[x, y, width, height]| ([x, y, x + width, y + height], "logo"));
    let mut boxes: Vec<_> = writings.chain(logo).collect();
    boxes.sort_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]));
    boxes
}

fn assert_tidy(pages: &[Page], context: &str) {
    for (n, page) in pages.iter().enumerate() {
        let boxes = boxes(page);
        for (i, (a, text)) in boxes.iter().enumerate() {
            let context = || format!("{context}, page {}: {text:?} at {a:?}", n + 1);
            assert!(a[0] >= 40.0 && a[1] >= 20.0 && a[2] <= WIDTH - 40.0 && a[3] <= HEIGHT - 20.0, "{}", context());
            // Whatever begins below the box, and all after it, cannot touch it.
            for (b, other) in boxes[i + 1..].iter().take_while(|(b, _)| b[1] < a[3]) {
                let apart = a[2] <= b[0] || b[2] <= a[0];
                assert!(apart, "{} lies on {other:?} at {b:?}", context());
            }
            for line in &page.lines {
                let through = line.y > a[1] && line.y < a[3] && line.from < a[2] && line.to > a[0];
                assert!(!through, "{} is crossed by a line", context());
            }
        }
    }
}

fn words(text: &str, length: usize) -> String {
    text.chars().cycle().take(length).collect()
}

/// Fills everything with the longest that `core` accepts, in words made of `pattern`.
fn crowded(pattern: &str, levels: usize) -> (Store, BoqId) {
    let mut store = Store::open_in_memory().unwrap();
    let block = |lines: usize| vec![words(pattern, 48); lines].join("\n");
    let company = Company {
        name: words(pattern, 100),
        address: block(10),
        contact: block(10),
        footer: words(pattern, 500),
        logo: None,
    };
    store.save_company(&company).unwrap();
    let project = store.create_project(&words(pattern, 60), &words(pattern, 100)).unwrap().id;
    let new = NewBoq { vat_basis_points: 10_000, ..NewBoq::new(words(pattern, 20), words(pattern, 60)) };
    let boq = store.create_boq(project, &new).unwrap().id;
    let mut parent = None;
    for _ in 0..levels {
        let title = words(pattern, 1_000);
        parent = Some(store.add_section(boq, parent, SectionKind::Title, None, &title).unwrap().id);
    }
    for n in 0..30 {
        let new = NewItem {
            short_text: words(pattern, 34 * n),
            long_text: words(&format!("{pattern}\n{pattern}"), 211 * n),
            quantity: Quantity::parse("99999999.999").unwrap(),
            unit: "Psch".into(),
            unit_price: (n % 5 > 0).then(|| UnitPrice::parse("987.654").unwrap()),
            ..NewItem::default()
        };
        let id = store.add_item(parent.unwrap(), &new).unwrap().id;
        let patch = ItemPatch { kind: Some(ItemKind::ALL[n % 4]), ..ItemPatch::default() };
        store.update_item(id, &patch).unwrap();
    }
    let offer = Offer {
        number: words(pattern, 40),
        client: block(10),
        intro: words(pattern, 5_000),
        closing: words(pattern, 5_000),
        ..store.offer(boq, Lang::De).unwrap()
    };
    store.save_offer(boq, &offer).unwrap();
    (store, boq)
}

fn pages(store: &Store, id: BoqId, logo: Option<(u32, u32)>, lang: Lang) -> Vec<Page> {
    let tree = store.boq_tree(id).unwrap();
    let project = store.project(tree.boq.project_id).unwrap();
    let (company, offer) = (store.company().unwrap(), store.offer(id, lang).unwrap());
    let bidder_texts = store.bidder_texts(id).unwrap();
    lay_out(
        &Content {
            tree: &tree,
            bidder_texts: &bidder_texts,
            project: &project,
            company: &company,
            offer: &offer,
            lang,
        },
        logo,
    )
    .unwrap()
    .0
}

fn no_overlap(pattern: &str) {
    for levels in [1, 4] {
        let (store, boq) = crowded(pattern, levels);
        for (logo, lang) in [(None, Lang::De), (Some((4_000, 1)), Lang::En), (Some((1, 4_000)), Lang::De)] {
            let pages = pages(&store, boq, logo, lang);
            assert_tidy(&pages, &format!("{pattern:?}, {levels} levels, {logo:?}"));
        }
    }
}

// Three tests, so that they run side by side.

#[test]
fn nothing_overlaps_with_short_words() {
    no_overlap("Wand ");
}

#[test]
fn nothing_overlaps_with_long_words() {
    no_overlap("Außenwandbekleidungen und Innenwandanstriche, ");
}

#[test]
fn nothing_overlaps_without_any_space() {
    no_overlap("WWWWWWWWWWWWW");
}

/// Positions of every possible height meet the foot of the page. No heading stands there alone,
/// and every line of every text is on some page.
#[test]
fn page_breaks() {
    for lines in 0..60 {
        let mut store = Store::open_in_memory().unwrap();
        store.save_company(&Company { name: "Musterbau".into(), ..Company::default() }).unwrap();
        let project = store.create_project("Musterhaus", "").unwrap().id;
        let boq = store.create_boq(project, &NewBoq::new("LV", "Rohbau")).unwrap().id;
        let filler: Vec<String> = (0..lines).map(|n| format!("Zeile {n}")).collect();
        for title in ["Erster", "Zweiter", "Dritter"] {
            let id = store.add_section(boq, None, SectionKind::Title, None, title).unwrap().id;
            let inner = store.add_section(boq, Some(id), SectionKind::Title, None, "Untertitel").unwrap().id;
            let new = NewItem { short_text: "Wand".into(), long_text: filler.join("\n"), ..NewItem::default() };
            store.add_item(inner, &new).unwrap();
        }
        let pages = pages(&store, boq, None, Lang::De);
        assert_tidy(&pages, &format!("{lines} lines"));
        let all: Vec<&str> = pages.iter().flat_map(|page| &page.writings).map(|w| w.text.as_str()).collect();
        for line in &filler {
            assert_eq!(all.iter().filter(|text| *text == line).count(), 3, "{line}");
        }
        for page in &pages {
            let of = |text: &str| page.writings.iter().filter(|w| w.text == text).count();
            assert_eq!(of("Untertitel"), of("Wand"), "{lines} lines: a heading without its position");
        }
    }
}

#[test]
fn unknown_characters_and_shortening() {
    let mut fonts = super::sheet::Fonts::new().unwrap();
    assert_eq!(fonts.writable("⌀ 16 mm, \u{202E}40 €\u{200D} ✨\tm²"), "Ø 16 mm, 40 € ? m²");
    let style = super::sheet::Style::plain(10.0);
    let short = fonts.fit("Beton- und Stahlbetonarbeiten im Erdgeschoss", style, 100.0);
    assert!(short.starts_with("Beton- und") && short.ends_with('…') && fonts.width(&short, style) <= 100.0, "{short}");
    assert_eq!(fonts.fit("Beton", style, 100.0), "Beton");
}

#[path = "../../tests/tender/mod.rs"]
mod tender;

#[test]
fn a_clients_lv() {
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&Company { name: "Musterbau".into(), ..Company::default() }).unwrap();
    let read = crate::gaeb::read(tender::TENDER.as_bytes()).unwrap();
    let boq = store.import_tender(None, &read).unwrap().id;
    let items: Vec<_> = store.boq_tree(boq).unwrap().items().iter().map(|node| node.item.id).collect();
    store.fill_in(items[0], 1, "Musterschalung").unwrap();
    let price = ItemPatch { unit_price: Some(Some(UnitPrice::parse("500").unwrap())), ..ItemPatch::default() };
    store.update_item(items[4], &price).unwrap();
    let percent = Percent::parse_in("3.5", Lang::En).unwrap();
    store.update_item(items[5], &ItemPatch { percent: Some(Some(percent)), ..ItemPatch::default() }).unwrap();
    for (long_texts, notes) in [(true, 1), (false, 0)] {
        let offer = store.offer(boq, Lang::De).unwrap();
        store.save_offer(boq, &Offer { long_texts, ..offer }).unwrap();
        let pages = pages(&store, boq, None, Lang::De);
        assert_tidy(&pages, "a client's LV");
        let all: Vec<&str> = pages.iter().flat_map(|page| &page.writings).map(|w| w.text.as_str()).collect();
        let count = |text: &str| all.iter().filter(|written| **written == text).count();
        assert_eq!(count("Vorbemerkungen"), notes);
        assert_eq!(count("Alle Maße sind am Bau zu prüfen."), notes);
        // 3,5 % of 500,00
        assert_eq!((count("Zuschlag auf 500,00 €"), count("3,50"), count("17,50")), (2, 1, 1));
        assert_eq!(count("Bieterangabe 1, Fabrikat der Schalung: Musterschalung"), 1);
        assert_eq!((count("Vergabenummer"), count("M-2027-04"), count("Stadt Musterstadt")), (1, 1, 1));
        assert_eq!(count("Alternative zu Position 01.01.0010, nicht in der Summe enthalten"), 1);
    }
}
