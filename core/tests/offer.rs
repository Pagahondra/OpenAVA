//! Company, offer data and the PDF, read back with a program that is not ours. All data is invented.
//!
//! Reading back needs `pdftotext` (poppler) and, for the file's structure, `qpdf`. Without them these
//! checks are left out; the Linux runner has both and sets `OPENAVA_PDF_TOOLS`, so there they must run.
//! `OPENAVA_PICTURES=<folder>` also stores the PDFs, for looking at them.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::Command;

use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::pdf::offer_pdf;
use openava_core::{Error, Field, Problem, Quantity, Store, UnitPrice};

/// A white picture of one pixel.
#[rustfmt::skip]
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
    0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
    0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0xFF, 0x7F, 0x00, 0x09, 0xFB, 0x03, 0xFD,
    0x2A, 0x86, 0xE3, 0x8A, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn company() -> Company {
    Company {
        name: "Musterbau GmbH".into(),
        address: "Beispielweg 1\n12345 Musterstadt".into(),
        contact: "Telefon 01234 567890\nwww.example.com".into(),
        footer: "Musterbau GmbH · Sitz Musterstadt · Geschäftsführung: Erika Mustermann\nSteuernummer 00/000/00000 · Musterbank"
            .into(),
        logo: None,
    }
}

fn add(store: &mut Store, title: SectionId, short: &str, long: &str, amount: &str, unit: &str, price: Option<&str>) {
    let new = NewItem {
        short_text: short.into(),
        long_text: long.into(),
        quantity: Quantity::parse_de(amount).unwrap(),
        unit: unit.into(),
        unit_price: price.map(|p| UnitPrice::parse_de(p).unwrap()),
        ..NewItem::default()
    };
    store.add_item(title, &new).unwrap();
}

/// Titles 01 and 02 with 02.01 and 02.02; long enough for several pages.
fn example() -> (Store, BoqId) {
    let mut store = Store::open_in_memory().unwrap();
    store.save_company(&Company { logo: Some(PNG.to_vec()), ..company() }).unwrap();
    let project = store.create_project("Musterhaus am Beispielweg", "Neubau eines Einfamilienhauses").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Rohbauarbeiten")).unwrap().id;
    let mut title = |parent, name: &str| store.add_section(boq, parent, SectionKind::Title, None, name).unwrap().id;
    let earth = title(None, "Erdarbeiten");
    let concrete = title(None, "Beton- und Stahlbetonarbeiten");
    let foundation = title(Some(concrete), "Gründung");
    let walls = title(Some(concrete), "Wände");
    let s = &mut store;
    let long = "Oberboden profilgerecht abtragen, laden und auf der Baustelle seitlich lagern. \
        Abgerechnet wird nach Abtragsprofilen.\nAbtragsdicke 20 cm.\nFörderweg bis 50 m.";
    add(s, earth, "Oberboden abtragen, 20 cm", long, "62,5", "m³", Some("11,80")); // 737,50
    add(s, earth, "Baugrubenaushub", "Boden lösen, laden und abfahren.", "418", "m³", Some("18,45")); // 7.712,10
    add(s, foundation, "Fundamentbeton C25/30", "Streifenfundamente aus Ortbeton.", "24,75", "m³", Some("214")); // 5.296,50
    add(s, foundation, "Bewehrungsstab ⌀ 16", "", "1,86", "t", Some("1.980")); // 3.682,80
    let long = "Wand aus Ortbeton, beidseitig geschalt, Oberfläche glatt und ohne Versatz an den Stößen. ".repeat(18);
    for thickness in ["20", "24", "25", "30"] {
        let short = format!("Stahlbetonwand C25/30 mit hohem Wassereindringwiderstand, Dicke {thickness} cm");
        add(s, walls, &short, &long, "186,4", "m²", Some("118,70")); // 22.125,68 each, 88.502,72
    }
    add(s, walls, "Nachlass auf die Wände", "", "1", "psch", Some("-502,72"));
    let offer = Offer {
        number: "2026-017".into(),
        date: "2026-12-30".into(),
        valid_until: Some("2027-01-31".into()),
        client: "Bauherrengemeinschaft Beispiel\nz. H. Max Mustermann\nMusterallee 12\n54321 Beispielhausen".into(),
        ..store.offer(boq, Lang::De).unwrap()
    };
    store.save_offer(boq, &offer).unwrap();
    (store, boq)
}

fn keep(name: &str, pdf: &[u8]) -> PathBuf {
    let folder = std::env::var_os("OPENAVA_PICTURES").map_or_else(std::env::temp_dir, PathBuf::from);
    let path = folder.join(format!("openava-{}-{name}.pdf", std::process::id()));
    std::fs::write(&path, pdf).unwrap();
    path
}

