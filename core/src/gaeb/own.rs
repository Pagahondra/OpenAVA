//! An LV of one's own as X83, for asking others for their prices. It carries none itself.

use super::write::address;
use super::xml::Xml;
use crate::error::Result;
use crate::i18n::Lang;
use crate::model::{BoqTree, Company, ItemKind, ItemNode, Project, SectionKind, SectionNode};
use crate::number::format_percent;

pub struct Content<'a> {
    pub project: &'a Project,
    pub tree: &'a BoqTree,
    pub company: &'a Company,
    pub today: &'a str,
}

/// How the file calls the catalogue of cost groups.
const COST_GROUPS: &str = "DIN276";

pub fn tender(content: &Content<'_>) -> Result<Vec<u8>> {
    let Content { project, tree, company, today } = content;
    let mut writer = Writer { xml: Xml::default(), vat: format_percent(tree.boq.vat_basis_points, Lang::En) };
    let xml = &mut writer.xml;
    xml.head("83", ("3.3", "2021-05"), today);

    xml.open("PrjInfo", &[]);
    xml.leaf("NamePrj", &project.name);
    if !project.description.is_empty() {
        xml.leaf("LblPrj", &project.description);
    }
    xml.close("PrjInfo");

    xml.open("Award", &[]);
    xml.leaf("DP", "83");
    xml.open("AwardInfo", &[]);
    xml.leaf("Cur", "EUR");
    xml.close("AwardInfo");
    // Whoever asks for the prices. An LV can be written before the own company is entered.
    if !company.name.is_empty() {
        xml.open("OWN", &[]);
        address(xml, company)?;
        xml.close("OWN");
    }
    xml.open("BoQ", &[("ID", &format!("B{}", tree.boq.id.0))]);
    writer.info(tree);
    writer.body(&tree.sections, &[]);
    for name in ["BoQ", "Award", "GAEB"] {
        writer.xml.close(name);
    }
    Ok(writer.xml.text.into_bytes())
}

struct Writer {
    xml: Xml,
    vat: String,
}

impl Writer {
    fn info(&mut self, tree: &BoqTree) {
        let items = tree.items();
        self.xml.open("BoQInfo", &[]);
        self.xml.leaf("Name", &tree.boq.name);
        self.xml.leaf("LblBoQ", &tree.boq.title);
        let long_texts = items.iter().any(|node| !node.item.long_text.is_empty());
        self.xml.leaf("OutlCompl", if long_texts { "AllTxt" } else { "OutTxt" });

        // One entry per level, the same for the whole LV. Lower levels may stay empty.
        let mut level: Vec<&SectionNode> = tree.sections.iter().collect();
        while let Some(first) = level.first() {
            let kind = if first.section.kind == SectionKind::Lot { "Lot" } else { "BoQLevel" };
            let numbers = level.iter().map(|node| node.section.number.as_str());
            self.level(kind, tree.boq.layout.level_digits, numbers);
            level = level.iter().flat_map(|node| &node.children).collect();
        }
        self.level("Item", tree.boq.layout.item_digits, items.iter().map(|node| node.item.number.as_str()));

        if items.iter().any(|node| node.item.cost_group.is_some()) {
            self.xml.open("Ctlg", &[]);
            self.xml.leaf("CtlgID", COST_GROUPS);
            self.xml.leaf("CtlgType", "cost group DIN 276 2018-12");
            self.xml.leaf("CtlgName", "Kostengruppen nach DIN 276:2018-12");
            self.xml.close("Ctlg");
        }
        self.xml.close("BoQInfo");
    }

    fn level<'a>(&mut self, kind: &str, digits: usize, mut numbers: impl Iterator<Item = &'a str>) {
        let digits_only = numbers.all(|number| number.bytes().all(|b| b.is_ascii_digit()));
        self.xml.open("BoQBkdn", &[]);
        self.xml.leaf("Type", kind);
        self.xml.leaf("Length", &digits.to_string());
        self.xml.leaf("Num", if digits_only { "Yes" } else { "No" });
        self.xml.close("BoQBkdn");
    }

    /// Titles or positions; the store does not allow both in one title, and neither does GAEB.
    fn body(&mut self, sections: &[SectionNode], items: &[ItemNode]) {
        self.xml.open("BoQBody", &[]);
        for node in sections {
            let id = format!("S{}", node.section.id.0);
            self.xml.open("BoQCtgy", &[("ID", &id), ("RNoPart", &node.section.number)]);
            self.xml.lines("LblTx", &node.section.title);
            self.body(&node.children, &node.items);
            self.xml.close("BoQCtgy");
        }
        if !items.is_empty() {
            self.xml.open("Itemlist", &[]);
            items.iter().for_each(|node| self.item(node));
            self.xml.close("Itemlist");
        }
        self.xml.close("BoQBody");
    }

    fn item(&mut self, node: &ItemNode) {
        let item = &node.item;
        self.xml.open("Item", &[("ID", &format!("I{}", item.id.0)), ("RNoPart", &item.number)]);
        if let Some(alternatives) = item.alternatives {
            self.xml.leaf("ALNGroupNo", &alternatives.group.to_string());
            self.xml.leaf("ALNSerNo", &alternatives.serial.to_string());
        }
        match item.kind {
            ItemKind::Optional => self.xml.leaf("Provis", "WithoutTotal"),
            ItemKind::OptionalCounted => self.xml.leaf("Provis", "WithTotal"),
            ItemKind::Normal | ItemKind::Alternative => {}
        }
        self.xml.leaf("Qty", &item.quantity.to_string());
        self.xml.leaf("QU", &item.unit);
        if let Some(group) = item.cost_group {
            self.xml.open("CtlgAssign", &[]);
            self.xml.leaf("CtlgID", COST_GROUPS);
            self.xml.leaf("CtlgCode", &group.code().to_string());
            self.xml.close("CtlgAssign");
        }
        self.xml.leaf("VAT", &self.vat);
        self.description(&item.short_text, &item.long_text);
        self.xml.close("Item");
    }

    fn description(&mut self, short: &str, long: &str) {
        if short.is_empty() && long.is_empty() {
            return;
        }
        self.xml.open("Description", &[]);
        if !long.is_empty() {
            self.xml.open("CompleteText", &[]);
            self.xml.open("DetailTxt", &[]);
            self.xml.lines("Text", long);
            self.xml.close("DetailTxt");
        }
        if !short.is_empty() {
            self.xml.open("OutlineText", &[]);
            self.xml.open("OutlTxt", &[]);
            self.xml.lines("TextOutlTxt", short);
            self.xml.close("OutlTxt");
            self.xml.close("OutlineText");
        }
        if !long.is_empty() {
            self.xml.close("CompleteText");
        }
        self.xml.close("Description");
    }
}
