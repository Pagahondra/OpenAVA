//! Fields that store themselves. While someone types, the text is a draft; as soon as the field
//! is left, it goes to the database. What the core refuses stays visible, in red, until it is
//! corrected or given up with Escape.

use std::collections::HashMap;

use eframe::egui::{self, Align2, Frame, Id, Key, Margin, Response, Stroke, TextEdit, Ui, text::CCursor};
use openava_core::model::{CatalogEntryId, ItemId, SectionId};

use crate::theme;

/// What a field belongs to and what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    SectionTitle(SectionId),
    Item(ItemId, ItemField),
    /// A gap in the text of a client's position, by its number.
    BidderText(ItemId, u32),
    Entry(CatalogEntryId, EntryField),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemField {
    Number,
    ShortText,
    LongText,
    Quantity,
    Unit,
    UnitPrice,
    /// In place of the unit price of a Zuschlagsposition.
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryField {
    ShortText,
    LongText,
    Unit,
    Trade,
}

/// The same field can be shown in the table and in the details.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Without a frame until it is used, as in a spreadsheet.
    Cell,
    /// Like `Cell`, for figures.
    Figure,
    Line,
    Lines(usize),
}

#[derive(Debug)]
struct Draft {
    text: String,
    /// The widget being typed in.
    widget: Id,
    /// Why the core did not take it.
    error: Option<String>,
}

#[derive(Debug, Default)]
pub struct Drafts {
    drafts: HashMap<Field, Draft>,
    /// The field that is to get the cursor, and for how many more frames it may take to appear.
    focus: Option<(Field, u8)>,
}

impl Drafts {
    /// Puts the cursor into a table cell as soon as it is on screen.
    pub fn focus(&mut self, field: Field) {
        self.focus = Some((field, 60));
    }

    /// To be called once per frame. True as long as the field has not appeared.
    pub fn is_focus_pending(&mut self) -> bool {
        self.focus = self.focus.and_then(|(field, frames)| Some((field, frames.checked_sub(1)?)));
        self.focus.is_some()
    }

    /// Takes the texts to be stored: of all fields that are no longer typed in, or of every field.
    /// Refused ones are not tried again until they change.
    pub fn take(&mut self, except: Option<Id>) -> Vec<(Field, String)> {
        let ready = |draft: &Draft| draft.error.is_none() && Some(draft.widget) != except;
        let fields: Vec<Field> = self.drafts.iter().filter(|(_, d)| ready(d)).map(|(&f, _)| f).collect();
        fields.into_iter().filter_map(|field| self.drafts.remove(&field).map(|d| (field, d.text))).collect()
    }

    pub fn refuse(&mut self, field: Field, text: String, error: String) {
        self.drafts.insert(field, Draft { text, widget: Id::NULL, error: Some(error) });
    }

    /// Forgets refused texts of things that no longer exist.
    pub fn retain(&mut self, exists: impl Fn(Field) -> bool) {
        self.drafts.retain(|&field, _| exists(field));
    }

    /// Shows a field. `name` is what a screen reader says.
    pub fn show(&mut self, ui: &mut Ui, field: Field, look: Look, name: &str, stored: &str) -> Response {
        let widget = Id::unique((field, look));
        let draft = self.drafts.get(&field);
        let error = draft.and_then(|d| d.error.clone());
        let mut text = draft.map_or_else(|| stored.to_owned(), |d| d.text.clone());
        let focused = ui.memory(|m| m.has_focus(widget));

        let edit = match look {
            Look::Lines(rows) => TextEdit::multiline(&mut text).desired_rows(rows),
            _ => TextEdit::singleline(&mut text),
        };
        let mut edit = edit.id(widget).desired_width(f32::INFINITY);
        match look {
            Look::Figure => edit = edit.align(Align2::RIGHT_CENTER),
            Look::Cell | Look::Line => edit = edit.align(Align2::LEFT_CENTER),
            Look::Lines(_) => {}
        }
        let palette = theme::palette(ui);
        if error.is_some() {
            let stroke = Stroke::new(1.0, palette.error);
            let frame = Frame::new().fill(palette.error_tint).stroke(stroke).corner_radius(3);
            edit = edit.text_color(palette.error).frame(frame.inner_margin(Margin::symmetric(6, 3)));
        } else if matches!(look, Look::Cell | Look::Figure) && !focused {
            edit = edit.frame(Frame::new().inner_margin(Margin::symmetric(6, 3)));
        }
        let output = edit.show(ui);
        let cut_off = output.galley.size().x > output.response.response.rect.width() - 12.0;
        let mut response = output.response.response;

        let wanted = matches!(look, Look::Cell | Look::Figure) && self.focus.is_some_and(|(f, _)| f == field);
        if wanted {
            self.focus = None;
            response.request_focus();
        }
        // Whoever arrives by keyboard replaces the content; a click places the cursor.
        let by_mouse = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
        if wanted || (response.gained_focus() && !by_mouse && !matches!(look, Look::Lines(_))) {
            select_all(ui, widget, &text);
        }

        // egui takes the focus away before the field sees the key.
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drafts.remove(&field);
        } else if response.changed() {
            self.drafts.insert(field, Draft { text, widget, error: None });
        }
        if let Some(error) = error {
            response = response.on_hover_text(error);
        } else if cut_off && !focused && !matches!(look, Look::Lines(_)) {
            response = response.on_hover_text(stored);
        }
        ui.ctx().accesskit_node_builder(widget, |node| node.set_label(name));
        response
    }
}

fn select_all(ui: &Ui, widget: Id, text: &str) {
    let mut state = TextEdit::load_state(ui.ctx(), widget).unwrap_or_default();
    let all = egui::text::CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), widget);
}
