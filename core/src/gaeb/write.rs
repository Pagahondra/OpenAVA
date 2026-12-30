//! The offer as X84: the client's own structure, filled with the bidder's prices.
//!
//! Numbers, IDs and layout are taken from the client's file and not from the LV, because the
//! client's program finds the prices by them.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use roxmltree::Node;

use super::read::{self, File, Place, child, children, cut, first_of, line, number, yes};
use super::text::LocalName;
use super::{GaebError, MAX_AMOUNT};
use crate::error::{Error, Result};
use crate::i18n::Lang;
use crate::model::{BidderText, Boq, BoqTree, Company, ItemId, ItemNode};
use crate::number::{Money, format_percent, parse_percent};

pub struct Content<'a> {
    pub tree: &'a BoqTree,
    pub bidder_texts: &'a HashMap<ItemId, Vec<BidderText>>,
    pub company: &'a Company,
    /// The date of the offer, `YYYY-MM-DD`.
    pub date: &'a str,
    pub today: &'a str,
}

pub fn offer(file: &[u8], content: &Content<'_>) -> Result<Vec<u8>> {
    read::open(file, |file| {
        let items = content.tree.items();
        let expected = items.len();
        let items: HashMap<&str, &ItemNode> = items.into_iter().map(|node| (node.oz.as_str(), node)).collect();
        let mut writer = Writer { xml: Xml::default(), content, items, written: 0, areas: HashMap::new(), new_ids: 0 };
        writer.write(&file)?;
        // Each position once, and nothing but them.
        if writer.written == expected { Ok(writer.xml.text.into_bytes()) } else { Err(GaebError::Mismatch.into()) }
    })
}

struct Writer<'a> {
    xml: Xml,
    content: &'a Content<'a>,
    /// By OZ. Every position is taken out as it is written.
    items: HashMap<&'a str, &'a ItemNode>,
    written: usize,
    /// The sums of the areas by their ID, for groups of lots.
    areas: HashMap<String, Money>,
    new_ids: usize,
}

