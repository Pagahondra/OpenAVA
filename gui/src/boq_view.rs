//! The LV: its table, the details of the selected row, sums and checks.

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, ComboBox, CursorIcon, Frame, Key, Layout, Margin, Panel, RichText,
    ScrollArea, Sense, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder, TableRow};
use openava_core::check::{Finding, Severity};
use openava_core::i18n::{Lang, Text};
use openava_core::model::{
    BoqTree, Entry, Item, ItemId, ItemKind, ItemNode, Note, NoteId, SectionId, SectionKind, SectionNode, TenderInfo,
};
use openava_core::{Quantity, format_percent};

use crate::app::{Action, OpenBoq, Scene, Selection};
use crate::dialogs::Dialog;
use crate::fields::{Field, ItemField, Look};
use crate::widgets::{self, PADDING};
use crate::{texts, theme};

const ROW_HEIGHT: f32 = 28.0;
/// The least the table needs to be readable.
const TABLE_WIDTH: f32 = 720.0;

#[derive(Debug, Default)]
pub struct BoqView {
    pub selected: Option<Selection>,
    /// To be scrolled into view.
    reveal: Option<Selection>,
    show_findings: bool,
}

impl BoqView {
    pub fn reveal(&mut self, selection: Selection) {
        self.selected = Some(selection);
        self.reveal = Some(selection);
    }

    /// Drops a selection that is no longer part of the LV.
    pub fn keep_valid(&mut self, tree: Option<&BoqTree>) {
        let valid = |selection: &Selection| {
            tree.is_some_and(|tree| match *selection {
                Selection::Section(id) => find_section(tree, id).is_some(),
                Selection::Item(id) => find_item(tree, id).is_some(),
                Selection::Note(id) => find_note(tree, id).is_some(),
            })
        };
        self.selected = self.selected.filter(valid);
        self.reveal = self.reveal.filter(valid);
    }

    /// The title that new positions go to: the selected one, or that of the selected position.
    pub fn target_section(&self, tree: &BoqTree) -> Option<SectionId> {
        match self.selected? {
            Selection::Section(id) => Some(id),
            Selection::Item(id) => find_item(tree, id).map(|node| node.item.section_id),
            Selection::Note(_) => None,
        }
    }
}

pub fn find_section(tree: &BoqTree, id: SectionId) -> Option<&SectionNode> {
    fn find(sections: &[SectionNode], id: SectionId) -> Option<&SectionNode> {
        sections.iter().find_map(|node| if node.section.id == id { Some(node) } else { find(&node.children, id) })
    }
    find(&tree.sections, id)
}

fn find_item(tree: &BoqTree, id: ItemId) -> Option<&ItemNode> {
    tree.items().into_iter().find(|node| node.item.id == id)
}

fn find_note(tree: &BoqTree, id: NoteId) -> Option<&Note> {
    fn find(entries: Vec<Entry<'_>>, id: NoteId) -> Option<&Note> {
        entries.into_iter().find_map(|entry| match entry {
            Entry::Note(note) => (note.id == id).then_some(note),
            Entry::Section(node) => find(node.entries(), id),
            Entry::Item(_) => None,
        })
    }
    find(tree.entries(), id)
}

/// A line of the table. Titles carry their level, counted from 0.
#[derive(Clone, Copy)]
enum Row<'a> {
    Section(&'a SectionNode, usize),
    Item(&'a ItemNode),
    Note(&'a Note),
}

impl Row<'_> {
    fn oz(&self) -> &str {
        match self {
            Self::Section(node, _) => &node.oz,
            Self::Item(node) => &node.oz,
            Self::Note(_) => "",
        }
    }

    fn selection(self) -> Selection {
        match self {
            Self::Section(node, _) => Selection::Section(node.section.id),
            Self::Item(node) => Selection::Item(node.item.id),
            Self::Note(note) => Selection::Note(note.id),
        }
    }
}

fn rows<'a>(entries: Vec<Entry<'a>>, level: usize, rows: &mut Vec<Row<'a>>) {
    for entry in entries {
        match entry {
            Entry::Note(note) => rows.push(Row::Note(note)),
            Entry::Item(node) => rows.push(Row::Item(node)),
            Entry::Section(node) => {
                rows.push(Row::Section(node, level));
                self::rows(node.entries(), level + 1, rows);
            }
        }
    }
}

