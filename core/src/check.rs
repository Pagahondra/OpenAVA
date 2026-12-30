//! Checks an LV before it goes out. Person and assistant see the same findings.

use std::collections::{HashMap, HashSet};

use crate::error::Result;
use crate::gaeb::{Notice, NoticeCode};
use crate::i18n::{Lang, Text};
use crate::model::{BidderText, BoqId, ItemId, ItemKind, ItemNode, SectionNode};
use crate::number::{Percent, Quantity, UnitPrice};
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
    SurchargeMissing,
    SurchargeZero,
    PlaceholderOpen,
    CatalogPriceChanged,
    BaseMissing,
    QuantityOpen,
    BidderTextMissing,
    /// What a client's file contains but OpenAVA shows differently or not at all.
    Tender(NoticeCode),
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
    /// Something the message ends with.
    Text(String),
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
            Self::SurchargeMissing => "surcharge_missing",
            Self::SurchargeZero => "surcharge_zero",
            Self::PlaceholderOpen => "placeholder_open",
            Self::CatalogPriceChanged => "catalog_price_changed",
            Self::BaseMissing => "base_missing",
            Self::QuantityOpen => "quantity_open",
            Self::BidderTextMissing => "bidder_text_missing",
            Self::Tender(code) => code.id(),
        }
    }

    pub const fn severity(self) -> Severity {
        match self {
            Self::EmptyBoq | Self::ShortTextMissing | Self::UnitMissing | Self::PlaceholderOpen => Severity::Error,
            Self::EmptySection
            | Self::QuantityMissing
            | Self::PriceMissing
            | Self::PriceZero
            | Self::SurchargeMissing
            | Self::SurchargeZero
            | Self::BaseMissing => Severity::Warning,
            // The offer would be incomplete and might be excluded.
            Self::QuantityOpen | Self::BidderTextMissing => Severity::Error,
            Self::Tender(code) if code.is_warning() => Severity::Warning,
            Self::LongTextMissing | Self::CatalogPriceChanged | Self::Tender(_) => Severity::Hint,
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
            Self::SurchargeMissing => Text::new("Der Zuschlag in Prozent fehlt", "the surcharge in percent is missing"),
            Self::SurchargeZero => Text::new("Der Zuschlag ist 0 %", "the surcharge is 0 %"),
            Self::PlaceholderOpen => Text::new("Platzhalter nicht ausgefüllt", "placeholder not filled in"),
            Self::BaseMissing => Text::new(
                "Die Position, zu der sie eine Alternative ist, fehlt",
                "the position it could replace is missing",
            ),
            Self::QuantityOpen => {
                Text::new("Die Menge ist vom Bieter anzugeben", "the bidder has to name the quantity")
            }
            Self::BidderTextMissing => Text::new("Eine Bieterangabe fehlt", "a gap for the bidder is not filled in"),
            Self::Tender(code) => code.text(),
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
            (Some(Detail::Text(detail)), _) => format!("{text}: {detail}"),
            (Some(Detail::Price(price)), Lang::De) => format!("{text} {} €", price.to_de()),
            (Some(Detail::Price(price)), Lang::En) => format!("{text} {price} EUR"),
        }
    }
}

impl Store {
    /// All findings: first about the LV as a whole, then in its order.
    pub fn check_boq(&self, id: BoqId) -> Result<Vec<Finding>> {
        let tree = self.boq_tree(id)?;
        let new_prices = self.outdated_catalog_prices(id)?;
        let gaps = self.bidder_texts(id)?;
        let notices = self.tender_notices(id)?;
        let items = tree.items();
        let bases = items.iter().filter_map(|node| node.item.alternatives.filter(|a| a.serial == 0)).map(|a| a.group);
        let mut check =
            Check { locked: tree.boq.tender.is_some(), new_prices, gaps, bases: bases.collect(), findings: Vec::new() };
        if items.is_empty() {
            check.report(Code::EmptyBoq, "", None, None);
        }
        let by_oz: HashMap<&str, ItemId> = items.iter().map(|node| (node.oz.as_str(), node.item.id)).collect();
        for Notice { code, oz, detail } in notices {
            let detail = Some(detail).filter(|detail| !detail.is_empty()).map(Detail::Text);
            check.report(Code::Tender(code), &oz, by_oz.get(oz.as_str()).copied(), detail);
        }
        tree.sections.iter().for_each(|section| check.section(section));
        Ok(check.findings)
    }
}

struct Check {
    /// The texts are a client's, so what is wrong with them is not reported to the bidder.
    locked: bool,
    new_prices: HashMap<ItemId, UnitPrice>,
    gaps: HashMap<ItemId, Vec<BidderText>>,
    /// The groups of alternatives that have a position to replace.
    bases: HashSet<u16>,
    findings: Vec<Finding>,
}

impl Check {
    fn report(&mut self, code: Code, oz: &str, item_id: Option<ItemId>, detail: Option<Detail>) {
        self.findings.push(Finding { code, oz: oz.to_owned(), item_id, detail });
    }

    fn section(&mut self, node: &SectionNode) {
        if !self.locked {
            if node.items.is_empty() && node.children.is_empty() {
                self.report(Code::EmptySection, &node.oz, None, None);
            }
            for name in placeholder::names(&node.section.title) {
                self.report(Code::PlaceholderOpen, &node.oz, None, Some(Detail::Placeholder(name)));
            }
        }
        node.items.iter().for_each(|item| self.item(item));
        node.children.iter().for_each(|child| self.section(child));
    }

    fn item(&mut self, node: &ItemNode) {
        let item = &node.item;
        let mut found = Vec::new();
        if !self.locked {
            if item.short_text.is_empty() {
                found.push((Code::ShortTextMissing, None));
            }
            if item.long_text.is_empty() {
                found.push((Code::LongTextMissing, None));
            }
            for name in placeholder::names(&format!("{}\n{}", item.short_text, item.long_text)) {
                found.push((Code::PlaceholderOpen, Some(Detail::Placeholder(name))));
            }
            if item.unit.is_empty() {
                found.push((Code::UnitMissing, None));
            }
            if item.kind == ItemKind::Alternative && item.alternatives.is_none_or(|a| !self.bases.contains(&a.group)) {
                found.push((Code::BaseMissing, None));
            }
        }
        if item.quantity == Quantity::ZERO && item.surcharge.is_none() {
            found.push((if item.quantity_open { Code::QuantityOpen } else { Code::QuantityMissing }, None));
        }
        match item.unit_price {
            _ if item.surcharge.is_some_and(|s| s.percent.is_none()) => found.push((Code::SurchargeMissing, None)),
            _ if item.surcharge.is_some_and(|s| s.percent == Some(Percent::ZERO)) => {
                found.push((Code::SurchargeZero, None));
            }
            None if item.surcharge.is_some() => {}
            None => found.push((Code::PriceMissing, None)),
            Some(UnitPrice::ZERO) => found.push((Code::PriceZero, None)),
            Some(price) => {
                if let Some(&today) = self.new_prices.get(&item.id).filter(|&&today| today != price) {
                    found.push((Code::CatalogPriceChanged, Some(Detail::Price(today))));
                }
            }
        }
        for gap in self.gaps.get(&item.id).into_iter().flatten().filter(|gap| gap.value.is_empty()) {
            let caption = if gap.caption.is_empty() { gap.mark.to_string() } else { gap.caption.clone() };
            found.push((Code::BidderTextMissing, Some(Detail::Text(caption))));
        }
        for (code, detail) in found {
            self.report(code, &node.oz, Some(item.id), detail);
        }
    }
}