impl Writer<'_> {
    fn write(&mut self, file: &File<'_, '_>) -> Result<()> {
        let (version, date) = if file.version.as_str() < "3.3" { ("3.2", "2013-10") } else { ("3.3", "2021-05") };
        self.xml.text.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let namespace = format!("http://www.gaeb.de/GAEB_DA_XML/DA84/{version}");
        self.xml.open("GAEB", &[("xmlns", &namespace)]);

        self.xml.open("GAEBInfo", &[]);
        self.xml.leaf("Version", version);
        self.xml.leaf("VersDate", date);
        self.xml.leaf("Date", self.content.today);
        self.xml.leaf("ProgSystem", concat!("OpenAVA ", env!("CARGO_PKG_VERSION")));
        self.xml.leaf("ProgName", "OpenAVA");
        self.xml.close("GAEBInfo");

        let project = child(file.root, "PrjInfo");
        if let Some(project) = project.filter(|&p| !line(p, "NamePrj").is_empty()) {
            self.xml.open("PrjInfo", &[]);
            self.xml.copy(project, if version == "3.2" { &["NamePrj"] } else { &["NamePrj", "PrjID"] });
            self.xml.copy(project, &["LblPrj"]);
            self.xml.close("PrjInfo");
        }

        self.xml.open("Award", &[]);
        self.xml.leaf("DP", if line(file.award, "DP") == "83Z" { "84Z" } else { "84" });
        let info = child(file.award, "AwardInfo");
        self.xml.open("AwardInfo", &[]);
        if let Some(info) = info {
            self.xml.copy(info, &["BoQID"]);
        }
        match [info, project].into_iter().flatten().find(|&place| !line(place, "Cur").is_empty()) {
            Some(place) => self.xml.copy(place, &["Cur", "CurLbl"]),
            None => self.xml.leaf("Cur", "EUR"),
        }
        self.xml.leaf("BidDate", self.content.date);
        self.xml.close("AwardInfo");

        self.xml.open("CTR", &[]);
        self.address()?;
        if let Some(owner) = child(file.award, "OWN") {
            self.xml.copy(owner, &["AwardNo"]);
        }
        self.xml.close("CTR");

        let id = self.id(file.boq);
        self.xml.open("BoQ", &[("ID", &id)]);
        self.info(file.boq)?;
        let total = self.body(file.body, "")?;
        // The same sum, added up along the client's structure.
        if total != self.content.tree.sums().net {
            return Err(GaebError::Mismatch.into());
        }
        self.lot_groups(file.boq)?;
        for name in ["BoQ", "Award", "GAEB"] {
            self.xml.close(name);
        }
        Ok(())
    }

    /// GAEB wants street and town apart, while people write lines as on an envelope.
    fn address(&mut self) -> Result<()> {
        let address = parts_of_address(self.content.company).ok_or(GaebError::Address)?;
        self.xml.open("Address", &[]);
        for (name, value) in ["Name1", "Name2", "Name3", "Name4"].iter().zip(&address.names) {
            self.xml.leaf(name, value);
        }
        self.xml.leaf("Street", &address.street);
        self.xml.leaf("PCode", &address.postcode);
        self.xml.leaf("City", &address.town);
        if let Some(country) = &address.country {
            self.xml.leaf("Country", country);
        }
        self.xml.close("Address");
        Ok(())
    }

    fn info(&mut self, boq: Node<'_, '_>) -> Result<()> {
        let info = child(boq, "BoQInfo");
        let Boq { name, vat_basis_points, .. } = &self.content.tree.boq;
        self.xml.open("BoQInfo", &[]);
        let own = info.map(|info| line(info, "Name")).unwrap_or_default();
        self.xml.leaf("Name", &cut(&first_of([own, name.clone()]), 20));
        for level in info.into_iter().flat_map(|info| children(info, "BoQBkdn")) {
            self.xml.open("BoQBkdn", &[]);
            self.xml.copy(level, &["Type", "LblBoQBkdn", "Length", "Num", "Alignment"]);
            self.xml.close("BoQBkdn");
        }
        let net = self.content.tree.sums().net;
        self.xml.open("Totals", &[]);
        self.xml.leaf("Total", &amount(net)?);
        // With several rates in the LV a single one would be wrong.
        let rates = boq.descendants().filter(|n| n.has_tag_name_in("VAT")).filter_map(|n| n.text());
        let rates: HashSet<_> = rates.filter_map(|rate| parse_percent(rate, Lang::En).ok()).collect();
        if rates.len() < 2 {
            self.xml.leaf("VAT", &format_percent(*vat_basis_points, Lang::En));
            self.xml.leaf("TotalNet", &amount(net)?);
            self.xml.leaf("VATAmount", &amount(self.content.tree.vat())?);
            self.xml.leaf("TotalGross", &amount(self.content.tree.gross())?);
        }
        self.xml.close("Totals");
        self.xml.close("BoQInfo");
        Ok(())
    }

    /// Returns the sum of what counts.
    fn body(&mut self, body: Node<'_, '_>, prefix: &str) -> Result<Money> {
        let lists = children(body, "Itemlist").flat_map(|list| list.children());
        let (areas, items): (Vec<_>, Vec<_>) = body
            .children()
            .chain(lists)
            .filter(|n| ["BoQCtgy", "Item", "MarkupItem"].iter().any(|name| n.has_tag_name_in(name)))
            .partition(|n| n.has_tag_name_in("BoQCtgy"));
        let mut sum = Money::ZERO;
        self.xml.open("BoQBody", &[]);
        for area in areas {
            sum = sum.plus(self.area(area, prefix)?);
        }
        if !items.is_empty() {
            self.xml.open("Itemlist", &[]);
            for item in items {
                sum = sum.plus(self.item(item, prefix)?);
            }
            self.xml.close("Itemlist");
        }
        self.xml.close("BoQBody");
        Ok(sum)
    }

    fn area(&mut self, node: Node<'_, '_>, prefix: &str) -> Result<Money> {
        // What the client has dropped is not offered.
        if yes(node, "NotApplBoQ") {
            return Ok(Money::ZERO);
        }
        let below = format!("{prefix}{}.", number(node, prefix)?);
        let id = self.id(node);
        let part = node.attribute("RNoPart").unwrap_or_default().trim();
        self.xml.open("BoQCtgy", &[("ID", &id), ("RNoPart", part)]);
        let sum = match child(node, "BoQBody") {
            Some(body) => self.body(body, &below)?,
            None => Money::ZERO,
        };
        self.xml.open("Totals", &[]);
        self.xml.leaf("Total", &amount(sum)?);
        self.xml.close("Totals");
        self.xml.close("BoQCtgy");
        self.areas.insert(id, sum);
        Ok(if read::is_alternative_area(node) { Money::ZERO } else { sum })
    }

    /// Returns what the position adds to the sum of its area.
    fn item(&mut self, node: Node<'_, '_>, prefix: &str) -> Result<Money> {
        let oz = format!("{prefix}{}", number(node, prefix)?);
        let position = self.items.remove(oz.as_str()).ok_or(GaebError::Mismatch)?;
        let (item, total) = (&position.item, position.total());
        self.written += 1;

        let id = self.id(node);
        let name = if item.surcharge.is_some() { "MarkupItem" } else { "Item" };
        let mut attributes = vec![("ID", id.as_str())];
        for key in ["RNoPart", "RNoIndex"] {
            attributes.extend(node.attribute(key).map(str::trim).filter(|v| !v.is_empty()).map(|value| (key, value)));
        }
        self.xml.open(name, &attributes);
        let (kind, alternatives) = read::kind(node, Place::default());
        match (item.surcharge, item.unit_price) {
            (Some(surcharge), _) => {
                self.xml.leaf("ITMarkup", &amount(position.base)?);
                if let Some(percent) = surcharge.percent {
                    self.xml.leaf("Markup", &percent.to_string());
                }
            }
            // Without a price it is not offered; a price of 0 is one.
            (None, None) => self.xml.leaf("NotOffered", "Yes"),
            (None, Some(_)) => {}
        }
        if item.surcharge.is_none() {
            if item.quantity_open {
                self.xml.leaf("Qty", &item.quantity.to_string());
            }
            if let Some(price) = item.unit_price {
                self.xml.leaf("UP", &price.to_string());
            }
        }
        // For some Bedarfspositionen the client only wants the unit price.
        let alternative = alternatives.is_some_and(|a| a.serial > 0);
        let only_price = match line(node, "Provis").as_str() {
            "WithoutTotal" => true,
            "WithTotal" => alternative,
            _ => false,
        };
        if let Some(total) = total.filter(|_| !only_price) {
            self.xml.leaf("IT", &amount(total)?);
        }
        self.filled_in(item.id);
        self.xml.close(name);
        Ok(total.filter(|_| kind.counts()).unwrap_or_default())
    }

    /// What the bidder has written into the gaps of the text.
    fn filled_in(&mut self, id: ItemId) {
        let gaps = self.content.bidder_texts.get(&id).into_iter().flatten();
        let gaps: Vec<_> = gaps.filter(|gap| !gap.value.is_empty()).collect();
        if gaps.is_empty() {
            return;
        }
        const AROUND: [&str; 3] = ["Description", "CompleteText", "DetailTxt"];
        AROUND.iter().for_each(|name| self.xml.open(name, &[]));
        for gap in gaps {
            self.xml.open("TextComplement", &[("MarkLbl", &gap.mark.to_string()), ("Kind", "Bidder")]);
            let lines = gap.value.lines().map(|line| format!("<p><span>{}</span></p>", escaped(line)));
            let _ = writeln!(self.xml.text, "<ComplBody>{}</ComplBody>", lines.collect::<String>());
            self.xml.close("TextComplement");
        }
        AROUND.iter().rev().for_each(|name| self.xml.close(name));
    }

    fn lot_groups(&mut self, boq: Node<'_, '_>) -> Result<()> {
        for group in children(boq, "LotGrp") {
            let lots = children(group, "RefLotNo").filter_map(|lot| self.areas.get(lot.attribute("IDRef")?));
            let sum = lots.fold(Money::ZERO, |sum, lot| sum.plus(*lot));
            let id = self.id(group);
            self.xml.open("LotGrp", &[("ID", &id)]);
            self.xml.copy(group, &["LotGrNo"]);
            self.xml.open("Totals", &[]);
            self.xml.leaf("Total", &amount(sum)?);
            self.xml.close("Totals");
            self.xml.close("LotGrp");
        }
        Ok(())
    }

    /// The ID of the client's file. The format wants one even if that has none.
    fn id(&mut self, node: Node<'_, '_>) -> String {
        match node.attribute("ID").map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => id.to_owned(),
            None => {
                self.new_ids += 1;
                format!("OpenAVA{}", self.new_ids)
            }
        }
    }
}