pub fn show(ui: &mut Ui, project: &str, open: &OpenBoq, view: &mut BoqView, scene: &mut Scene<'_>) {
    let palette = theme::palette(ui);
    let bottom = Frame::new().fill(palette.desk).inner_margin(Margin::symmetric(12, 8));
    Panel::bottom("sums").frame(bottom).show(ui, |ui| {
        sums(ui, open, view, scene.lang);
        if view.show_findings && !open.findings.is_empty() {
            findings(ui, open, scene);
        }
    });
    let side = Frame::new().fill(palette.desk).inner_margin(PADDING);
    Panel::right("details")
        .default_size(300.0)
        .size_range(260.0..=560.0)
        .frame(side)
        .show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| details(ui, open, view, scene)));
    CentralPanel::default().frame(Frame::new().fill(palette.desk).inner_margin(PADDING)).show(ui, |ui| {
        header(ui, project, open, scene);
        match &open.tree.boq.tender {
            Some(tender) => locked_bar(ui, tender, scene.lang),
            None => toolbar(ui, open, view, scene),
        }
        ui.add_space(4.0);
        widgets::sheet(ui).show(ui, |ui| {
            if open.tree.sections.is_empty() {
                widgets::empty_state(ui, &open.tree.boq.title, texts::EMPTY_BOQ_HINT.get(scene.lang));
                ui.allocate_space(ui.available_size());
            } else {
                // In a narrow window the prices stay within reach by scrolling.
                ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
                    ui.set_width(ui.available_width().max(TABLE_WIDTH));
                    table(ui, open, view, scene);
                });
            }
        });
    });
}

fn header(ui: &mut Ui, project: &str, open: &OpenBoq, scene: &mut Scene<'_>) {
    let boq = &open.tree.boq;
    ui.label(RichText::new(project).small().color(theme::palette(ui).muted));
    egui::Sides::new().shrink_left().truncate().show(
        ui,
        |ui| ui.heading(format!("{}  {}", boq.name, boq.title)),
        |ui| {
            if ui.button(texts::DELETE_BOQ.get(scene.lang)).clicked() {
                scene.actions.push(Action::ask(Dialog::delete_boq(boq)));
            }
            if ui.button(texts::EDIT_BOQ.get(scene.lang)).clicked() {
                scene.actions.push(Action::ask(Dialog::edit_boq(boq, scene.lang)));
            }
            if widgets::primary(ui, texts::OFFER.get(scene.lang)).clicked() {
                scene.actions.push(Action::Offer(boq.id));
            }
        },
    );
}

/// In place of the tools: why there are none, and what matters about the tender.
fn locked_bar(ui: &mut Ui, tender: &TenderInfo, lang: Lang) {
    let fact = |name: Text, value: String| format!("{}: {value}", name.get(lang));
    let number = Some(tender.award_number.clone()).filter(|number| !number.is_empty());
    let facts = [
        Some(texts::LOCKED.get(lang).to_owned()),
        number.map(|number| fact(texts::AWARD_NUMBER, number)),
        widgets::opening(tender, lang).map(|opening| fact(texts::OPENING, opening)),
    ];
    let text = facts.into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
    ui.label(RichText::new(text).color(theme::palette(ui).muted));
}

