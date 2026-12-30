//! Checks an LV before it goes out. Person and assistant see the same findings.

use std::collections::{HashMap, HashSet};

use crate::error::Result;
use crate::i18n::{Lang, Text};
use crate::model::{BoqId, BoqTree, ItemId, ItemKind, ItemNode, SectionNode};
use crate::number::{Quantity, UnitPrice};
use crate::placeholder;
use crate::store::Store;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Hint,
    Warning,
    /// The LV cannot go out like this.
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    EmptyBoq,
    EmptySection,
    ShortTextMissing,
    LongTextMissing,
    UnitMissing,
    QuantityMissing,
    PriceMissing,
    PriceZero,
    PlaceholderOpen,
    CatalogPriceChanged,
    BaseMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub code: Code,
    /// The title or position concerned; empty for the LV as a whole.
    pub oz: String,
    pub item_id: Option<ItemId>,
    /// What exactly, where the code alone does not say it: a placeholder, a price.
    pub detail: Option<Detail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Placeholder(String),
    Price(UnitPrice),
}

impl Code {
    /// Stable name for assistants.
    pub const fn id(self) -> &'static str {
        match self {
            Self::EmptyBoq => "empty_boq",
            Self::EmptySection => "empty_section",
            Self::ShortTextMissing => "short_text_missing",
            Self::LongTextMissing => "long_text_missing",
            Self::UnitMissing => "unit_missing",
            Self::QuantityMissing => "quantity_missing",
            Self::PriceMissing => "price_missing",
            Self::PriceZero => "price_zero",
            Self::PlaceholderOpen => "placeholder_open",
            Self::CatalogPriceChanged => "catalog_price_changed",
            Self::BaseMissing => "base_missing",
        }
    }

    pub const fn severity(self) -> Severity {
        match self {
            Self::EmptyBoq | Self::ShortTextMissing | Self::UnitMissing | Self::PlaceholderOpen => Severity::Error,
            Self::EmptySection | Self::QuantityMissing | Self::PriceMissing | Self::PriceZero | Self::BaseMissing => {
                Severity::Warning
            }
            Self::LongTextMissing | Self::CatalogPriceChanged => Severity::Hint,
        }
    }

    const fn text(self) -> Text {
        match self {
            Self::EmptyBoq => Text::new("Das LV enthält keine Positionen", "the LV has no positions"),
            Self::EmptySection => Text::new("Der Titel ist leer", "the title is empty"),
            Self::ShortTextMissing => Text::new("Der Kurztext fehlt", "the short text is missing"),
            Self::LongTextMissing => Text::new("Der Langtext fehlt", "the long text is missing"),
            Self::UnitMissing => Text::new("Die Einheit fehlt", "the unit is missing"),
            Self::QuantityMissing => Text::new("Die Menge ist 0", "the quantity is 0"),
            Self::PriceMissing => Text::new("Der Einheitspreis fehlt", "the unit price is missing"),
            Self::PriceZero => Text::new("Der Einheitspreis ist 0", "the unit price is 0"),
            Self::PlaceholderOpen => Text::new("Platzhalter nicht ausgefüllt", "placeholder not filled in"),
            Self::BaseMissing => Text::new(
                "Die Position, zu der sie eine Alternative ist, fehlt",
                "the position it could replace is missing",
            ),
            Self::CatalogPriceChanged => {
                Text::new("Der Katalogpreis hat sich geändert, er beträgt jetzt", "the catalogue price is now")
            }
        }
    }
}

impl Finding {
    pub fn message(&self, lang: Lang) -> String {
        let text = self.code.text().get(lang);
        match (&self.detail, lang) {
            (None, _) => text.to_owned(),
            (Some(Detail::Placeholder(name)), _) => format!("{text}: {{{name}}}"),
            (Some(Detail::Price(price)), Lang::De) => format!("{text} {} €", price.to_de()),
            (Some(Detail::Price(price)), Lang::En) => format!("{text} {price} EUR"),
        }
    }
}

impl Store {
    /// All findings, in the order of the LV.
    pub fn check_boq(&self, id: BoqId) -> Result<Vec<Finding>> {
        Ok(check(&self.boq_tree(id)?, &self.outdated_catalog_prices(id)?))
    }
}

fn check(tree: &BoqTree, new_prices: &HashMap<ItemId, UnitPrice>) -> Vec<Finding> {
    let mut findings = Vec::new();
    if tree.items().is_empty() {
        findings.push(Finding { code: Code::EmptyBoq, oz: String::new(), item_id: None, detail: None });
    }
    for section in &tree.sections {
        check_section(section, new_prices, &mut findings);
    }
    let bases: HashSet<u16> = tree
        .items()
        .iter()
        .filter_map(|node| node.item.alternatives.filter(|a| a.serial == 0))
        .map(|a| a.group)
        .collect();
    for node in tree.items() {
        if node.item.kind == ItemKind::Alternative && node.item.alternatives.is_none_or(|a| !bases.contains(&a.group)) {
            findings.push(Finding {
                code: Code::BaseMissing,
                oz: node.oz.clone(),
                item_id: Some(node.item.id),
                detail: None,
            });
        }
    }
    findings
}

fn check_section(node: &SectionNode, new_prices: &HashMap<ItemId, UnitPrice>, findings: &mut Vec<Finding>) {
    if node.items.is_empty() && node.children.is_empty() {
        findings.push(Finding { code: Code::EmptySection, oz: node.oz.clone(), item_id: None, detail: None });
    }
    for name in placeholder::names(&node.section.title) {
        let detail = Some(Detail::Placeholder(name));
        findings.push(Finding { code: Code::PlaceholderOpen, oz: node.oz.clone(), item_id: None, detail });
    }
    for item in &node.items {
        check_item(item, new_prices, findings);
    }
    for child in &node.children {
        check_section(child, new_prices, findings);
    }
}

fn check_item(node: &ItemNode, new_prices: &HashMap<ItemId, UnitPrice>, findings: &mut Vec<Finding>) {
    let item = &node.item;
    let mut report = |code, detail| {
        findings.push(Finding { code, oz: node.oz.clone(), item_id: Some(item.id), detail });
    };
    if item.short_text.is_empty() {
        report(Code::ShortTextMissing, None);
    }
    if item.long_text.is_empty() {
        report(Code::LongTextMissing, None);
    }
    for name in placeholder::names(&format!("{}\n{}", item.short_text, item.long_text)) {
        report(Code::PlaceholderOpen, Some(Detail::Placeholder(name)));
    }
    if item.unit.is_empty() {
        report(Code::UnitMissing, None);
    }
    if item.quantity == Quantity::ZERO {
        report(Code::QuantityMissing, None);
    }
    match item.unit_price {
        None => report(Code::PriceMissing, None),
        Some(UnitPrice::ZERO) => report(Code::PriceZero, None),
        Some(price) => {
            if let Some(&today) = new_prices.get(&item.id).filter(|&&today| today != price) {
                report(Code::CatalogPriceChanged, Some(Detail::Price(today)));
            }
        }
    }
}
