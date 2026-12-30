//! What an offer says, and in which order.

use std::collections::HashMap;

use super::sheet::{Fonts, HEIGHT, LEFT, Page, RIGHT, Sheets, Style, mm};
use crate::date::format_date;
use crate::error::Result;
use crate::i18n::{Lang, Text};
use crate::model::{
    BidderText, BoqTree, Company, Entry, ItemId, ItemKind, ItemNode, Note, Offer, Project, SectionKind, SectionNode,
    Sums,
};
use crate::number::{Money, format_percent};

const BODY: Style = Style::plain(10.0);
const HEADLINE: Style = Style::bold(15.0);
const CELL: Style = Style::plain(9.0);
const CELL_BOLD: Style = Style::bold(9.0);
const LONG_TEXT: Style = Style::plain(8.5);
const SMALL: Style = Style::muted(8.0);
const TINY: Style = Style::muted(7.0);

const GAP: f32 = 9.0;
/// The start of the block on the right of the first page, as in DIN 5008.
const INFO: f32 = mm(125.0);
const TOP: f32 = mm(14.0);

const OFFER: Text = Text::new("Angebot", "Offer");
const OFFER_NUMBER: Text = Text::new("Angebotsnummer", "Offer number");
const DATE: Text = Text::new("Datum", "Date");
const VALID_UNTIL: Text = Text::new("Gültig bis", "Valid until");
const OF: Text = Text::new("vom", "of");
const OZ: Text = Text::new("Pos.", "Pos.");
const DESCRIPTION: Text = Text::new("Leistung", "Description");
const QUANTITY: Text = Text::new("Menge", "Quantity");
const UNIT: Text = Text::new("Einheit", "Unit");
const EP: Text = Text::new("EP €", "EP €");
const GP: Text = Text::new("GP €", "GP €");
const SUM: Text = Text::new("Summe", "Total of");
const SUMMARY: Text = Text::new("Zusammenstellung", "Summary");
const NET: Text = Text::new("Angebotssumme netto", "Total excluding VAT");
const VAT: Text = Text::new("Umsatzsteuer", "VAT");
const GROSS: Text = Text::new("Angebotssumme brutto", "Total including VAT");
const UNPRICED_ONE: Text =
    Text::new("Position ohne Preis ist nicht enthalten.", "position without a price is excluded.");
const UNPRICED_MANY: Text =
    Text::new("Positionen ohne Preis sind nicht enthalten.", "positions without a price are excluded.");
const PAGE: Text = Text::new("Seite", "Page");
const PAGE_OF: Text = Text::new("von", "of");
const OPTIONAL: Text =
    Text::new("Bedarfsposition, nicht in der Summe enthalten", "optional, not included in the total");
const OPTIONAL_COUNTED: Text = Text::new("Bedarfsposition, in der Summe enthalten", "optional, included in the total");
const ALTERNATIVE_TO: Text = Text::new("Alternative zu Position", "alternative to position");
const BIDDER_TEXT: Text = Text::new("Bieterangabe", "Bidder's entry");
const AWARD_NUMBER: Text = Text::new("Vergabenummer", "Tender number");
const SURCHARGE_ON: Text = Text::new("Zuschlag auf", "surcharge on");
const NOT_IN_SUM: Text = Text::new("nicht in der Summe enthalten", "not included in the total");
/// Stands where a position has no price.
const NO_PRICE: &str = "–";

pub struct Content<'a> {
    pub tree: &'a BoqTree,
    /// What the bidder has filled in.
    pub bidder_texts: &'a HashMap<ItemId, Vec<BidderText>>,
    pub project: &'a Project,
    pub company: &'a Company,
    pub offer: &'a Offer,
    pub lang: Lang,
}

impl Content<'_> {
    pub fn title(&self) -> String {
        format!("{} {}", OFFER.get(self.lang), self.offer.number)
    }
}

/// Where the columns of the table are.
struct Columns {
    text: f32,
    text_right: f32,
    quantity_right: f32,
    unit: f32,
    price_right: f32,
}