fn toolbar(ui: &mut Ui, open: &OpenBoq, view: &BoqView, scene: &mut Scene<'_>) {
    let lang = scene.lang;
    let tree = &open.tree;
    let target = view.target_section(tree);
    let target_node = target.and_then(|id| find_section(tree, id));
    let has_lots = tree.sections.first().is_some_and(|node| node.section.kind == SectionKind::Lot);
    let need_title = texts::PICK_TITLE_FIRST.get(lang);
    let need_item = texts::PICK_ITEM_FIRST.get(lang);

    ui.horizontal_wrapped(|ui| {
        if ui.button(texts::ADD_TITLE.get(lang)).clicked() {
            // Next to the selected title; within the Los if that is what is selected.
            let parent = match target_node {
                Some(node) if node.section.kind == SectionKind::Lot => Some(node.section.id),
                Some(node) => node.section.parent_id,
                None if has_lots => tree.sections.last().map(|lot| lot.section.id),
                None => None,
            };
            scene.actions.push(Action::AddSection(parent, SectionKind::Title));
        }
        if widgets::button_if(ui, target.is_some(), texts::ADD_SUBTITLE.get(lang), "", need_title).clicked() {
            scene.actions.push(Action::AddSection(target, SectionKind::Title));
        }
        if (has_lots || tree.sections.is_empty()) && ui.button(texts::ADD_LOT.get(lang)).clicked() {
            scene.actions.push(Action::AddSection(None, SectionKind::Lot));
        }
        ui.separator();
        let add = texts::ADD_ITEM.get(lang);
        if widgets::button_if(ui, target.is_some(), add, &shortcut(ui, Key::N), need_title).clicked() {
            scene.actions.extend(target.map(Action::AddItem));
        }
        let insert = texts::FROM_CATALOG.get(lang);
        if widgets::button_if(ui, target.is_some(), insert, &shortcut(ui, Key::K), need_title).clicked() {
            scene.actions.extend(target.map(|id| Action::ask(Dialog::from_catalog(id))));
        }
        ui.separator();
        let item = match view.selected {
            Some(Selection::Item(id)) => Some(id),
            _ => None,
        };
        let copy = texts::DUPLICATE.get(lang);
        if widgets::button_if(ui, item.is_some(), copy, &shortcut(ui, Key::D), need_item).clicked() {
            scene.actions.extend(item.map(Action::Duplicate));
        }
        let delete = texts::DELETE.get(lang);
        let tip = texts::DELETE_TIP.get(lang);
        if widgets::button_if(ui, view.selected.is_some(), delete, tip, tip).clicked() {
            let dialog = match view.selected {
                Some(Selection::Item(id)) => find_item(tree, id).map(Dialog::delete_item),
                Some(Selection::Section(id)) => find_section(tree, id).map(Dialog::delete_section),
                Some(Selection::Note(_)) | None => None,
            };
            scene.actions.extend(dialog.map(Action::ask));
        }
        ui.separator();
        let export = ui.button(texts::EXPORT_TENDER.get(lang)).on_hover_text(texts::EXPORT_TENDER_TIP.get(lang));
        if export.clicked() {
            scene.actions.push(Action::ExportTender(tree.boq.id));
        }
    });
}

fn shortcut(ui: &Ui, key: Key) -> String {
    ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key))
}

fn table(ui: &mut Ui, open: &OpenBoq, view: &mut BoqView, scene: &mut Scene<'_>) {
    let lang = scene.lang;
    let mut lines = Vec::new();
    rows(open.tree.entries(), 0, &mut lines);
    let locked = open.tree.boq.tender.is_some();

    let digits = lines.iter().map(|row| row.oz().len()).max().unwrap_or(0);
    let oz_width = (digits as f32 * 7.5 + 28.0).max(80.0);

    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let mut table = TableBuilder::new(ui)
        .id_salt(open.tree.boq.id)
        // Clickable, but not a stop for the Tab key: that goes from field to field.
        .sense(Sense::CLICK)
        .cell_layout(Layout::left_to_right(Align::Center))
        .cell_margin(Margin::ZERO)
        .auto_shrink(false)
        .column(Column::initial(oz_width).at_least(70.0).resizable(true).clip(true))
        .column(Column::remainder().at_least(160.0).clip(true))
        .column(Column::initial(108.0).at_least(60.0).resizable(true).clip(true))
        .column(Column::initial(56.0).at_least(50.0).resizable(true).clip(true))
        .column(Column::initial(94.0).at_least(60.0).resizable(true).clip(true))
        .column(Column::initial(120.0).at_least(70.0).resizable(true).clip(true))
        .column(Column::exact(42.0));
    if let Some(wanted) = view.reveal.take()
        && let Some(index) = lines.iter().position(|row| row.selection() == wanted)
    {
        table = table.scroll_to_row(index, None);
    }

    let headings = [
        (texts::OZ, false),
        (texts::SHORT_TEXT, false),
        (texts::QUANTITY, true),
        (texts::UNIT, false),
        (texts::UNIT_PRICE, true),
        (texts::TOTAL, true),
        (texts::COST_GROUP_SHORT, false),
    ];
    table
        .header(ROW_HEIGHT, |mut row| {
            for (text, figure) in headings {
                row.col(|ui| {
                    let text = widgets::muted(ui, text.get(lang));
                    if figure { widgets::figures(ui, text) } else { widgets::plain(ui, text) }
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, lines.len(), |mut row| {
                let Some(&line) = lines.get(row.index()) else { return };
                let selected = view.selected == Some(line.selection());
                match line {
                    Row::Section(node, level) => section_row(&mut row, node, level, selected, locked, scene),
                    Row::Note(note) => note_row(&mut row, note, selected),
                    Row::Item(node) => {
                        let next = lines[row.index() + 1..].iter().find_map(|row| match row {
                            Row::Item(next) => Some(&next.item),
                            Row::Section(..) | Row::Note(_) => None,
                        });
                        item_row(&mut row, node, next, selected, locked, scene);
                    }
                }
                if row.response().on_hover_cursor(CursorIcon::Default).clicked() {
                    scene.actions.push(Action::Select(line.selection()));
                }
            });
        });
}

/// Fills a cell; together the cells of a row read as one band.
fn shade(ui: &Ui, color: Color32) {
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    let rect = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, color);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(1.0, line.color.gamma_multiply(0.5)));
}