/// What the program prints, or nothing if it is not installed.
fn ask(program: &str, options: &[&str], name: &str, pdf: &[u8]) -> Option<String> {
    // Git for Windows brings an old pdftotext of another make.
    if cfg!(windows) {
        return None;
    }
    let path = keep(name, pdf);
    let result = Command::new(program).args(options).arg(&path).args((program == "pdftotext").then_some("-")).output();
    if std::env::var_os("OPENAVA_PICTURES").is_none() {
        std::fs::remove_file(path).unwrap();
    }
    match result {
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            assert!(output.status.success(), "{program}: {text}{}", String::from_utf8_lossy(&output.stderr));
            Some(text)
        }
        Err(e) => {
            assert!(std::env::var_os("OPENAVA_PDF_TOOLS").is_none(), "{program}: {e}");
            println!("{program} is not installed, check left out");
            None
        }
    }
}

/// The text with single spaces, page by page.
fn pages(name: &str, pdf: &[u8]) -> Option<Vec<String>> {
    let text = ask("pdftotext", &["-layout"], name, pdf)?;
    let squeeze = |page: &str| page.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(text.trim_end_matches('\u{C}').split('\u{C}').map(squeeze).collect())
}

#[test]
fn an_offer_says_everything_it_has_to() {
    let (store, boq) = example();
    let pdf = offer_pdf(&store, boq, Lang::De).unwrap();
    ask("qpdf", &["--check"], "structure", &pdf);
    let Some(pages) = pages("offer", &pdf) else { return };
    assert_eq!(pages.len(), 3);
    for text in [
        "Musterbau GmbH · Beispielweg 1 · 12345 Musterstadt",
        "Bauherrengemeinschaft Beispiel",
        "Angebotsnummer 2026-017",
        "Datum 30.12.2026",
        "Gültig bis 31.01.2027",
        "Angebot 2026-017",
        "Musterhaus am Beispielweg – Neubau eines Einfamilienhauses",
        "LV 01 – Rohbauarbeiten",
        "vielen Dank für Ihre Anfrage",
        "01.0010 Oberboden abtragen, 20 cm 62,500 m³ 11,80 737,50",
        "Abtragsdicke 20 cm.",
        "Summe Titel 01 Erdarbeiten 8.449,60",
        "02.01.0020 Bewehrungsstab Ø 16 1,860 t 1.980,00 3.682,80",
    ] {
        assert!(pages[0].contains(text), "{text:?} is missing in: {}", pages[0]);
    }
    let last = pages.last().unwrap();
    // 8.449,60 + 5.296,50 + 3.682,80 + 88.502,72 - 502,72 = 105.428,90; 19 % of it are 20.031,491
    for text in [
        "Titel 01 Erdarbeiten 8.449,60",
        "Titel 02 Beton- und Stahlbetonarbeiten 96.979,30",
        "Angebotssumme netto 105.428,90 €",
        "Umsatzsteuer 19 % 20.031,49 €",
        "Angebotssumme brutto 125.460,39 €",
        "Mit freundlichen Grüßen",
    ] {
        assert!(last.contains(text), "{text:?} is missing in: {last}");
    }
    for (n, page) in pages.iter().enumerate() {
        assert!(page.contains(&format!("Seite {} von 3", n + 1)) && page.contains("Steuernummer 00/000/00000"));
        assert_eq!(page.contains("Musterbau GmbH Angebot 2026-017 vom 30.12.2026"), n > 0);
    }
}

#[test]
fn what_is_left_out_on_purpose() {
    let (mut store, boq) = example();
    let offer = Offer { long_texts: false, valid_until: None, ..store.offer(boq, Lang::De).unwrap() };
    store.save_offer(boq, &offer).unwrap();
    store.update_boq(boq, "LV 01", "Rohbauarbeiten", 0).unwrap();
    let title = store.boq_tree(boq).unwrap().sections[0].section.id;
    add(&mut store, title, "Ohne Preis", "", "3", "St", None);
    let Some(pages) = pages("short", &offer_pdf(&store, boq, Lang::De).unwrap()) else { return };
    let text = pages.join(" ");
    for missing in ["Abtragsdicke", "Gültig bis", "Umsatzsteuer", "brutto"] {
        assert!(!text.contains(missing), "{missing}");
    }
    assert!(text.contains("01.0030 Ohne Preis 3,000 St – –"), "{text}");
    assert!(text.contains("Angebotssumme netto 105.428,90 €"));
    assert!(text.contains("1 Position ohne Preis ist nicht enthalten."));
}

#[test]
fn what_does_not_count_is_in_brackets() {
    let (mut store, boq) = example();
    let items: Vec<ItemId> = store.boq_tree(boq).unwrap().items().iter().map(|node| node.item.id).collect();
    for (item, kind) in [(1, ItemKind::Alternative), (3, ItemKind::Optional), (4, ItemKind::OptionalCounted)] {
        store.update_item(items[item], &ItemPatch { kind: Some(kind), ..ItemPatch::default() }).unwrap();
    }
    let Some(pages) = pages("kinds", &offer_pdf(&store, boq, Lang::De).unwrap()) else { return };
    let text = pages.join(" ");
    for expected in [
        "01.0020 Baugrubenaushub 418,000 m³ 18,45 (7.712,10) Alternative zu Position 01.0010, nicht in der Summe enthalten",
        "1.980,00 (3.682,80) Bedarfsposition, nicht in der Summe enthalten",
        "Bedarfsposition, in der Summe enthalten",
        // 105.428,90 - 7.712,10 - 3.682,80
        "Angebotssumme netto 94.034,00 €",
    ] {
        assert!(text.contains(expected), "{expected:?} is missing in: {text}");
    }
}