/// GAEB has room for eleven digits before the point.
fn amount(money: Money) -> Result<String> {
    if money.raw().unsigned_abs() > MAX_AMOUNT { Err(Error::TotalTooLarge) } else { Ok(money.to_string()) }
}

/// XML with one element per line.
#[derive(Default)]
struct Xml {
    text: String,
}

impl Xml {
    fn open(&mut self, name: &str, attributes: &[(&str, &str)]) {
        let _ = write!(self.text, "<{name}");
        for (key, value) in attributes {
            let _ = write!(self.text, " {key}=\"{}\"", escaped(value));
        }
        self.text.push_str(">\n");
    }

    fn close(&mut self, name: &str) {
        let _ = writeln!(self.text, "</{name}>");
    }

    fn leaf(&mut self, name: &str, value: &str) {
        let _ = writeln!(self.text, "<{name}>{}</{name}>", escaped(value));
    }

    /// Takes over simple elements that have a content.
    fn copy(&mut self, from: Node<'_, '_>, names: &[&str]) {
        for name in names {
            let value = line(from, name);
            if !value.is_empty() {
                self.leaf(name, &value);
            }
        }
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[derive(Debug, PartialEq, Eq)]
struct Address {
    names: Vec<String>,
    street: String,
    postcode: String,
    town: String,
    country: Option<String>,
}

/// GAEB: 40 characters for each of them, and at most four names.
const MAX_ADDRESS_LINE: usize = 40;

/// The last line that starts with something with a digit is the town, the street is above it.
fn parts_of_address(company: &Company) -> Option<Address> {
    let lines: Vec<&str> = company.address.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let at = lines.iter().rposition(|line| town_of(line).is_some()).filter(|&at| at > 0)?;
    let (postcode, town) = town_of(lines.get(at)?)?;
    let street = *lines.get(at - 1)?;
    let country = lines.get(at + 1).map(|&country| country.to_owned());
    let mut names = wrap(&company.name);
    lines[..at - 1].iter().for_each(|line| names.extend(wrap(line)));
    let too_long = |text: &str| text.chars().count() > MAX_ADDRESS_LINE;
    if names.len() > 4
        || lines.len() > at + 2
        || too_long(street)
        || too_long(town)
        || country.as_deref().is_some_and(too_long)
    {
        return None;
    }
    Some(Address { names, street: street.into(), postcode: postcode.into(), town: town.into(), country })
}

/// Postcode and town, if that is what the line may contain.
fn town_of(line: &str) -> Option<(&str, &str)> {
    let (postcode, town) = line.split_once(char::is_whitespace)?;
    let is_postcode = postcode.contains(|c: char| c.is_ascii_digit()) && postcode.chars().count() <= 20;
    is_postcode.then(|| (postcode, town.trim()))
}

/// Breaks a long name into lines between its words.
fn wrap(name: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in name.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= MAX_ADDRESS_LINE => {
                line.push(' ');
                line.push_str(word);
            }
            _ => {
                let letters: Vec<char> = word.chars().collect();
                lines.extend(letters.chunks(MAX_ADDRESS_LINE).map(|part| part.iter().collect::<String>()));
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(name: &str, address: &str) -> Option<Address> {
        parts_of_address(&Company { name: name.into(), address: address.into(), ..Company::default() })
    }

    #[test]
    fn addresses() {
        let short = parts("Musterbau GmbH", "Beispielweg 1\n12345 Musterstadt am See").unwrap();
        let expected = Address {
            names: vec!["Musterbau GmbH".into()],
            street: "Beispielweg 1".into(),
            postcode: "12345".into(),
            town: "Musterstadt am See".into(),
            country: None,
        };
        assert_eq!(short, expected);

        let long = parts(
            "Musterbau Gesellschaft für Hoch- und Tiefbau mit beschränkter Haftung",
            "Niederlassung Süd\n7 Beispielweg\nD-12345 Musterstadt\nDeutschland",
        );
        let long = long.unwrap();
        assert_eq!(
            long.names,
            ["Musterbau Gesellschaft für Hoch- und", "Tiefbau mit beschränkter Haftung", "Niederlassung Süd"]
        );
        assert_eq!((long.street.as_str(), long.postcode.as_str()), ("7 Beispielweg", "D-12345"));
        assert_eq!(long.country.as_deref(), Some("Deutschland"));

        assert_eq!(parts(&"M".repeat(100), "Weg 1\n1 Ort").unwrap().names.len(), 3);
        for bad in
            ["", "Beispielweg 1", "12345 Musterstadt", "Beispielweg 1\nMusterstadt", "Weg 1\n1 Ort\nLand\nPlanet"]
        {
            assert_eq!(parts("Musterbau", bad), None, "{bad:?}");
        }
        assert_eq!(parts("Musterbau", &format!("{}\n1 Ort", "W".repeat(41))), None);
        assert_eq!(parts("Musterbau", "a\nb\nc\nd\nWeg 1\n1 Ort"), None, "too many names");
    }
}