/// A client's Vorbemerkung; its text is in the details.
fn note_row(row: &mut TableRow<'_, '_>, note: &Note, selected: bool) {
    for column in 0..7 {
        row.col(|ui| {
            let palette = theme::palette(ui);
            shade(ui, if selected { palette.accent_tint } else { palette.sheet });
            if column == 1 {
                let title = if note.title.is_empty() { note.text.lines().next().unwrap_or("…") } else { &note.title };
                widgets::plain(ui, RichText::new(title).italics().color(palette.muted));
            }
        });
    }
}

fn section_row(
    row: &mut TableRow<'_, '_>,
    node: &SectionNode,
    level: usize,
    selected: bool,
    locked: bool,
    scene: &mut Scene<'_>,
) {
    let section = &node.section;
    let kind = kind(section.kind).get(scene.lang);
    let strong = |text: &str| RichText::new(text).strong();
    let shade = move |ui: &mut Ui| {
        let palette = theme::palette(ui);
        let band = if level == 0 { palette.band } else { palette.band_light };
        shade(ui, if selected { palette.accent_tint } else { band });
    };
    row.col(|ui| {
        shade(ui);
        widgets::plain(ui, strong(&node.oz));
    });
    row.col(|ui| {
        shade(ui);
        if locked {
            return widgets::plain(ui, strong(&section.title));
        }
        let name = format!("{kind} {}", node.oz);
        let field = Field::SectionTitle(section.id);
        let response = scene.drafts.show(ui, field, Look::Cell, &name, &section.title);
        if response.gained_focus() {
            scene.actions.push(Action::Select(Selection::Section(section.id)));
        }
    });
    for _ in 0..3 {
        row.col(shade);
    }
    row.col(|ui| {
        shade(ui);
        widgets::figures(ui, strong(&node.sums().net.format(scene.lang)));
    });
    row.col(shade);
}

