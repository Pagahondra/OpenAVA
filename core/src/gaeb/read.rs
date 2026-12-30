//! From the XML to a [`Tender`].

use std::collections::{BTreeMap, HashMap, HashSet};

use roxmltree::{Document, Node, ParsingOptions};

use super::text::{LocalName, Plain};
use super::{
    GaebError, MAX_FILE, Notice, NoticeCode, Tender, TenderEntry, TenderItem, TenderSection, TenderSurcharge, decode,
};
use crate::date::format_date;
use crate::error::{Field, Result};
use crate::model::{Alternatives, BidderText, ItemKind, SectionKind, SurchargeOn, TenderInfo};
use crate::number::{Quantity, parse_percent};
use crate::{i18n::Lang, text};

/// A position needs about 40 nodes, so this is enough for 50,000 of them and still fits into memory.
const MAX_NODES: u32 = 2_000_000;
/// Far more than the schema allows; protects against files made to exhaust the stack.
const MAX_DEPTH: u16 = 100;

/// So many positions of a surcharge are named in its text; a longer list helps nobody.
const MAX_NAMES: usize = 200;

/// Read or deliberately left out, because it does not matter for the offer.
const KNOWN_IN_ITEM: &[&str] = &[
    "ALNGroupNo",
    "ALNSerNo",
    "Provis",
    "LumpSumItem",
    "HourIt",
    "KeyIt",
    "UPBkdn",
    "MarkupIt",
    "RefDescr",
    "RefRNo",
    "RefPerfNo",
    "HoldOutType",
    "UseDur",
    "UseDurLblTime",
    "RefBaseItem",
    "QtyTBD",
    "Qty",
    "QtySplit",
    "QU",
    "CtlgAssign",
    "VAT",
    "Description",
    "SumDescr",
    "SubDescr",
    "QtyDeterm",
];
const KNOWN_IN_SURCHARGE: &[&str] = &[
    "ALNGroupNo",
    "ALNSerNo",
    "Provis",
    "HourIt",
    "KeyIt",
    "RefDescr",
    "RefRNo",
    "RefPerfNo",
    "MarkupType",
    "MarkupSubQty",
    "Description",
    "CtlgAssign",
];
const KNOWN_IN_SECTION: &[&str] =
    &["LblTx", "CPVCode", "ALNBGroupNo", "ALNBSerNo", "NotApplBoQ", "CtlgAssign", "BoQBody"];

const KNOWN_IN_AWARD: &[&str] = &["DP", "AwardInfo", "OWN", "Requester", "CnstSite", "NotifSite", "AddText", "BoQ"];

/// What a bidder wants to know about the tender itself.
const DATES: &[(&str, &str)] = &[
    ("BidDate", "Angebotsdatum"),
    ("EvalEnd", "Ende der Zuschlagsfrist"),
    ("CnstStart", "Voraussichtlicher Beginn der Ausführung"),
    ("CnstEnd", "Voraussichtliches Ende der Ausführung"),
    ("WarrEnd", "Ende der Gewährleistung"),
];
const FACTS: &[(&str, &str, &str)] = &[
    ("SubmLoc", "Ort der Abgabe", ""),
    ("AcceptType", "Art der Abnahme", ""),
    ("PerformPcnt", "Ausführungsbürgschaft", " %"),
    ("WarrantPcnt", "Gewährleistungsbürgschaft", " %"),
];

/// The parts of a client's file that everything else is found in.
pub(super) struct File<'a, 'i> {
    pub root: Node<'a, 'i>,
    pub award: Node<'a, 'i>,
    pub boq: Node<'a, 'i>,
    pub body: Node<'a, 'i>,
    pub version: String,
    /// The character encoding had to be guessed.
    guessed: bool,
}

