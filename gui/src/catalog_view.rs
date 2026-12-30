//! The Leistungskatalog: search on the left, texts and prices of the selected entry on the right.

use eframe::egui::{
    Align, CentralPanel, CursorIcon, Frame, Grid, Layout, Panel, RichText, ScrollArea, Sense, TextEdit, Ui,
};
use egui_extras::{Column, TableBuilder};
use openava_core::i18n::{Lang, Text};
use openava_core::model::{CatalogEntry, CatalogEntryId, CatalogPrice, PriceSource};
use openava_core::{Result, Store, format_date};

use crate::app::{Action, Scene};
use crate::dialogs::Dialog;
use crate::fields::{EntryField, Field, Look};
use crate::widgets::{self, PADDING};
use crate::{texts, theme};

/// More hits than anybody reads; the search narrows them down.
pub const MAX_HITS: usize = 500;

#[derive(Debug, Default)]
pub struct CatalogView {
    query: String,
    hits: Vec<CatalogEntry>,
    selected: Option<CatalogEntryId>,
    /// The selected entry with its prices, even when the search does not list it.
    details: Option<(CatalogEntry, Vec<CatalogPrice>)>,
}

impl CatalogView {
    pub fn select(&mut self, id: CatalogEntryId) {
        self.selected = Some(id);
    }

    pub fn is_selected(&self, id: CatalogEntryId) -> bool {
        self.selected == Some(id)
    }

    pub fn read(&mut self, store: &Store) -> Result<()> {
        self.hits = store.search_catalog(&self.query, MAX_HITS)?;
        self.details = match self.selected {
            Some(id) => match store.catalog_entry(id) {
                Err(openava_core::Error::NotFound(_)) => None,
                entry => Some((entry?, store.catalog_prices(id)?)),
            },
            None => None,
        };
        self.selected = self.details.as_ref().map(|(entry, _)| entry.id);
        Ok(())
    }
}

pub fn source(source: PriceSource) -> Text {
    match source {
        PriceSource::Calculation => texts::SOURCE_CALCULATION,
        PriceSource::Supplier => texts::SOURCE_SUPPLIER,
        PriceSource::Offer => texts::SOURCE_OFFER,
        PriceSource::Other => texts::SOURCE_OTHER,
    }
}

pub fn show(ui: &mut Ui, view: &mut CatalogView, scene: &mut Scene<'_>) {
    let desk = Frame::new().fill(theme::palette(ui).desk).inner_margin(PADDING);
    Panel::right("entry").default_size(400.0).size_range(300.0..=640.0).frame(desk).show(ui, |ui| {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match &view.details {
            Some((entry, prices)) => details(ui, entry, prices, scene),
            None => {
                let text = texts::ENTRY_NOT_SELECTED.get(scene.lang);
                ui.label(RichText::new(text).color(theme::palette(ui).muted));
            }
        });
    });
    CentralPanel::default().frame(desk).show(ui, |ui| {
        ui.heading(texts::TAB_CATALOG.get(scene.lang));
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut view.query)
                .hint_text(texts::SEARCH_HINT.get(scene.lang))
                .desired_width((ui.available_width() - 200.0).clamp(120.0, 420.0));
            let search = ui.add(edit);
            ui.ctx().accesskit_node_builder(search.id, |node| node.set_label(texts::SEARCH.get(scene.lang)));
            if search.changed() {
                scene.actions.push(Action::Search);
            }
            if ui.button(texts::ADD_ENTRY.get(scene.lang)).clicked() {
                scene.actions.push(Action::ask(Dialog::new_entry()));
            }
            let entry = view.details.as_ref().map(|(entry, _)| entry);
            let why_not = texts::PICK_ENTRY_FIRST.get(scene.lang);
            if widgets::button_if(ui, entry.is_some(), texts::DELETE.get(scene.lang), "", why_not).clicked() {
                scene.actions.extend(entry.map(|entry| Action::ask(Dialog::delete_entry(entry))));
            }
        });
        ui.add_space(4.0);
        widgets::sheet(ui).show(ui, |ui| {
            if view.hits.is_empty() {
                let (title, hint) = if view.query.trim().is_empty() {
                    (texts::NO_ENTRIES, texts::NO_ENTRIES_HINT)
                } else {
                    (texts::NOTHING_FOUND, texts::SEARCH_HINT)
                };
                widgets::empty_state(ui, title.get(scene.lang), hint.get(scene.lang));
                ui.allocate_space(ui.available_size());
            } else {
                table(ui, view, scene);
            }
        });
    });
}