fn item_row(
    row: &mut TableRow<'_, '_>,
    node: &ItemNode,
    next: Option<&Item>,
    selected: bool,
    locked: bool,
    scene: &mut Scene<'_>,
) {
    let (item, lang) = (&node.item, scene.lang);
    let shade = move |ui: &mut Ui| {
        let palette = theme::palette(ui);
        shade(ui, if selected { palette.accent_tint } else { palette.sheet });
    };
    row.col(|ui| {
        shade(ui);
        let palette = theme::palette(ui);
        widgets::plain(ui, RichText::new(&node.oz).color(palette.muted));
        let kind = match item.kind {
            ItemKind::Normal => None,
            ItemKind::Optional | ItemKind::OptionalCounted => Some("B"),
            ItemKind::Alternative => Some("A"),
        };
        let kind = kind.map(|mark| (mark, item.kind.name(lang)));
        let surcharge = item.surcharge.map(|surcharge| ("Z", surcharge.on.name(lang)));
        for (mark, meaning) in kind.into_iter().chain(surcharge) {
            ui.add_space(6.0);
            ui.label(RichText::new(mark).strong().color(palette.accent)).on_hover_text(meaning);
        }
    });

    let price = match item.surcharge {
        Some(surcharge) => surcharge.percent.map(|percent| percent.format(lang)),
        None => item.unit_price.map(|price| price.format(lang)),
    };
    let price = price.unwrap_or_default();
    let (price_field, price_name) = price_field(item);
    let total = node.total().map(|total| total.format(lang)).unwrap_or_default();
    // As empty as the client left it.
    let blank = item.quantity_open && item.quantity == Quantity::ZERO;
    let quantity = if blank { String::new() } else { item.quantity.format(lang) };
    let cells = [
        (ItemField::ShortText, Look::Cell, texts::SHORT_TEXT, item.short_text.clone()),
        (ItemField::Quantity, Look::Figure, texts::QUANTITY, quantity),
        (ItemField::Unit, Look::Cell, texts::UNIT, item.unit.clone()),
        (price_field, Look::Figure, price_name, price),
    ];
    for (field, look, name, stored) in cells {
        row.col(|ui| {
            shade(ui);
            if let (ItemField::Quantity, true) = (field, item.surcharge.is_some()) {
                let base = format!("{} €", node.base.format(lang));
                let name = texts::SURCHARGE_BASE.get(lang);
                widgets::figures(ui, RichText::new(&base).color(theme::palette(ui).muted));
                ui.response().on_hover_text(format!("{name} {base}"));
                return;
            }
            if locked && !(field == price_field || field == ItemField::Quantity && item.quantity_open) {
                return if look == Look::Figure { widgets::figures(ui, stored) } else { widgets::plain(ui, stored) };
            }
            let name = format!("{} {}", name.get(lang), node.oz);
            let response = scene.drafts.show(ui, Field::Item(item.id, field), look, &name, &stored);
            if response.gained_focus() {
                scene.actions.push(Action::Select(Selection::Item(item.id)));
            }
            // Enter goes down the column, for filling in one price after the other.
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let next = next.filter(|_| !locked || field == price_field);
                let below = |next: &Item| if field == price_field { self::price_field(next).0 } else { field };
                scene.actions.extend(next.map(|next| Action::Edit(next.id, below(next))));
            }
        });
    }
    let (_, cell) = row.col(|ui| {
        shade(ui);
        if item.kind.counts() {
            widgets::figures(ui, total);
        } else if !total.is_empty() {
            widgets::figures(ui, RichText::new(format!("({total})")).color(theme::palette(ui).muted));
        }
    });
    if !item.kind.counts() {
        cell.on_hover_text(texts::NOT_IN_SUM.get(lang));
    }
    row.col(|ui| {
        shade(ui);
        if let Some(group) = item.cost_group {
            ui.add_space(6.0);
            ui.label(group.code().to_string()).on_hover_text(group.name());
        }
    });
}

/// What a person fills in: the unit price, or the percentage of a surcharge.
fn price_field(item: &Item) -> (ItemField, Text) {
    match item.surcharge {
        Some(_) => (ItemField::Percent, texts::SURCHARGE),
        None => (ItemField::UnitPrice, texts::UNIT_PRICE),
    }
}

fn kind(kind: SectionKind) -> Text {
    match kind {
        SectionKind::Lot => texts::LOT,
        SectionKind::Title => texts::TITLE,
    }
}

fn details(ui: &mut Ui, open: &OpenBoq, view: &BoqView, scene: &mut Scene<'_>) {
    let lang = scene.lang;
    match view.selected {
        Some(Selection::Item(id)) => {
            if let Some(node) = find_item(&open.tree, id) {
                item_details(ui, open, node, scene);
            }
        }
        Some(Selection::Section(id)) => {
            if let Some(node) = find_section(&open.tree, id) {
                let sums = node.sums();
                if !node.section.implied {
                    ui.label(RichText::new(format!("{} {}", kind(node.section.kind).get(lang), node.oz)).strong());
                }
                ui.label(&node.section.title);
                ui.add_space(6.0);
                ui.label(format!("{} {} €", texts::SUM.get(lang), sums.net.format(lang)));
                if sums.unpriced > 0 {
                    ui.label(RichText::new(unpriced(sums.unpriced, lang)).color(theme::palette(ui).warning));
                }
                section_findings(ui, open, &node.oz, lang);
            }
        }
        Some(Selection::Note(id)) => {
            if let Some(note) = find_note(&open.tree, id) {
                ui.label(RichText::new(&note.title).strong());
                ui.add_space(4.0);
                if !note.text.is_empty() {
                    widgets::read_only(ui, texts::LONG_TEXT.get(lang), &note.text);
                }
            }
        }
        None => {
            ui.label(RichText::new(texts::NOTHING_SELECTED.get(lang)).color(theme::palette(ui).muted));
        }
    }
}