/// Reads the XML of a tender and hands it to `work`.
pub(super) fn open<T>(file: &[u8], work: impl FnOnce(File<'_, '_>) -> Result<T>) -> Result<T> {
    if file.len() > MAX_FILE {
        return Err(GaebError::TooLarge.into());
    }
    let (xml, guessed) = decode::decode(file);
    if !xml.trim_start().starts_with('<') {
        return Err(if is_old_format(&xml) { GaebError::OldFormat } else { GaebError::NotGaeb }.into());
    }
    let options = ParsingOptions { allow_dtd: false, nodes_limit: MAX_NODES, ..ParsingOptions::default() };
    let document = Document::parse_with_options(&xml, options).map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => GaebError::TooLarge,
        e => GaebError::Broken(e.to_string()),
    })?;
    check_depth(&document)?;

    let root = document.root_element();
    if !root.has_tag_name_in("GAEB") {
        return Err(GaebError::NotGaeb.into());
    }
    let award = child(root, "Award").ok_or(GaebError::NoBoq)?;
    let phase = line(award, "DP");
    if !matches!(phase.as_str(), "81" | "82" | "83" | "83Z") {
        return Err(GaebError::NotATender(phase).into());
    }
    let boq = child(award, "BoQ").ok_or(GaebError::NoBoq)?;
    let body = child(boq, "BoQBody").ok_or(GaebError::NoBoq)?;
    let version = child(root, "GAEBInfo").map(|info| line(info, "Version")).unwrap_or_default();
    work(File { root, award, boq, body, version, guessed })
}

pub fn tender(file: &[u8]) -> Result<Tender> {
    open(file, |parts| {
        let mut reader = Reader {
            numbers: numbers(parts.boq),
            notices: Vec::new(),
            ignored: BTreeMap::new(),
            vat: Vec::new(),
            items: HashSet::new(),
            listed: Vec::new(),
        };
        if !matches!(parts.version.as_str(), "3.2" | "3.3") {
            reader.notice(NoticeCode::Version, "", &parts.version);
        }
        if parts.guessed {
            reader.notice(NoticeCode::Encoding, "", "");
        }
        reader.read(&parts, file)
    })
}

/// The predecessors are plain text: 80 columns per line, or keywords in brackets.
fn is_old_format(text: &str) -> bool {
    let first = text.trim_start().lines().next().unwrap_or_default();
    first.starts_with("#begin") || (first.len() >= 74 && first.starts_with("00"))
}

/// Everything after this may call itself for the children of a node.
fn check_depth(document: &Document<'_>) -> Result<()> {
    let mut depths: Vec<u16> = Vec::new();
    for node in document.descendants() {
        let above = node.parent().and_then(|parent| depths.get(parent.id().get_usize())).copied().unwrap_or(0);
        if above >= MAX_DEPTH {
            return Err(GaebError::Broken("nested too deeply".into()).into());
        }
        // The nodes come in the order of their numbers.
        depths.push(above + 1);
    }
    Ok(())
}

struct Reader<'a> {
    /// What the references in the file point to, by ID.
    numbers: HashMap<&'a str, String>,
    notices: Vec<Notice>,
    /// Elements that are not taken over: how often, and where first.
    ignored: BTreeMap<String, (usize, String)>,
    /// The VAT rates of the positions with their OZ.
    vat: Vec<(u32, String)>,
    /// The IDs of the positions that a surcharge can apply to.
    items: HashSet<String>,
    /// The Zuschlagspositionen with the IDs they refer to.
    listed: Vec<(String, Vec<String>)>,
}

/// Where in the LV the reader is.
#[derive(Clone, Copy, Default)]
pub(super) struct Place<'a> {
    /// The OZ of everything above, with a dot at the end.
    prefix: &'a str,
    /// Lots are only on the first level.
    lots: bool,
    /// Within an area that is an alternative to another one.
    alternative: bool,
}