fn table(ui: &mut Ui, view: &CatalogView, scene: &mut Scene<'_>) {
    let lang = scene.lang;
    TableBuilder::new(ui)
        .striped(true)
        .sense(Sense::CLICK)
        .cell_layout(Layout::left_to_right(Align::Center))
        .auto_shrink(false)
        .column(Column::remainder().at_least(160.0).clip(true))
        .column(Column::initial(60.0).resizable(true).clip(true))
        .column(Column::initial(110.0).resizable(true).clip(true))
        .column(Column::initial(100.0).at_least(60.0).clip(true))
        .header(28.0, |mut row| {
            for text in [texts::SHORT_TEXT, texts::UNIT, texts::TRADE] {
                row.col(|ui| widgets::plain(ui, widgets::muted(ui, text.get(lang))));
            }
            row.col(|ui| widgets::figures(ui, widgets::muted(ui, texts::UNIT_PRICE.get(lang))));
        })
        .body(|body| {
            body.rows(28.0, view.hits.len(), |mut row| {
                let Some(entry) = view.hits.get(row.index()) else { return };
                row.set_selected(view.is_selected(entry.id));
                let price = entry.price.map_or_else(|| "–".to_owned(), |price| price.format(lang));
                for text in [&entry.short_text, &entry.unit, &entry.trade] {
                    row.col(|ui| widgets::plain(ui, text));
                }
                row.col(|ui| widgets::figures(ui, &price));
                if row.response().on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    scene.actions.push(Action::SelectEntry(entry.id));
                }
            });
        });
}

fn details(ui: &mut Ui, entry: &CatalogEntry, prices: &[CatalogPrice], scene: &mut Scene<'_>) {
    let lang = scene.lang;
    let field = |ui: &mut Ui, scene: &mut Scene<'_>, field, look, name: Text, stored: &str| {
        widgets::caption(ui, name.get(lang));
        scene.drafts.show(ui, Field::Entry(entry.id, field), look, name.get(lang), stored);
        ui.add_space(4.0);
    };
    field(ui, scene, EntryField::ShortText, Look::Lines(2), texts::SHORT_TEXT, &entry.short_text);
    field(ui, scene, EntryField::Unit, Look::Line, texts::UNIT, &entry.unit);
    field(ui, scene, EntryField::Trade, Look::Line, texts::TRADE, &entry.trade);
    if let Some(group) = widgets::cost_group(ui, lang, entry.cost_group) {
        scene.actions.push(Action::SetEntryCostGroup(entry.id, group));
    }

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(texts::PRICES.get(lang)).strong());
        if ui.button(texts::ADD_PRICE.get(lang)).clicked() {
            scene.actions.push(Action::ask(Dialog::new_price(entry.id)));
        }
    });
    if prices.is_empty() {
        ui.label(RichText::new(texts::NO_PRICES.get(lang)).color(theme::palette(ui).muted));
    }
    price_list(ui, prices, lang, scene);

    ui.add_space(12.0);
    // Last, because it can be pages long.
    field(ui, scene, EntryField::LongText, Look::Lines(8), texts::LONG_TEXT, &entry.long_text);
    ui.label(RichText::new(texts::PLACEHOLDER_HINT.get(lang)).small().color(theme::palette(ui).muted));
}

fn price_list(ui: &mut Ui, prices: &[CatalogPrice], lang: Lang, scene: &mut Scene<'_>) {
    Grid::new("prices").num_columns(4).striped(true).show(ui, |ui| {
        for price in prices {
            let date = format_date(&price.valid_from, lang);
            ui.label(&date);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} €", price.price.format(lang))).strong());
            });
            let source = ui.label(source(price.source).get(lang));
            if !price.note.is_empty() {
                source.on_hover_text(&price.note);
            }
            let delete = ui.small_button("×").on_hover_text(texts::DELETE_PRICE.get(lang));
            let name = format!("{} {date}", texts::DELETE_PRICE.get(lang));
            ui.ctx().accesskit_node_builder(delete.id, |node| node.set_label(name));
            if delete.clicked() {
                scene.actions.push(Action::ask(Dialog::delete_price(price, lang)));
            }
            ui.end_row();
        }
    });
}