struct Layout<'a> {
    content: &'a Content<'a>,
    sheets: Sheets,
    columns: Columns,
    /// The headings of the table are repeated on every page it goes over.
    in_table: bool,
}

pub fn lay_out(content: &Content<'_>, logo: Option<(u32, u32)>) -> Result<(Vec<Page>, Fonts)> {
    let mut sheets = Sheets::new(HEIGHT)?;
    let footer = sheets.fonts.wrap(&content.company.footer, TINY, RIGHT - LEFT - 80.0);
    let footer_lines = footer.len().max(1) as f32;
    sheets.bottom = HEIGHT - mm(10.0) - footer_lines * TINY.leading() - 14.0;
    let columns = columns(content, &mut sheets);
    let mut layout = Layout { content, sheets, columns, in_table: false };

    layout.letterhead(logo);
    layout.paragraphs(&content.offer.intro);
    layout.table();
    layout.summary();
    layout.sheets.y += 16.0;
    layout.paragraphs(&content.offer.closing);
    layout.footers(&footer);
    Ok((layout.sheets.pages, layout.sheets.fonts))
}

/// As wide as the widest figures need, the rest is for the text.
fn columns(content: &Content<'_>, sheets: &mut Sheets) -> Columns {
    let (tree, lang) = (content.tree, content.lang);
    let mut widest = |least: Text, style: Style, texts: &mut dyn Iterator<Item = String>| {
        let least = sheets.fonts.width(least.get(lang), SMALL);
        texts.map(|text| sheets.fonts.width(&text, style)).fold(least, f32::max)
    };
    let items = tree.items();
    let mut sections = Vec::new();
    tree.sections.iter().for_each(|section| numbers_of(section, &mut sections));
    let oz = widest(OZ, CELL_BOLD, &mut items.iter().map(|node| node.oz.clone()).chain(sections));
    let total = widest(GP, CELL_BOLD, &mut [tree.sums().net, tree.gross()].iter().map(|sum| sum.format(lang)));
    // A discount can make a single amount longer than the sum.
    let single = widest(
        GP,
        CELL,
        &mut items
            .iter()
            .filter_map(|node| node.total().map(|t| (node.item.kind, t)))
            .map(|(kind, t)| amount(kind, t, lang)),
    );
    let price = widest(EP, CELL, &mut items.iter().filter_map(|node| node.item.unit_price).map(|p| p.format(lang)));
    let unit = widest(UNIT, CELL, &mut items.iter().map(|node| node.item.unit.clone()));
    let quantity_width = widest(QUANTITY, CELL, &mut items.iter().map(|node| quantity(node, lang)));

    let price_right = RIGHT - total.max(single) - GAP;
    let unit = price_right - price - GAP - unit;
    let quantity_right = unit - GAP * 0.6;
    let text_right = quantity_right - quantity_width - GAP;
    Columns { text: LEFT + oz + GAP, text_right, quantity_right, unit, price_right }
}

/// In brackets if it is not part of the sum.
fn amount(kind: ItemKind, total: Money, lang: Lang) -> String {
    if kind.counts() { total.format(lang) } else { format!("({})", total.format(lang)) }
}

/// The percentage of a surcharge stands here, too, before the unit `%`.
fn quantity(node: &ItemNode, lang: Lang) -> String {
    match node.item.surcharge {
        Some(surcharge) => surcharge.percent.map_or_else(|| NO_PRICE.to_owned(), |percent| percent.format(lang)),
        None => node.item.quantity.format(lang),
    }
}

fn numbers_of(section: &SectionNode, numbers: &mut Vec<String>) {
    numbers.push(section.oz.clone());
    section.children.iter().for_each(|child| numbers_of(child, numbers));
}

fn kind(section: &SectionNode) -> &'static str {
    if section.section.kind == SectionKind::Lot { "Los" } else { "Titel" }
}

