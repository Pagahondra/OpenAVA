//! Builds a small invented LV from the catalogue and prints it with its checks:
//! `cargo run -p openava-core --example demo`

use std::collections::HashMap;

use openava_core::i18n::Lang;
use openava_core::model::*;
use openava_core::{Quantity, Result, Store, UnitPrice};

fn main() -> Result<()> {
    let mut store = Store::open_in_memory()?;

    let mut add = |short_text: &str, long_text: &str, unit: &str, price: &str| -> Result<CatalogEntryId> {
        let text = CatalogText {
            short_text: short_text.to_owned(),
            long_text: long_text.to_owned(),
            unit: unit.to_owned(),
            trade: "Estrich".to_owned(),
            cost_group: None,
        };
        let price = NewCatalogPrice {
            price: UnitPrice::parse_de(price)?,
            valid_from: None,
            source: PriceSource::Calculation,
            note: String::new(),
        };
        Ok(store.add_catalog_entry(&text, Some(&price))?.id)
    };
    let insulation = add("Trittschalldämmung {Dicke} mm", "Dämmung einlagig verlegen, {Dicke} mm.", "m²", "8,90")?;
    let screed = add("Zementestrich {Dicke} mm", "Estrich {Dicke} mm, Güte {Güte}.", "m²", "21,50")?;

    let project = store.create_project("Musterhaus", "Erfundenes Beispiel")?;
    let boq = store.create_boq(project.id, &NewBoq::new("LV 01", "Estricharbeiten"))?;
    let title = store.add_section(boq.id, None, SectionKind::Title, None, "Erdgeschoss")?;
    let thickness = |mm: &str| HashMap::from([("Dicke".to_owned(), mm.to_owned())]);
    store.insert_from_catalog(title.id, insulation, Quantity::parse_de("84,25")?, &thickness("30"))?;
    store.insert_from_catalog(title.id, screed, Quantity::parse_de("84,25")?, &thickness("65"))?;

    let tree = store.boq_tree(boq.id)?;
    println!("{} · {} · {}\n", project.name, boq.name, boq.title);
    for section in &tree.sections {
        println!("{:<10} {}", section.oz, section.section.title);
        section.for_each_item(&mut |node| {
            let item = &node.item;
            println!(
                "{:<10} {:<32} {:>10} {:<4} {:>10} {:>12}",
                node.oz,
                item.short_text,
                item.quantity.to_de(),
                item.unit,
                item.unit_price.map(UnitPrice::to_de).unwrap_or_default(),
                item.total().map(|t| t.to_de()).unwrap_or_default(),
            );
        });
    }
    println!("\n{:<70} {:>12}", "Summe netto", tree.sums().net.to_de());
    println!("{:<70} {:>12}", "zzgl. Umsatzsteuer 19 %", tree.vat().to_de());
    println!("{:<70} {:>12}\n", "Summe brutto", tree.gross().to_de());
    for finding in store.check_boq(boq.id)? {
        println!("Prüfung {}: {}", finding.oz, finding.message(Lang::De));
    }
    Ok(())
}