#[test]
fn the_same_offer_gives_the_same_file() {
    let (store, boq) = example();
    let pdf = offer_pdf(&store, boq, Lang::De).unwrap();
    assert_eq!(pdf, offer_pdf(&store, boq, Lang::De).unwrap());
    assert_ne!(pdf, offer_pdf(&store, boq, Lang::En).unwrap());
}

#[test]
fn an_offer_needs_a_sender() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Musterhaus", "").unwrap().id;
    let boq = store.create_boq(project, &NewBoq::new("LV 01", "Rohbau")).unwrap().id;
    assert_eq!(store.company().unwrap(), Company::default());
    assert!(matches!(offer_pdf(&store, boq, Lang::De), Err(Error::CompanyMissing)));
    assert!(store.save_company(&Company { name: " ".into(), ..company() }).is_err());
    store.save_company(&company()).unwrap();
    // Even an empty LV gives a file.
    assert!(offer_pdf(&store, boq, Lang::De).unwrap().starts_with(b"%PDF-"));
    assert!(matches!(offer_pdf(&store, BoqId(99), Lang::De), Err(Error::NotFound(_))));
}

#[test]
fn company_and_logo() {
    let mut store = Store::open_in_memory().unwrap();
    let with = |logo: &[u8]| Company { logo: Some(logo.to_vec()), ..company() };
    let saved = store.save_company(&with(PNG)).unwrap();
    assert_eq!(store.company().unwrap(), saved);

    let mut huge = PNG.to_vec();
    huge[16..24].copy_from_slice(&[0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF]);
    let refused: [&[u8]; 6] = [b"", b"GIF89a", b"\x89PNG", b"\xFF\xD8\xFF", &PNG[..50], &huge];
    for logo in refused {
        let result = store.save_company(&with(logo));
        assert!(matches!(result, Err(Error::Invalid(Field::Logo, Problem::NotAPicture))), "{logo:?}: {result:?}");
    }
    let lines = Company { address: "Zeile\n".repeat(11), ..company() };
    assert!(matches!(store.save_company(&lines), Err(Error::Invalid(Field::Address, Problem::TooManyLines(10)))));
    assert_eq!(store.company().unwrap(), saved, "a refused change leaves everything as it was");
}

#[test]
fn suggestions_come_from_earlier_offers() {
    let mut store = Store::open_in_memory().unwrap();
    let mut boqs = Vec::new();
    for name in ["Musterhaus", "Lagerhalle"] {
        let project = store.create_project(name, "").unwrap().id;
        for lv in ["LV 01", "LV 02"] {
            boqs.push(store.create_boq(project, &NewBoq::new(lv, "Rohbau")).unwrap().id);
        }
    }
    let first = store.offer(boqs[0], Lang::De).unwrap();
    assert_eq!(first.number, format!("{}-001", &first.date[..4]));
    assert!(first.client.is_empty() && first.intro.contains("Damen und Herren") && first.long_texts);

    let offer = Offer { client: "Max Mustermann".into(), intro: "Hallo".into(), long_texts: false, ..first };
    store.save_offer(boqs[0], &offer).unwrap();
    assert_eq!(store.offer(boqs[0], Lang::De).unwrap(), offer);

    let same_project = store.offer(boqs[1], Lang::De).unwrap();
    assert_eq!(same_project.number, format!("{}-002", &offer.date[..4]));
    assert_eq!((same_project.client.as_str(), same_project.intro.as_str()), ("Max Mustermann", "Hallo"));
    let other_project = store.offer(boqs[2], Lang::De).unwrap();
    assert_eq!((other_project.client.as_str(), other_project.intro.as_str()), ("", "Hallo"));
    assert!(store.offer(BoqId(99), Lang::De).is_err());

    store.delete_boq(boqs[0]).unwrap();
    assert!(store.offer(boqs[1], Lang::De).unwrap().client.is_empty());
}

#[test]
fn dates_of_an_offer() {
    let (mut store, boq) = example();
    let good = store.offer(boq, Lang::De).unwrap();
    let mut save = |date: &str, until: Option<&str>| {
        let offer = Offer { date: date.into(), valid_until: until.map(str::to_owned), ..good.clone() };
        store.save_offer(boq, &offer).map(|_| ())
    };
    save("2026-12-30", Some("2026-12-30")).unwrap();
    assert!(matches!(save("2026-02-30", None), Err(Error::Invalid(Field::Date, Problem::NotADate))));
    assert!(matches!(save("2026-12-30", Some("bald")), Err(Error::Invalid(Field::ValidUntil, Problem::NotADate))));
    let before = save("2026-12-30", Some("2026-12-29"));
    assert!(matches!(before, Err(Error::Invalid(Field::ValidUntil, Problem::BeforeOfferDate))));
}