fn section_findings(ui: &mut Ui, open: &OpenBoq, oz: &str, lang: Lang) {
    for finding in open.findings.iter().filter(|f| f.item_id.is_none() && f.oz == oz) {
        ui.label(RichText::new(finding.message(lang)).color(severity(finding, ui).1));
    }
}

fn item_details(ui: &mut Ui, open: &OpenBoq, node: &ItemNode, scene: &mut Scene<'_>) {
    let (item, lang) = (&node.item, scene.lang);
    ui.label(RichText::new(format!("Position {}", node.oz)).strong());
    for finding in open.findings.iter().filter(|f| f.item_id == Some(item.id)) {
        ui.label(RichText::new(finding.message(lang)).small().color(severity(finding, ui).1));
    }
    ui.add_space(4.0);

    let field = |ui: &mut Ui, scene: &mut Scene<'_>, field, look, name: Text, stored: &str| {
        widgets::caption(ui, name.get(lang));
        scene.drafts.show(ui, Field::Item(item.id, field), look, name.get(lang), stored);
        ui.add_space(4.0);
    };
    let locked = open.tree.boq.tender.is_some();
    if locked {
        widgets::read_only(ui, texts::SHORT_TEXT.get(lang), &item.short_text);
        ui.add_space(4.0);
        for gap in open.bidder_texts.get(&item.id).into_iter().flatten() {
            let name = format!("{} {}: {}", texts::BIDDER_TEXT.get(lang), gap.mark, gap.caption);
            let name = name.trim_end_matches([':', ' ']);
            widgets::caption(ui, name);
            scene.drafts.show(ui, Field::BidderText(item.id, gap.mark), Look::Line, name, &gap.value);
            ui.add_space(4.0);
        }
    } else {
        field(ui, scene, ItemField::Number, Look::Line, texts::NUMBER, &item.number);
        field(ui, scene, ItemField::ShortText, Look::Lines(2), texts::SHORT_TEXT, &item.short_text);
    }
    let caption = widgets::caption(ui, texts::ITEM_KIND.get(lang));
    if locked {
        ui.label(item.kind.name(lang));
    } else {
        let mut kind = item.kind;
        let combo = ComboBox::from_id_salt("kind").width(ui.available_width()).truncate();
        let combo = combo.selected_text(kind.name(lang)).show_ui(ui, |ui| {
            for choice in ItemKind::ALL {
                ui.selectable_value(&mut kind, choice, choice.name(lang));
            }
        });
        combo.response.labelled_by(caption.id);
        if kind != item.kind {
            scene.actions.push(Action::SetKind(item.id, kind));
        }
    }
    if let Some(base) = open.tree.base_of(item) {
        let text = format!("{} {} {}", texts::ALTERNATIVE_TO.get(lang), base.oz, base.item.short_text);
        ui.add(egui::Label::new(widgets::muted(ui, &text)).truncate());
    }
    if let Some(surcharge) = item.surcharge {
        ui.label(surcharge.on.name(lang));
        ui.label(format!("{} {} €", texts::SURCHARGE_BASE.get(lang), node.base.format(lang)));
    }
    ui.add_space(4.0);
    if let Some(group) = widgets::cost_group(ui, lang, item.cost_group) {
        scene.actions.push(Action::SetCostGroup(item.id, group));
    }
    ui.add_space(4.0);
    if item.catalog_entry_id.is_some() {
        widgets::caption(ui, texts::ORIGIN.get(lang));
        let price = item.catalog_price.map_or_else(|| "–".to_owned(), |price| format!("{} €", price.format(lang)));
        ui.label(format!("{}: {price}", texts::ORIGIN_CATALOG.get(lang)));
        ui.add_space(4.0);
    }
    if item.surcharge.is_none() && ui.button(texts::SAVE_TO_CATALOG.get(lang)).clicked() {
        scene.actions.push(Action::ask(Dialog::save_to_catalog(item.id)));
    }
    ui.add_space(4.0);
    // Last, because it can be pages long.
    if locked {
        widgets::read_only(ui, texts::LONG_TEXT.get(lang), &item.long_text);
    } else {
        field(ui, scene, ItemField::LongText, Look::Lines(10), texts::LONG_TEXT, &item.long_text);
    }
}