impl Reader<'_> {
    fn read(mut self, parts: &File<'_, '_>, file: &[u8]) -> Result<Tender> {
        let &File { root, award, boq, body, .. } = parts;
        let project = child(root, "PrjInfo");
        let award_info = child(award, "AwardInfo");
        for place in [project, award_info].into_iter().flatten() {
            let currency = line(place, "Cur");
            if !matches!(currency.to_uppercase().as_str(), "" | "EUR" | "EURO" | "€") {
                return Err(GaebError::Currency(currency).into());
            }
        }

        let boq_info = child(boq, "BoQInfo");
        let info = |name: &str| boq_info.map(|info| line(info, name)).unwrap_or_default();
        let lots = boq_info.is_some_and(|info| {
            children(info, "BoQBkdn").next().is_some_and(|level| line(level, "Type").eq_ignore_ascii_case("Lot"))
        });

        // Conditions and the like come before the LV.
        let owner = child(award, "OWN");
        let mut entries = vec![self.about(project, award, award_info)?];
        entries.retain(|entry| !matches!(entry, TenderEntry::Note { text, .. } if text.is_empty()));
        for place in [project, owner, Some(award), Some(root)].into_iter().flatten() {
            for node in children(place, "AddText") {
                let title = child(node, "OutlineAddText").map(|n| self.plain(n, "").line()).unwrap_or_default();
                let text = child(node, "DetailAddText").map(|n| self.plain(n, "").text).unwrap_or_default();
                entries.push(note(title, &text)?);
            }
        }
        let content = self.body(body, Place { prefix: "", lots, alternative: false })?;
        if content.iter().any(|entry| matches!(entry, TenderEntry::Item(_))) {
            let title = first_of([info("LblBoQ"), info("Name")]);
            entries.push(TenderEntry::Section(TenderSection {
                kind: SectionKind::Title,
                number: String::new(),
                title,
                entries: content,
            }));
        } else {
            entries.extend(content);
        }

        for (oz, ids) in std::mem::take(&mut self.listed) {
            if ids.iter().any(|id| !self.items.contains(id)) {
                self.notice(NoticeCode::Surcharge, &oz, "");
            }
        }
        if children(boq, "LotGrp").next().is_some() {
            self.notice(NoticeCode::LotGroups, "", "");
        }
        self.unexpected(award, KNOWN_IN_AWARD, "");
        let asked = boq.descendants().filter(|n| n.has_tag_name_in("UPBkdn") && n.text() == Some("Yes")).count();
        if asked > 0 {
            self.notice(NoticeCode::PriceBreakdown, "", &asked.to_string());
        }
        for (name, (count, oz)) in std::mem::take(&mut self.ignored) {
            let detail = if count > 1 { format!("{name} ({count} ×)") } else { name };
            self.notice(NoticeCode::Ignored, &oz, &detail);
        }
        let vat_basis_points = self.usual_vat();

        let project_name = project.map(|p| line(p, "NamePrj")).unwrap_or_default();
        let project_label = project.map(|p| line(p, "LblPrj")).unwrap_or_default();
        let title = first_of([info("LblBoQ"), info("Name"), "Ausschreibung".into()]);
        Ok(Tender {
            project: cut(&first_of([project_name, project_label.clone(), title.clone()]), 60),
            project_description: cut(&project_label, 100),
            name: cut(&first_of([info("Name"), title.clone()]), 20),
            title: cut(&title, 60),
            info: TenderInfo {
                award_number: cut(&owner.map(|o| line(o, "AwardNo")).unwrap_or_default(), 60),
                client: owner.and_then(|o| child(o, "Address")).map(address).unwrap_or_default(),
                opening: award_info.map(|a| line(a, "OpenDate")).unwrap_or_default().get(..10).map(str::to_owned),
                opening_time: award_info.map(|a| line(a, "OpenTime")).unwrap_or_default().get(..5).map(str::to_owned),
                price_decimals: if project.is_some_and(|p| line(p, "UPFracDig") == "3") { 3 } else { 2 },
            },
            vat_basis_points,
            notices: self.notices,
            entries,
            file: file.to_vec(),
        })
    }

    /// Dates and places of the tender as a text at the beginning of the LV.
    fn about(
        &mut self,
        project: Option<Node<'_, '_>>,
        award: Node<'_, '_>,
        info: Option<Node<'_, '_>>,
    ) -> Result<TenderEntry> {
        let mut lines = Vec::new();
        if let Some(info) = info {
            for &(name, label) in DATES {
                lines.push((label, format_date(&line(info, name), Lang::De)));
            }
            for &(name, label, unit) in FACTS {
                let value = line(info, name);
                lines.push((label, if value.is_empty() { value } else { format!("{value}{unit}") }));
            }
            let duration =
                [line(info, "WarrDur"), line(info, "WarrUnit").replace("Years", "Jahre").replace("Months", "Monate")];
            lines.push(("Dauer der Gewährleistung", duration.join(" ").trim().to_owned()));
        }
        for (name, label) in [("CnstSite", "Ausführungsort"), ("Requester", "Bedarfsträger")] {
            for site in children(award, name) {
                let name = first_of([line(site, "CnstSiteName"), line(site, "RequestName")]);
                let place = child(site, "Address").map(address).unwrap_or_default().replace('\n', ", ");
                lines.push((label, [name, place].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")));
            }
        }
        if let Some(project) = project {
            if child(project, "AlterBidPerm").is_some() {
                lines.push(("Nebenangebote", "zugelassen".into()));
            }
            let description = child(project, "Descrip").map(|n| self.plain(n, "").text).unwrap_or_default();
            lines.push(("Projekt", description.trim().to_owned()));
        }
        let lines = lines.into_iter().filter(|(_, value)| !value.is_empty());
        let text = lines.map(|(label, value)| format!("{label}: {value}")).collect::<Vec<_>>().join("\n");
        note("Angaben zur Vergabe".into(), &text)
    }

    fn body(&mut self, body: Node<'_, '_>, place: Place<'_>) -> Result<Vec<TenderEntry>> {
        let mut entries = Vec::new();
        let mut used = HashSet::new();
        self.collect(body, place, &mut used, &mut entries)?;
        Ok(entries)
    }

    fn collect(
        &mut self,
        node: Node<'_, '_>,
        place: Place<'_>,
        used: &mut HashSet<String>,
        entries: &mut Vec<TenderEntry>,
    ) -> Result<()> {
        for child in node.children().filter(Node::is_element) {
            match child.tag_name().name() {
                "Itemlist" => self.collect(child, place, used, entries)?,
                "BoQCtgy" => entries.push(self.section(child, place, used)?),
                "Item" => entries.push(self.item(child, place, used)?),
                "Remark" => entries.push(self.remark(child, place)?),
                "PerfDescr" => {
                    let title = format!("Ausführungsbeschreibung {} {}", line(child, "PerfNo"), line(child, "PerfLbl"));
                    let mut parts = Vec::new();
                    for description in children(child, "Description") {
                        let (short, long, gaps) = self.description(description, place.prefix)?;
                        self.no_gaps(&gaps, place);
                        parts.push(if long.is_empty() { short } else { long });
                    }
                    entries.push(note(title, &parts.join("\n\n"))?);
                }
                "MarkupItem" => entries.push(self.surcharge(child, place, used)?),
                other => self.ignore(other, place.prefix.trim_end_matches('.')),
            }
        }
        Ok(())
    }

    fn section(&mut self, node: Node<'_, '_>, place: Place<'_>, used: &mut HashSet<String>) -> Result<TenderEntry> {
        let number = number(node, place.prefix)?;
        let oz = format!("{}{number}", place.prefix);
        if !used.insert(number.clone()) {
            return Err(GaebError::NumberTwice(oz).into());
        }
        let title = child(node, "LblTx").map(|n| self.plain(n, &oz).line()).unwrap_or_default();
        let title = text::line(Field::Title, &title, usize::MAX)?;
        if yes(node, "NotApplBoQ") {
            self.notice(NoticeCode::AreaVoid, &oz, "");
            return note(format!("{oz} {title}: entfällt"), "");
        }
        self.unexpected(node, KNOWN_IN_SECTION, &oz);
        let instead = is_alternative_area(node);
        if instead {
            self.notice(NoticeCode::AreaAlternative, &oz, "");
        }
        let below = format!("{oz}.");
        let inside = Place { prefix: &below, lots: false, alternative: place.alternative || instead };
        let entries = child(node, "BoQBody").map_or_else(|| Ok(Vec::new()), |body| self.body(body, inside))?;
        let kind = if place.lots { SectionKind::Lot } else { SectionKind::Title };
        Ok(TenderEntry::Section(TenderSection { kind, number, title, entries }))
    }

    fn remark(&mut self, node: Node<'_, '_>, place: Place<'_>) -> Result<TenderEntry> {
        let (short, long, gaps) = self.described(node, place.prefix.trim_end_matches('.'))?;
        self.no_gaps(&gaps, place);
        note(short, &long)
    }

    /// Only positions have fields for what the bidder adds to the text.
    fn no_gaps(&mut self, gaps: &[BidderText], place: Place<'_>) {
        if !gaps.is_empty() {
            self.ignore("TextComplement", place.prefix.trim_end_matches('.'));
        }
    }

    fn item(&mut self, node: Node<'_, '_>, place: Place<'_>, used: &mut HashSet<String>) -> Result<TenderEntry> {
        let number = number(node, place.prefix)?;
        let oz = format!("{}{number}", place.prefix);
        if !used.insert(number.clone()) {
            return Err(GaebError::NumberTwice(oz).into());
        }
        self.unexpected(node, KNOWN_IN_ITEM, &oz);
        let (short_text, long, bidder_texts) = self.described(node, &oz)?;

        let mut parts = vec![self.reference(node), long];
        for sub in children(node, "SubDescr") {
            parts.push(self.sub_description(sub, &oz)?);
        }
        parts.retain(|part| !part.is_empty());

        if child(node, "HoldOutType").is_some() || child(node, "UseDur").is_some() {
            let duration = format!("{} {}", line(node, "UseDur"), line(node, "UseDurLblTime"));
            self.notice(NoticeCode::HireTime, &oz, duration.trim());
        }
        if let Ok(vat) = parse_percent(&line(node, "VAT"), Lang::En) {
            self.vat.push((vat, oz.clone()));
        }

        let quantity_open = child(node, "QtyTBD").is_some();
        let written = line(node, "Qty");
        let quantity = if quantity_open {
            Quantity::ZERO
        } else if written.is_empty() {
            // „Pauschal“ often comes without a quantity.
            if yes(node, "LumpSumItem") { Quantity::parse("1")? } else { Quantity::ZERO }
        } else {
            quantity(&written, &oz)?
        };
        let full_unit = line(node, "QU");
        let unit = cut(&full_unit, 4);
        if unit != full_unit {
            self.notice(NoticeCode::UnitCut, &oz, &full_unit);
        }

        let (kind, alternatives) = kind(node, place);
        let id = node.attribute("ID").unwrap_or_default().to_owned();
        if !id.is_empty() {
            self.items.insert(id.clone());
        }
        Ok(TenderEntry::Item(Box::new(TenderItem {
            number,
            short_text,
            long_text: text::long_text(&parts.join("\n\n"))?,
            quantity,
            quantity_open,
            unit: text::unit(&unit)?,
            kind,
            alternatives,
            bidder_texts,
            id,
            surcharge: None,
            marked: yes(node, "MarkupIt"),
        })))
    }

    /// A percentage on other positions, which the bidder fills in.
    fn surcharge(&mut self, node: Node<'_, '_>, place: Place<'_>, used: &mut HashSet<String>) -> Result<TenderEntry> {
        let number = number(node, place.prefix)?;
        let oz = format!("{}{number}", place.prefix);
        if !used.insert(number.clone()) {
            return Err(GaebError::NumberTwice(oz).into());
        }
        self.unexpected(node, KNOWN_IN_SURCHARGE, &oz);
        let (short_text, long, bidder_texts) = self.described(node, &oz)?;
        let on = match line(node, "MarkupType").as_str() {
            "IdentAsMark" => SurchargeOn::Marked,
            "AllInCat" => SurchargeOn::Preceding,
            "ListInSubQty" => SurchargeOn::Listed,
            other => return Err(GaebError::Surcharge { oz, text: cut(other, 40) }.into()),
        };
        let mut listed = Vec::new();
        let mut names = Vec::new();
        for part in children(node, "MarkupSubQty").filter(|_| on == SurchargeOn::Listed) {
            let id = child(part, "RefItem").and_then(|n| n.attribute("IDRef")).unwrap_or_default();
            let written = line(part, "SubQty");
            let quantity = if written.is_empty() { None } else { Some(quantity(&written, &oz)?) };
            let name = self.numbers.get(id).map_or("?", String::as_str);
            names.push(match quantity {
                Some(quantity) => format!("- {name}, Menge {}", quantity.to_de()),
                None => format!("- {name}"),
            });
            listed.push((id.to_owned(), quantity));
        }
        if on == SurchargeOn::Listed {
            if listed.is_empty() {
                self.notice(NoticeCode::Surcharge, &oz, "");
            }
            self.listed.push((oz, listed.iter().map(|(id, _)| id.clone()).collect()));
        }
        let more = names.len().saturating_sub(MAX_NAMES);
        names.truncate(MAX_NAMES);
        if more > 0 {
            names.push(format!("- und {more} weitere"));
        }
        let names = if names.is_empty() { String::new() } else { format!("Zuschlag auf:\n{}", names.join("\n")) };
        let parts: Vec<_> = [self.reference(node), long, names].into_iter().filter(|part| !part.is_empty()).collect();
        let (kind, alternatives) = kind(node, place);
        Ok(TenderEntry::Item(Box::new(TenderItem {
            number,
            short_text,
            long_text: text::long_text(&parts.join("\n\n"))?,
            quantity: Quantity::ZERO,
            quantity_open: false,
            unit: "%".into(),
            kind,
            alternatives,
            bidder_texts,
            id: String::new(),
            surcharge: Some(TenderSurcharge { on, listed }),
            marked: false,
        })))
    }

    /// A line that says which other text belongs to this one.
    fn reference(&self, node: Node<'_, '_>) -> String {
        let Some(target) = child(node, "RefRNo").or_else(|| child(node, "RefPerfNo")) else {
            return String::new();
        };
        let Some(target) = target.attribute("IDRef").and_then(|id| self.numbers.get(id)) else {
            return String::new();
        };
        let again = line(node, "RefDescr") == "Rep";
        format!("{}: {target}", if again { "Wiederholungsbeschreibung, siehe" } else { "Siehe" })
    }

    fn sub_description(&mut self, node: Node<'_, '_>, oz: &str) -> Result<String> {
        let (short, long, _) = self.described(node, oz)?;
        if child(node, "QtyTBD").is_some() || yes(node, "UPSpec") || yes(node, "UPBkdn") {
            self.notice(NoticeCode::SubDescription, oz, &line(node, "SubDNo"));
        }
        let amount = format!("{} {}", line(node, "Qty"), line(node, "QU"));
        let amount = if amount.trim().is_empty() { String::new() } else { format!(" ({})", amount.trim()) };
        let text = if long.is_empty() { short } else { long };
        Ok(format!("Unterbeschreibung {}{amount}:\n{text}", line(node, "SubDNo")))
    }

    /// Short text, long text and gaps of whatever has a description.
    fn described(&mut self, node: Node<'_, '_>, oz: &str) -> Result<(String, String, Vec<BidderText>)> {
        match child(node, "Description") {
            Some(description) => self.description(description, oz),
            None => Ok(Default::default()),
        }
    }

    fn description(&mut self, node: Node<'_, '_>, oz: &str) -> Result<(String, String, Vec<BidderText>)> {
        let complete = child(node, "CompleteText");
        let detail = complete.and_then(|n| child(n, "DetailTxt")).map(|n| self.plain(n, oz)).unwrap_or_default();
        let outline = complete.and_then(|n| child(n, "OutlineText")).or_else(|| child(node, "OutlineText"));
        let outline = outline.and_then(|n| child(n, "OutlTxt")).map(|n| self.plain(n, oz)).unwrap_or_default();

        let long = text::long_text(&detail.text)?;
        let mut short = outline.line();
        if short.is_empty() {
            short = cut(long.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim(), 70);
        }
        if short.chars().count() > text::MAX_LINE {
            short = cut(&short, text::MAX_LINE);
            self.notice(NoticeCode::ShortTextCut, oz, "");
        }

        let mut gaps: Vec<BidderText> = Vec::new();
        let mut marks = HashSet::new();
        for mut gap in detail.gaps.into_iter().chain(outline.gaps) {
            if marks.insert(gap.mark) {
                gap.caption = cut(&text::line(Field::BidderText, &gap.caption, usize::MAX)?, text::MAX_LINE);
                gaps.push(gap);
            }
        }
        Ok((text::short_text(&short)?, long, gaps))
    }

    fn plain(&mut self, node: Node<'_, '_>, oz: &str) -> Plain {
        let mut plain = Plain::default();
        plain.add(node);
        if plain.pictures > 0 {
            self.notice(NoticeCode::Picture, oz, "");
        }
        plain
    }

    /// The most frequent rate; positions with another one are pointed out.
    fn usual_vat(&mut self) -> Option<u32> {
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        self.vat.iter().for_each(|(vat, _)| *counts.entry(*vat).or_default() += 1);
        let usual = counts.into_iter().max_by_key(|&(_, count)| count)?.0;
        for (vat, oz) in std::mem::take(&mut self.vat) {
            if vat != usual {
                self.notice(NoticeCode::OtherVat, &oz, &format!("{} %", crate::number::format_percent(vat, Lang::De)));
            }
        }
        Some(usual).filter(|&vat| vat <= 10_000)
    }

    fn unexpected(&mut self, node: Node<'_, '_>, known: &[&str], oz: &str) {
        for child in node.children().filter(Node::is_element) {
            let name = child.tag_name().name();
            if !known.contains(&name) {
                self.ignore(name, oz);
            }
        }
    }

    fn ignore(&mut self, name: &str, oz: &str) {
        self.ignored.entry(name.to_owned()).or_insert_with(|| (0, oz.to_owned())).0 += 1;
    }

    fn notice(&mut self, code: NoticeCode, oz: &str, detail: &str) {
        self.notices.push(Notice { code, oz: oz.to_owned(), detail: cut(detail, text::MAX_LINE) });
    }
}

/// Whether the client could choose this area in place of another one.
pub(super) fn is_alternative_area(node: Node<'_, '_>) -> bool {
    line(node, "ALNBSerNo").parse::<u8>().is_ok_and(|serial| serial > 0)
}

fn quantity(written: &str, oz: &str) -> Result<Quantity> {
    let quantity = Quantity::parse(written.strip_prefix('+').unwrap_or(written));
    quantity.map_err(|_| GaebError::Quantity { oz: oz.to_owned(), text: written.to_owned() }.into())
}

/// Whether a position counts, and what it is an alternative to.
pub(super) fn kind(node: Node<'_, '_>, place: Place<'_>) -> (ItemKind, Option<Alternatives>) {
    let alternatives = match (line(node, "ALNGroupNo").parse(), line(node, "ALNSerNo").parse()) {
        (Ok(group), Ok(serial)) if group <= 999 && serial <= 9 => Some(Alternatives { group, serial }),
        _ => None,
    };
    let kind = match line(node, "Provis").as_str() {
        _ if alternatives.is_some_and(|a| a.serial > 0) => ItemKind::Alternative,
        "WithoutTotal" => ItemKind::Optional,
        _ if place.alternative => ItemKind::Alternative,
        "WithTotal" => ItemKind::OptionalCounted,
        _ => ItemKind::Normal,
    };
    (kind, alternatives)
}

fn note(title: String, text: &str) -> Result<TenderEntry> {
    let title = text::line(Field::Title, &title, usize::MAX)?;
    Ok(TenderEntry::Note { title: cut(&title, text::MAX_LINE), text: text::long_text(text)? })
}

/// The number of a title or position within its level, such as `0010` or `0010.A`.
pub(super) fn number(node: Node<'_, '_>, prefix: &str) -> Result<String> {
    let part = node.attribute("RNoPart").unwrap_or_default().trim();
    let index = node.attribute("RNoIndex").unwrap_or_default().trim();
    let number = if index.is_empty() { part.to_owned() } else { format!("{part}.{index}") };
    let valid = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if part.is_empty() || !valid(part) || !valid(index) || number.len() > crate::numbering::MAX_OZ_LENGTH {
        return Err(GaebError::BadNumber(format!("{prefix}{}", cut(&number, 40))).into());
    }
    Ok(number)
}

/// The OZ or name of everything that has an ID, because references may point forward.
fn numbers<'a>(boq: Node<'a, '_>) -> HashMap<&'a str, String> {
    let mut numbers = HashMap::new();
    for node in boq.descendants() {
        let Some(id) = node.attribute("ID") else { continue };
        let name = match node.tag_name().name() {
            "Item" | "MarkupItem" | "BoQCtgy" => {
                let mut parts: Vec<_> = node.ancestors().filter_map(|n| n.attribute("RNoPart")).collect();
                parts.reverse();
                parts.extend(node.attribute("RNoIndex"));
                format!("Position {}", parts.join("."))
            }
            "PerfDescr" => format!("Ausführungsbeschreibung {} {}", line(node, "PerfNo"), line(node, "PerfLbl")),
            _ => continue,
        };
        numbers.insert(id, name);
    }
    numbers
}

/// Name and address as on the envelope.
fn address(node: Node<'_, '_>) -> String {
    let town = format!("{} {}", line(node, "PCode"), line(node, "City"));
    let lines = ["Name1", "Name2", "Name3", "Name4", "Street"].map(|name| line(node, name));
    let lines = lines.iter().map(String::as_str).chain([town.trim()]);
    // Far more than the schema allows, but still within the limits of an address.
    lines.filter(|line| !line.is_empty()).map(|line| cut(line, 80)).collect::<Vec<_>>().join("\n")
}

pub(super) fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name_in(name))
}

pub(super) fn children<'a, 'i>(node: Node<'a, 'i>, name: &str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.has_tag_name_in(name))
}

/// The text of a simple element on one line, or nothing.
pub(super) fn line(node: Node<'_, '_>, name: &str) -> String {
    let text = child(node, name).and_then(|n| n.text()).unwrap_or_default();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn yes(node: Node<'_, '_>, name: &str) -> bool {
    line(node, name) == "Yes"
}

pub(super) fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>().trim_end().to_owned()
}

pub(super) fn first_of<const N: usize>(texts: [String; N]) -> String {
    texts.into_iter().find(|text| !text.is_empty()).unwrap_or_default()
}
