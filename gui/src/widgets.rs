//! Small pieces used in several places.

use eframe::egui::containers::menu::{MenuButton, MenuConfig};
use eframe::egui::{
    self, Align, Align2, Button, Frame, Id, Layout, Margin, PopupCloseBehavior, Response, RichText, ScrollArea,
    TextEdit, Ui,
};
use openava_core::din276::{self, CostGroup};
use openava_core::format_date;
use openava_core::i18n::Lang;
use openava_core::model::TenderInfo;

use crate::{texts, theme};

/// The one button of a view that does the main thing.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let palette = theme::palette(ui);
    ui.add(Button::new(RichText::new(text).color(palette.on_accent)).fill(palette.accent))
}

/// A button that can be out of reach and then says why.
pub fn button_if(ui: &mut Ui, enabled: bool, text: &str, tip: &str, why_not: &str) -> Response {
    let response = ui.add_enabled(enabled, Button::new(text)).on_disabled_hover_text(why_not);
    if tip.is_empty() { response } else { response.on_hover_text(tip) }
}

/// The caption above a field.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    ui.label(muted(ui, text))
}

/// A field of a dialog with its caption.
pub fn input(ui: &mut Ui, label: &str, hint: &str, text: &mut String) -> Response {
    let caption = caption(ui, label);
    let edit =
        TextEdit::singleline(text).hint_text(hint.to_owned()).align(Align2::LEFT_CENTER).desired_width(f32::INFINITY);
    ui.add(edit).labelled_by(caption.id)
}

/// A field for several lines with its caption.
pub fn area(ui: &mut Ui, label: &str, rows: usize, text: &mut String) -> Response {
    let caption = caption(ui, label);
    let edit = TextEdit::multiline(text).desired_rows(rows).desired_width(f32::INFINITY);
    ui.add(edit).labelled_by(caption.id)
}

pub fn muted(ui: &Ui, text: &str) -> RichText {
    RichText::new(text).small().color(theme::palette(ui).muted)
}

/// Text in a table cell.
pub fn plain(ui: &mut Ui, text: impl Into<egui::WidgetText>) {
    ui.add_space(6.0);
    ui.add(egui::Label::new(text).truncate());
}

/// When the offers are opened, as people write it.
pub fn opening(info: &TenderInfo, lang: Lang) -> Option<String> {
    let date = format_date(info.opening.as_ref()?, lang);
    Some(match &info.opening_time {
        Some(time) if lang == Lang::De => format!("{date}, {time} Uhr"),
        Some(time) => format!("{date}, {time}"),
        None => date,
    })
}

/// Text to read and copy, but not to change.
pub fn read_only(ui: &mut Ui, name: &str, mut text: &str) {
    let caption = caption(ui, name);
    let frame = Frame::new().fill(theme::palette(ui).sheet).inner_margin(Margin::symmetric(6, 4)).corner_radius(3);
    let edit = TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).frame(frame);
    ui.add(edit).labelled_by(caption.id);
}

/// Figures end at the same place as those in fields.
pub fn figures(ui: &mut Ui, text: impl Into<egui::WidgetText>) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(6.0);
        ui.add(egui::Label::new(text).truncate());
    });
}

/// A white area with a border, the place for content.
pub fn sheet(ui: &Ui) -> Frame {
    let palette = theme::palette(ui);
    Frame::new().fill(palette.sheet).stroke(egui::Stroke::new(1.0, palette.border)).corner_radius(6)
}

/// A message in the middle of an empty area.
pub fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    ui.add_space((ui.available_height() * 0.35).max(12.0));
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(17.0));
        ui.label(RichText::new(hint).color(theme::palette(ui).muted));
    });
}

/// Shows the cost group and lets one pick another. Returns the new choice.
pub fn cost_group(ui: &mut Ui, lang: Lang, current: Option<CostGroup>) -> Option<Option<CostGroup>> {
    caption(ui, texts::COST_GROUP.get(lang));
    let shown: String = current.map_or_else(|| texts::NO_COST_GROUP.get(lang).to_owned(), describe);
    let mut choice = None;
    let config = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let button = Button::new(shown.as_str()).truncate().min_size(egui::vec2(ui.available_width(), 0.0));
    let (response, _) = MenuButton::from_button(button).config(config).ui(ui, |ui| {
        ui.set_width(380.0);
        let memory = Id::unique("cost group search");
        let mut query: String = ui.data(|d| d.get_temp(memory)).unwrap_or_default();
        let hint = texts::SEARCH_COST_GROUP.get(lang);
        let search = ui.add(TextEdit::singleline(&mut query).hint_text(hint).desired_width(f32::INFINITY));
        ui.ctx().accesskit_node_builder(search.id, |node| node.set_label(hint));
        if ui.memory(|m| m.focused().is_none()) {
            search.request_focus();
        }
        ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                if query.is_empty() && ui.selectable_label(current.is_none(), texts::NO_COST_GROUP.get(lang)).clicked()
                {
                    choice = Some(None);
                }
                let groups = if query.trim().is_empty() { din276::all().collect() } else { din276::search(&query) };
                for group in groups {
                    if ui.selectable_label(current == Some(group), describe(group)).clicked() {
                        choice = Some(Some(group));
                    }
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(memory, if choice.is_some() { String::new() } else { query }));
        if choice.is_some() {
            ui.close();
        }
    });
    let name = format!("{}: {shown}", texts::COST_GROUP.get(lang));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
    choice
}

fn describe(group: CostGroup) -> String {
    format!("{} {}", group.code(), group.name())
}

/// Space around the content of side panels and bars.
pub const PADDING: Margin = Margin::same(12);