impl Layout<'_> {
    fn say(&self, text: Text) -> &'static str {
        text.get(self.content.lang)
    }

    fn money(&self, money: Money) -> String {
        money.format(self.content.lang)
    }

    fn date(&self, iso: &str) -> String {
        format_date(iso, self.content.lang)
    }

    // The first page

    fn letterhead(&mut self, logo: Option<(u32, u32)>) {
        let content = self.content;
        let (company, offer) = (content.company, content.offer);
        let mut name_right = RIGHT;
        if let Some((width, height)) = logo {
            let (width, height) = (width as f32, height as f32);
            let scale = (mm(60.0) / width).min(mm(22.0) / height);
            let (width, height) = (width * scale, height * scale);
            self.sheets.page().logo = Some([RIGHT - width, TOP, width, height]);
            name_right = RIGHT - width - 20.0;
        }
        let mut y = TOP;
        for line in self.sheets.fonts.wrap(&company.name, HEADLINE, name_right - LEFT) {
            self.sheets.write(LEFT, y, &line, HEADLINE);
            y += HEADLINE.leading();
        }

        // Sender and client, where the window of an envelope is.
        let start = (y + 10.0).max(mm(45.0));
        let window = mm(85.0);
        let sender = [&[company.name.as_str()], company.address.lines().collect::<Vec<_>>().as_slice()].concat();
        let sender = self.sheets.fonts.fit(&sender.join(" · "), TINY, window);
        self.sheets.write(LEFT, start, &sender, TINY);
        let left = self.column(LEFT, start + 17.0, window, &offer.client, BODY);

        let mut right = start;
        for block in [&company.address, &company.contact] {
            if !block.is_empty() {
                right = self.column(INFO, right, RIGHT - INFO, block, SMALL) + 5.0;
            }
        }
        let award_number = content.tree.boq.tender.as_ref().map(|tender| tender.award_number.clone());
        let facts = [
            (OFFER_NUMBER, Some(offer.number.clone())),
            (DATE, Some(self.date(&offer.date))),
            (AWARD_NUMBER, award_number.filter(|number| !number.is_empty())),
            (VALID_UNTIL, offer.valid_until.as_deref().map(|date| self.date(date))),
        ];
        for (name, value) in facts {
            let Some(value) = value else { continue };
            let name = self.say(name);
            self.sheets.write(INFO, right + 1.0, name, SMALL);
            let value_x = INFO + self.sheets.fonts.width(name, SMALL).max(70.0) + 6.0;
            right = self.column(value_x, right, RIGHT - value_x, &value, CELL_BOLD);
        }

        self.sheets.y = left.max(right).max(mm(92.0)) + 14.0;
        self.flow(&content.title(), HEADLINE);
        self.sheets.y += 2.0;
        let project = match content.project.description.as_str() {
            "" => content.project.name.clone(),
            description => format!("{} – {description}", content.project.name),
        };
        self.flow(&project, Style::bold(10.0));
        let boq = &content.tree.boq;
        self.flow(&format!("{} – {}", boq.name, boq.title), BODY);
        self.sheets.y += 10.0;
    }

    /// Writes lines below each other on this page and returns where they end.
    fn column(&mut self, x: f32, mut y: f32, width: f32, text: &str, style: Style) -> f32 {
        for line in self.sheets.fonts.wrap(text, style, width) {
            self.sheets.write(x, y, &line, style);
            y += style.leading();
        }
        y
    }

    // Text that may go over several pages

    /// Starts a new page unless this height is left. More than a page is never asked for.
    fn need(&mut self, height: f32) {
        let most = self.sheets.bottom - TOP - 60.0;
        if !self.sheets.has_room(height.min(most)) {
            self.next_page();
        }
    }

    fn next_page(&mut self) {
        self.sheets.pages.push(Page::default());
        let content = self.content;
        let right = format!("{} {} {}", content.title(), self.say(OF), self.date(&content.offer.date));
        self.sheets.write_right(RIGHT, TOP, &right, SMALL);
        let room = RIGHT - LEFT - self.sheets.fonts.width(&right, SMALL) - 20.0;
        let name = self.sheets.fonts.fit(&content.company.name, SMALL, room);
        self.sheets.write(LEFT, TOP, &name, SMALL);
        let y = TOP + SMALL.leading() + 3.0;
        self.sheets.line(LEFT, RIGHT, y, 0.4);
        self.sheets.y = y + 12.0;
        if self.in_table {
            self.table_head();
        }
    }

    fn flow(&mut self, text: &str, style: Style) {
        for line in self.sheets.fonts.wrap(text, style, RIGHT - LEFT) {
            self.need(style.leading());
            let y = self.sheets.y;
            self.sheets.write(LEFT, y, &line, style);
            self.sheets.y += style.leading();
        }
    }

    fn paragraphs(&mut self, text: &str) {
        if !text.is_empty() {
            self.flow(text, BODY);
            self.sheets.y += 12.0;
        }
    }

    // The table

    fn table(&mut self) {
        let tree = self.content.tree;
        if tree.sections.is_empty() {
            return;
        }
        self.need(90.0);
        self.in_table = true;
        self.table_head();
        let mut headings = Vec::new();
        for entry in tree.entries() {
            self.entry(entry, &mut headings);
        }
        self.in_table = false;
    }

    fn table_head(&mut self) {
        let y = self.sheets.y;
        let columns = &self.columns;
        let (text, quantity, unit, price) = (columns.text, columns.quantity_right, columns.unit, columns.price_right);
        let (oz, description) = (self.say(OZ), self.say(DESCRIPTION));
        self.sheets.write(LEFT, y, oz, SMALL);
        self.sheets.write(text, y, description, SMALL);
        self.sheets.write_right(quantity, y, self.say(QUANTITY), SMALL);
        self.sheets.write(unit, y, self.say(UNIT), SMALL);
        self.sheets.write_right(price, y, self.say(EP), SMALL);
        self.sheets.write_right(RIGHT, y, self.say(GP), SMALL);
        let line = y + SMALL.leading() + 2.0;
        self.sheets.line(LEFT, RIGHT, line, 0.6);
        self.sheets.y = line + 5.0;
    }

    fn entry<'s>(&mut self, entry: Entry<'s>, headings: &mut Vec<&'s SectionNode>) {
        match entry {
            Entry::Note(note) => self.note(note, headings),
            Entry::Item(item) => self.item(item, headings),
            Entry::Section(section) => self.section(section, headings),
        }
    }

    /// A client's Vorbemerkungen. The client knows them, so they only come with the Langtexte.
    fn note(&mut self, note: &Note, headings: &mut Vec<&SectionNode>) {
        if !self.content.offer.long_texts {
            return;
        }
        let (x, width) = (self.columns.text, self.columns.price_right - self.columns.text);
        let title = self.sheets.fonts.wrap(&note.title, CELL_BOLD, width);
        let text = self.sheets.fonts.wrap(&note.text, LONG_TEXT, width);
        let parts = [(title, CELL_BOLD), (text, LONG_TEXT)];
        let together = parts.iter().map(|(lines, style)| lines.len().min(2) as f32 * style.leading()).sum();
        self.headings(headings, together);
        self.need(together);
        for (lines, style) in parts {
            for line in lines.iter().filter(|_| !(note.title.is_empty() && style == CELL_BOLD)) {
                self.need(style.leading());
                let y = self.sheets.y;
                self.sheets.write(x, y, line, style);
                self.sheets.y += style.leading();
            }
        }
        self.sheets.y += 7.0;
    }

    /// Headings wait for the first position below them, so that none is left alone at the foot of a page.
    fn section<'s>(&mut self, section: &'s SectionNode, headings: &mut Vec<&'s SectionNode>) {
        headings.push(section);
        for entry in section.entries() {
            self.entry(entry, headings);
        }
        self.headings(headings, 0.0);

        let style = CELL_BOLD;
        let name = match section.section.implied {
            true => format!("{} {}", self.say(SUM), section.section.title),
            false => format!("{} {} {} {}", self.say(SUM), kind(section), section.oz, section.section.title),
        };
        let sum = self.money(section.sums().net);
        let room = self.columns.price_right - self.columns.text;
        let name = self.sheets.fonts.fit(&name, style, room);
        self.need(style.leading() + 8.0);
        let y = self.sheets.y;
        self.sheets.line(self.columns.text, RIGHT, y, 0.4);
        self.sheets.write(self.columns.text, y + 3.0, &name, style);
        self.sheets.write_right(RIGHT, y + 3.0, &sum, style);
        self.sheets.y = y + style.leading() + 12.0;
    }

    /// Writes the waiting headings on the same page as the next `following` points.
    fn headings(&mut self, headings: &mut Vec<&SectionNode>, following: f32) {
        let style = Style::bold(10.0);
        let x = self.columns.text;
        let wrapped: Vec<_> = headings
            .drain(..)
            .map(|section| (section.oz.as_str(), self.sheets.fonts.wrap(&section.section.title, style, RIGHT - x)))
            .collect();
        let lines: usize = wrapped.iter().map(|(_, lines)| lines.len()).sum();
        self.need(lines as f32 * style.leading() + wrapped.len() as f32 * 4.0 + following);
        for (oz, lines) in wrapped {
            for (n, line) in lines.iter().enumerate() {
                self.need(style.leading());
                let y = self.sheets.y;
                if n == 0 {
                    self.sheets.write(LEFT, y, oz, CELL_BOLD);
                }
                self.sheets.write(x, y, line, style);
                self.sheets.y += style.leading();
            }
            self.sheets.y += 4.0;
        }
    }

    fn item(&mut self, node: &ItemNode, headings: &mut Vec<&SectionNode>) {
        let item = &node.item;
        let lang = self.content.lang;
        let columns = &self.columns;
        let (x, quantity, unit, price) = (columns.text, columns.quantity_right, columns.unit, columns.price_right);
        let short = self.sheets.fonts.wrap(&item.short_text, CELL_BOLD, columns.text_right - x);
        // The Langtext goes below the figures, but leaves the amounts on the right alone.
        let long = if self.content.offer.long_texts && !item.long_text.is_empty() {
            self.sheets.fonts.wrap(&item.long_text, LONG_TEXT, price - x)
        } else {
            Vec::new()
        };
        // Said where the amount in brackets might surprise.
        let note = match item.kind {
            ItemKind::Normal => String::new(),
            ItemKind::OptionalCounted => self.say(OPTIONAL_COUNTED).to_owned(),
            ItemKind::Optional => self.say(OPTIONAL).to_owned(),
            ItemKind::Alternative => match self.content.tree.base_of(item) {
                Some(base) => format!("{} {}, {}", self.say(ALTERNATIVE_TO), base.oz, self.say(NOT_IN_SUM)),
                None => format!("{}, {}", item.kind.name(lang), self.say(NOT_IN_SUM)),
            },
        };
        let mut note = if note.is_empty() { Vec::new() } else { self.sheets.fonts.wrap(&note, SMALL, price - x) };
        if item.surcharge.is_some() {
            let base = format!("{} {} €", self.say(SURCHARGE_ON), node.base.format(lang));
            note.extend(self.sheets.fonts.wrap(&base, SMALL, price - x));
        }
        let filled = self.content.bidder_texts.get(&item.id).into_iter().flatten().filter(|gap| !gap.value.is_empty());
        let filled: Vec<_> = filled
            .map(|gap| match gap.caption.as_str() {
                "" => format!("{} {}: {}", self.say(BIDDER_TEXT), gap.mark, gap.value),
                caption => format!("{} {}, {caption}: {}", self.say(BIDDER_TEXT), gap.mark, gap.value),
            })
            .collect();
        let filled =
            if filled.is_empty() { Vec::new() } else { self.sheets.fonts.wrap(&filled.join("\n"), CELL, price - x) };
        let together =
            (short.len().min(3) + note.len()) as f32 * CELL.leading() + long.len().min(2) as f32 * LONG_TEXT.leading();
        self.headings(headings, together);
        self.need(together);

        let y = self.sheets.y;
        self.sheets.write(LEFT, y, &node.oz, CELL);
        self.sheets.write_right(quantity, y, &self::quantity(node, lang), CELL);
        let unit_text = self.sheets.fonts.writable(&item.unit);
        self.sheets.write(unit, y, &unit_text, CELL);
        if item.surcharge.is_none() {
            let price_text = item.unit_price.map_or_else(|| NO_PRICE.to_owned(), |price| price.format(lang));
            self.sheets.write_right(price, y, &price_text, CELL);
        }
        let total = node.total().map_or_else(|| NO_PRICE.to_owned(), |total| amount(item.kind, total, lang));
        self.sheets.write_right(RIGHT, y, &total, CELL);

        for (lines, style) in [(short, CELL_BOLD), (note, SMALL), (long, LONG_TEXT), (filled, CELL)] {
            for (n, line) in lines.iter().enumerate() {
                // The first line stands beside the figures, which are already written.
                if n > 0 || style != CELL_BOLD {
                    self.need(style.leading());
                }
                let y = self.sheets.y;
                self.sheets.write(x, y, line, style);
                self.sheets.y += style.leading();
            }
        }
        self.sheets.y += 7.0;
    }

    // The end

    fn summary(&mut self) {
        let tree = self.content.tree;
        let Sums { net, unpriced } = tree.sums();
        let line = CELL.leading() + 3.0;
        // All of it on one page if it can be.
        self.need(tree.sections.len() as f32 * line + 110.0);
        self.sheets.y += 8.0;
        let heading = self.say(SUMMARY).to_owned();
        self.flow(&heading, Style::bold(11.0));
        self.sheets.y += 4.0;
        for section in &tree.sections {
            let name =
                if section.section.implied { String::new() } else { format!("{} {}", kind(section), section.oz) };
            let sum = self.money(section.sums().net);
            self.sum(&name, &section.section.title, &sum, CELL);
        }
        self.rule();
        self.sum("", self.say(NET), &format!("{} €", self.money(net)), CELL_BOLD);
        // Without VAT there is nothing to add, for example under § 13b UStG.
        if tree.boq.vat_basis_points > 0 {
            let vat = format!("{} {} %", self.say(VAT), format_percent(tree.boq.vat_basis_points, self.content.lang));
            self.sum("", &vat, &format!("{} €", self.money(tree.vat())), CELL);
            self.rule();
            self.sum("", self.say(GROSS), &format!("{} €", self.money(tree.gross())), Style::bold(10.0));
        }
        if unpriced > 0 {
            let text = if unpriced == 1 { UNPRICED_ONE } else { UNPRICED_MANY };
            self.sum("", &format!("{unpriced} {}", self.say(text)), "", CELL);
        }
    }

    fn rule(&mut self) {
        let y = self.sheets.y + 1.0;
        self.sheets.line(LEFT, RIGHT, y, 0.6);
        self.sheets.y = y + 4.0;
    }

    fn sum(&mut self, number: &str, name: &str, sum: &str, style: Style) {
        self.need(style.leading() + 3.0);
        let y = self.sheets.y;
        self.sheets.write(LEFT, y, number, style);
        let x = if number.is_empty() { LEFT } else { LEFT + self.sheets.fonts.width(number, style).max(44.0) + GAP };
        let room = RIGHT - self.sheets.fonts.width(sum, style) - GAP - x;
        let name = self.sheets.fonts.fit(name, style, room);
        self.sheets.write(x, y, &name, style);
        self.sheets.write_right(RIGHT, y, sum, style);
        self.sheets.y += style.leading() + 3.0;
    }

    fn footers(&mut self, footer: &[String]) {
        let pages = self.sheets.pages.len();
        let mut done = std::mem::take(&mut self.sheets.pages);
        for (n, page) in done.iter_mut().enumerate() {
            // Written on a page of its own first, then moved to the one it belongs to.
            let y = self.sheets.bottom + 8.0;
            self.sheets.line(LEFT, RIGHT, y, 0.4);
            for (n, line) in footer.iter().enumerate() {
                self.sheets.write(LEFT, y + 4.0 + n as f32 * TINY.leading(), line, TINY);
            }
            let number = format!("{} {} {} {pages}", self.say(PAGE), n + 1, self.say(PAGE_OF));
            self.sheets.write_right(RIGHT, y + 4.0, &number, TINY);
            let mut added = std::mem::take(self.sheets.page());
            page.writings.append(&mut added.writings);
            page.lines.append(&mut added.lines);
        }
        self.sheets.pages = done;
    }
}