fn unpriced(count: usize, lang: Lang) -> String {
    format!("{count} {}", if count == 1 { texts::UNPRICED_ONE } else { texts::UNPRICED_MANY }.get(lang))
}

fn sums(ui: &mut Ui, open: &OpenBoq, view: &mut BoqView, lang: Lang) {
    let tree = &open.tree;
    let sums = tree.sums();
    egui::Sides::new().shrink_left().truncate().show(
        ui,
        |ui| {
            if open.findings.is_empty() {
                ui.label(RichText::new(texts::CHECK_FINE.get(lang)).color(theme::palette(ui).muted));
            } else {
                let text = format!("{}: {}", texts::CHECK.get(lang), summary(&open.findings, lang));
                if ui.add(Button::selectable(view.show_findings, text).frame_when_inactive(true)).clicked() {
                    view.show_findings = !view.show_findings;
                }
            }
            if sums.unpriced > 0 {
                ui.label(RichText::new(unpriced(sums.unpriced, lang)).color(theme::palette(ui).warning));
            }
        },
        |ui| {
            let muted = theme::palette(ui).muted;
            let rate = format_percent(tree.boq.vat_basis_points, lang);
            // From right to left.
            ui.label(RichText::new(format!("{} €", tree.gross().format(lang))).size(16.0).strong());
            ui.label(RichText::new(texts::GROSS.get(lang)).color(muted));
            ui.add_space(12.0);
            ui.label(format!("{} €", tree.vat().format(lang)));
            ui.label(RichText::new(format!("{} {rate} %", texts::VAT.get(lang))).color(muted));
            ui.add_space(12.0);
            ui.label(format!("{} €", sums.net.format(lang)));
            ui.label(RichText::new(texts::NET.get(lang)).color(muted));
        },
    );
}

/// "1 Fehler, 3 Warnungen"
fn summary(findings: &[Finding], lang: Lang) -> String {
    let kinds = [
        (Severity::Error, texts::ERROR_ONE, texts::ERROR_MANY),
        (Severity::Warning, texts::WARNING_ONE, texts::WARNING_MANY),
        (Severity::Hint, texts::HINT_ONE, texts::HINT_MANY),
    ];
    let count = |severity| findings.iter().filter(|f| f.code.severity() == severity).count();
    let parts = kinds.iter().filter_map(|&(severity, one, many)| match count(severity) {
        0 => None,
        1 => Some(format!("1 {}", one.get(lang))),
        n => Some(format!("{n} {}", many.get(lang))),
    });
    parts.collect::<Vec<_>>().join(", ")
}

fn severity(finding: &Finding, ui: &Ui) -> (Text, Color32) {
    let palette = theme::palette(ui);
    match finding.code.severity() {
        Severity::Error => (texts::ERROR_ONE, palette.error),
        Severity::Warning => (texts::WARNING_ONE, palette.warning),
        Severity::Hint => (texts::HINT_ONE, palette.muted),
    }
}

fn findings(ui: &mut Ui, open: &OpenBoq, scene: &mut Scene<'_>) {
    let mut lines = Vec::new();
    rows(open.tree.entries(), 0, &mut lines);
    let target = |finding: &Finding| match finding.item_id {
        Some(id) => Some(Selection::Item(id)),
        None => lines.iter().find_map(|row| match row {
            Row::Section(node, _) if node.oz == finding.oz => Some(row.selection()),
            _ => None,
        }),
    };
    widgets::sheet(ui).inner_margin(6).show(ui, |ui| {
        let height = ui.spacing().interact_size.y;
        let area = ScrollArea::vertical().max_height(150.0).min_scrolled_height(150.0).auto_shrink([false, true]);
        area.show_rows(ui, height, open.findings.len(), |ui, range| {
            for finding in &open.findings[range] {
                let (kind, color) = severity(finding, ui);
                let text = format!("{}  {}  {}", kind.get(scene.lang), finding.oz, finding.message(scene.lang));
                let button = Button::selectable(false, RichText::new(text).color(color)).truncate();
                if ui.add(button).clicked() {
                    scene.actions.extend(target(finding).map(Action::Reveal));
                }
            }
        });
    });
}
