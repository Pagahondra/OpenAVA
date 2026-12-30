//! The window: what is open and selected, and how the inputs reach the core.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{self, Align, Button, CentralPanel, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, Ui};
use openava_core::check::Finding;
use openava_core::din276::CostGroup;
use openava_core::gaeb;
use openava_core::i18n::{Lang, Text};
use openava_core::model::{
    BidderText, Boq, BoqId, BoqTree, CatalogEntryId, CatalogText, ItemId, ItemKind, ItemPatch, NewItem, NoteId,
    Project, SectionId, SectionKind,
};
use openava_core::{BACKUP_ENDING, Error, Percent, Quantity, Result, Store, UnitPrice};

use crate::boq_view::{self, BoqView};
use crate::catalog_view::{self, CatalogView};
use crate::dialogs::{Answer, Dialog, OpenDialog};
use crate::fields::{Drafts, EntryField, Field, ItemField};
use crate::files::{self, Chooser, FileKind, Request};
use crate::widgets::{self, PADDING};
use crate::{texts, theme};

/// How often to look for changes made by another process, in seconds.
const LOOK_EVERY: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Boq,
    Catalog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Section(SectionId),
    Item(ItemId),
    Note(NoteId),
}

/// What a click asks for. Views collect these while they draw; they are carried out afterwards.
#[derive(Debug)]
pub enum Action {
    Tab(Tab),
    Open(BoqId),
    Select(Selection),
    /// Selects a position and puts the cursor into one of its fields.
    Edit(ItemId, ItemField),
    /// Selects something and brings it into view.
    Reveal(Selection),
    AddSection(Option<SectionId>, SectionKind),
    AddItem(SectionId),
    Duplicate(ItemId),
    SetCostGroup(ItemId, Option<CostGroup>),
    SetKind(ItemId, ItemKind),
    SelectEntry(CatalogEntryId),
    SetEntryCostGroup(CatalogEntryId, Option<CostGroup>),
    Search,
    Ask(Box<Dialog>),
    Company,
    Offer(BoqId),
    /// Saves an LV of one's own as X83.
    ExportTender(BoqId),
    /// Asks for a client's GAEB file.
    Import,
    /// Saves all data in one file.
    BackUp,
    /// Asks for such a file.
    Restore,
}

impl Action {
    pub fn ask(dialog: Dialog) -> Self {
        Self::Ask(Box::new(dialog))
    }
}

/// The LV on screen, as last read from the database.
#[derive(Debug)]
pub struct OpenBoq {
    pub tree: BoqTree,
    pub findings: Vec<Finding>,
    /// The gaps in a client's texts.
    pub bidder_texts: HashMap<ItemId, Vec<BidderText>>,
}

/// What every view needs while drawing.
pub struct Scene<'a> {
    pub lang: Lang,
    pub drafts: &'a mut Drafts,
    pub actions: &'a mut Vec<Action>,
}

pub struct App {
    store: Store,
    lang: Lang,
    tab: Tab,
    projects: Vec<(Project, Vec<Boq>)>,
    open: Option<OpenBoq>,
    boq_view: BoqView,
    catalog_view: CatalogView,
    drafts: Drafts,
    dialog: Option<OpenDialog>,
    /// The last thing that went wrong.
    notice: Option<String>,
    /// What has worked, such as where the last file went.
    done: Option<(Text, String)>,
    chooser: Chooser,
    /// A file dialog to be opened.
    request: Option<Request>,
    /// An open file dialog and what it is for.
    waiting: Option<(Receiver<Option<PathBuf>>, Request)>,
    /// To be written once it is known where.
    file: Vec<u8>,
    data_version: i64,
    last_look: f64,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, store: Store) -> Self {
        theme::apply(&cc.egui_ctx);
        let remembered = |key| cc.storage.and_then(|storage| storage.get_string(key));
        let mut app = Self {
            store,
            lang: if remembered("language").as_deref() == Some("en") { Lang::En } else { Lang::De },
            tab: Tab::Boq,
            projects: Vec::new(),
            open: None,
            boq_view: BoqView::default(),
            catalog_view: CatalogView::default(),
            drafts: Drafts::default(),
            dialog: None,
            notice: None,
            done: None,
            chooser: Box::new(files::system_dialog),
            request: None,
            waiting: None,
            file: Vec::new(),
            data_version: 0,
            last_look: 0.0,
        };
        let last = remembered("boq").and_then(|id| id.parse().ok()).map(BoqId);
        let result = app.look_for_changes().and_then(|()| app.read_all(last));
        app.report(result);
        app
    }

    /// The database, for looking at the result from outside.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Texts and numbers change at once; what is being typed is stored first.
    pub fn set_language(&mut self, lang: Lang) {
        if self.store_drafts(None) {
            self.lang = lang;
        }
    }

    fn report<T>(&mut self, result: Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.notice = Some(error.message(self.lang));
                None
            }
        }
    }

    /// Reads everything on screen again. Shows `boq` if it exists, else the first LV there is.
    fn read_all(&mut self, boq: Option<BoqId>) -> Result<()> {
        self.projects.clear();
        for project in self.store.projects()? {
            let boqs = self.store.boqs(project.id)?;
            self.projects.push((project, boqs));
        }
        let mut all = self.projects.iter().flat_map(|(_, boqs)| boqs).map(|b| b.id);
        let shown = all.clone().find(|&id| Some(id) == boq).or_else(|| all.next());

        self.open = match shown {
            Some(id) => Some(OpenBoq {
                tree: self.store.boq_tree(id)?,
                findings: self.store.check_boq(id)?,
                bidder_texts: self.store.bidder_texts(id)?,
            }),
            None => None,
        };
        self.catalog_view.read(&self.store)?;
        self.boq_view.keep_valid(self.open.as_ref().map(|open| &open.tree));
        let (open, catalog) = (&self.open, &self.catalog_view);
        self.drafts.retain(|field| match field {
            Field::Entry(id, _) => catalog.is_selected(id),
            Field::Item(id, _) | Field::BidderText(id, _) => {
                open.as_ref().is_some_and(|o| o.tree.items().iter().any(|i| i.item.id == id))
            }
            Field::SectionTitle(id) => open.as_ref().is_some_and(|o| boq_view::find_section(&o.tree, id).is_some()),
        });
        Ok(())
    }

    fn open_id(&self) -> Option<BoqId> {
        self.open.as_ref().map(|open| open.tree.boq.id)
    }

    /// Reads again if the assistant or a second window has changed something.
    fn look_for_changes(&mut self) -> Result<()> {
        let version = self.store.data_version()?;
        if version != self.data_version {
            self.data_version = version;
            self.read_all(self.open_id())?;
        }
        Ok(())
    }

    /// Stores what was typed. False if the core refused something.
    fn store_drafts(&mut self, except: Option<Id>) -> bool {
        let drafts = self.drafts.take(except);
        if drafts.is_empty() {
            return true;
        }
        let mut refused = Vec::new();
        for (field, text) in drafts {
            if let Err(error) = self.store_field(field, &text) {
                refused.push((field, text, error.message(self.lang)));
            }
        }
        let all_stored = refused.is_empty();
        self.notice = refused.last().map(|(_, _, message)| message.clone());
        let result = self.read_all(self.open_id());
        for (field, text, message) in refused {
            self.drafts.refuse(field, text, message);
        }
        self.report(result);
        all_stored
    }

    fn store_field(&mut self, field: Field, text: &str) -> Result<()> {
        let owned = || Some(text.to_owned());
        match field {
            Field::SectionTitle(id) => self.store.rename_section(id, text).map(|_| ()),
            Field::BidderText(id, mark) => self.store.fill_in(id, mark, text),
            Field::Item(id, field) => {
                let empty = text.trim().is_empty();
                let mut patch = ItemPatch::default();
                match field {
                    ItemField::Number => patch.number = owned(),
                    ItemField::ShortText => patch.short_text = owned(),
                    ItemField::LongText => patch.long_text = owned(),
                    ItemField::Unit => patch.unit = owned(),
                    ItemField::Quantity if empty => patch.quantity = Some(Quantity::ZERO),
                    ItemField::Quantity => patch.quantity = Some(Quantity::parse_in(text, self.lang)?),
                    ItemField::UnitPrice if empty => patch.unit_price = Some(None),
                    ItemField::UnitPrice => patch.unit_price = Some(Some(UnitPrice::parse_in(text, self.lang)?)),
                    ItemField::Percent if empty => patch.percent = Some(None),
                    ItemField::Percent => patch.percent = Some(Some(Percent::parse_in(text, self.lang)?)),
                }
                self.store.update_item(id, &patch).map(|_| ())
            }
            Field::Entry(id, field) => self.change_entry(id, |entry| match field {
                EntryField::ShortText => entry.short_text = text.to_owned(),
                EntryField::LongText => entry.long_text = text.to_owned(),
                EntryField::Unit => entry.unit = text.to_owned(),
                EntryField::Trade => entry.trade = text.to_owned(),
            }),
        }
    }

    fn change_entry(&mut self, id: CatalogEntryId, change: impl FnOnce(&mut CatalogText)) -> Result<()> {
        let entry = self.store.catalog_entry(id)?;
        let mut text = CatalogText {
            short_text: entry.short_text,
            long_text: entry.long_text,
            unit: entry.unit,
            trade: entry.trade,
            cost_group: entry.cost_group,
        };
        change(&mut text);
        self.store.update_catalog_entry(id, &text).map(|_| ())
    }

    fn carry_out(&mut self, actions: Vec<Action>) {
        for action in actions {
            // First what was typed: the action may need it, or take its field off the screen.
            let moves_only = matches!(action, Action::Select(_) | Action::Edit(..));
            if !self.store_drafts(None) && !moves_only {
                return;
            }
            let result = self.perform(action);
            if self.report(result).is_none() {
                return;
            }
        }
    }

    fn perform(&mut self, action: Action) -> Result<()> {
        let mut shown = self.open_id();
        match action {
            Action::Tab(tab) => self.tab = tab,
            Action::Open(id) => {
                self.tab = Tab::Boq;
                shown = Some(id);
            }
            Action::Select(selection) => {
                self.boq_view.selected = Some(selection);
                return Ok(());
            }
            Action::Edit(id, field) => {
                self.edit(id, field);
                return Ok(());
            }
            Action::Reveal(selection) => {
                self.boq_view.reveal(selection);
                return Ok(());
            }
            Action::AddSection(parent, kind) => {
                let Some(boq) = shown else { return Ok(()) };
                let name = if kind == SectionKind::Lot { texts::NEW_LOT_NAME } else { texts::NEW_TITLE_NAME };
                let id = self.store.add_section(boq, parent, kind, None, name.get(self.lang))?.id;
                self.boq_view.reveal(Selection::Section(id));
                self.drafts.focus(Field::SectionTitle(id));
            }
            Action::AddItem(section) => {
                let id = self.store.add_item(section, &NewItem::default())?.id;
                self.edit(id, ItemField::ShortText);
            }
            Action::Duplicate(id) => {
                let id = self.store.duplicate_item(id)?.id;
                self.edit(id, ItemField::ShortText);
            }
            Action::SetCostGroup(id, group) => {
                self.store.update_item(id, &ItemPatch { cost_group: Some(group), ..ItemPatch::default() })?;
            }
            Action::SetKind(id, kind) => {
                self.store.update_item(id, &ItemPatch { kind: Some(kind), ..ItemPatch::default() })?;
            }
            Action::SelectEntry(id) => self.catalog_view.select(id),
            Action::SetEntryCostGroup(id, group) => self.change_entry(id, |entry| entry.cost_group = group)?,
            Action::Search => {}
            Action::Import => {
                self.request = Some(Request::OpenTender);
                return Ok(());
            }
            Action::BackUp => {
                self.done = None;
                self.notice = None;
                self.request = Some(Request::SaveBackup(format!("OpenAVA {}.{BACKUP_ENDING}", self.store.today()?)));
                return Ok(());
            }
            Action::Restore => {
                self.done = None;
                self.request = Some(Request::OpenBackup);
                return Ok(());
            }
            Action::Company => {
                self.dialog = Some(OpenDialog::new(Dialog::company(&self.store, None)?, &self.store)?);
                return Ok(());
            }
            Action::Offer(boq) => {
                self.done = None;
                self.dialog = Some(OpenDialog::new(Dialog::offer(&self.store, boq, self.lang)?, &self.store)?);
                return Ok(());
            }
            Action::ExportTender(boq) => {
                self.done = None;
                self.notice = None;
                self.file = gaeb::tender_x83(&self.store, boq)?;
                let Boq { name, title, .. } = self.store.boq(boq)?;
                let name = files::name(&format!("{name} {title}"), FileKind::X83);
                self.request = Some(Request::Save(FileKind::X83, name));
                return Ok(());
            }
            Action::Ask(dialog) => {
                self.dialog = Some(OpenDialog::new(*dialog, &self.store)?);
                return Ok(());
            }
        }
        self.notice = None;
        self.read_all(shown)
    }

    fn edit(&mut self, id: ItemId, field: ItemField) {
        self.boq_view.reveal(Selection::Item(id));
        self.drafts.focus(Field::Item(id, field));
    }

    fn show_dialog(&mut self, ui: &Ui) {
        let Some(dialog) = &mut self.dialog else { return };
        match dialog.show(ui.ctx(), &self.store, self.lang) {
            Answer::Open => {}
            Answer::Cancel => self.dialog = None,
            Answer::ChooseLogo => self.request = Some(Request::OpenPicture),
            answer => match dialog.confirm(&mut self.store, self.lang, answer) {
                Err(error) => dialog.error = Some(error.message(self.lang)),
                Ok(done) => {
                    self.dialog = None;
                    self.notice = None;
                    if let Some((kind, name, file)) = done.file {
                        self.request = Some(Request::Save(kind, name));
                        self.file = file;
                    }
                    if let Some(kept) = done.restored {
                        // The same numbers may belong to something else now.
                        self.boq_view = BoqView::default();
                        self.catalog_view = CatalogView::default();
                        self.done = Some(match kept {
                            Some(path) => (texts::RESTORED_KEPT, path.display().to_string()),
                            None => (texts::RESTORED, String::new()),
                        });
                    }
                    if let Some(id) = done.entry {
                        self.catalog_view.select(id);
                    }
                    let result = self.read_all(done.boq.or_else(|| self.open_id()));
                    self.report(result);
                    if let Some(next) = done.next {
                        let next = OpenDialog::new(next, &self.store);
                        self.dialog = self.report(next);
                    }
                    if let Some(id) = done.item {
                        self.boq_view.reveal(Selection::Item(id));
                    }
                }
            },
        }
    }

    /// Opens the file dialog that was asked for, and does the work once a file is chosen.
    fn choose_file(&mut self, window: &eframe::Frame) {
        if let Some(request) = self.request.take() {
            self.waiting = Some(((self.chooser)(&request, self.lang, window), request));
        }
        let Some((receiver, request)) = &self.waiting else { return };
        let path = match receiver.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
            Ok(path) => path,
        };
        let request = request.clone();
        self.waiting = None;
        let Some(path) = path else { return };
        let not_read = |error: std::io::Error| format!("{} {error}", texts::NOT_READ.get(self.lang));
        match request {
            Request::Save(kind, _) => match files::save(path, kind, &std::mem::take(&mut self.file)) {
                Ok(path) => self.done = Some((texts::SAVED, path.display().to_string())),
                Err(error) => self.notice = Some(format!("{} {error}", texts::NOT_SAVED.get(self.lang))),
            },
            Request::SaveBackup(_) => {
                let saved = files::target(path, BACKUP_ENDING)
                    .map_err(|e| Error::BackupFailed(e.to_string()))
                    .and_then(|path| self.store.back_up(&path).map(|()| path));
                if let Some(path) = self.report(saved) {
                    self.done = Some((texts::BACKED_UP, path.display().to_string()));
                }
            }
            Request::OpenBackup => {
                let dialog = Store::read_backup(&path)
                    .and_then(Dialog::restore)
                    .and_then(|dialog| OpenDialog::new(dialog, &self.store));
                if let Some(dialog) = self.report(dialog) {
                    self.notice = None;
                    self.dialog = Some(dialog);
                }
            }
            Request::OpenPicture => {
                let Some(dialog) = &mut self.dialog else { return };
                match files::read(&path, files::LARGEST_PICTURE) {
                    Ok(picture) => dialog.set_logo(picture),
                    Err(error) => dialog.error = Some(not_read(error)),
                }
            }
            Request::OpenTender => match files::read(&path, gaeb::MAX_FILE) {
                Ok(file) => {
                    let projects =
                        self.projects.iter().map(|(project, _)| (project.id, project.name.clone())).collect();
                    let dialog = gaeb::read(&file)
                        .and_then(|tender| OpenDialog::new(Dialog::import(tender, projects), &self.store));
                    if let Some(dialog) = self.report(dialog) {
                        self.notice = None;
                        self.dialog = Some(dialog);
                    }
                }
                Err(error) => self.notice = Some(not_read(error)),
            },
        }
    }

    /// Replaces the file dialog of the system, so that tests need no person to answer it.
    pub fn set_chooser(&mut self, chooser: Chooser) {
        self.chooser = chooser;
    }

    fn top_bar(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.label(RichText::new("OpenAVA").size(16.0).strong().color(theme::palette(ui).accent));
            ui.add_space(16.0);
            for (tab, text) in [(Tab::Boq, texts::TAB_BOQ), (Tab::Catalog, texts::TAB_CATALOG)] {
                if ui.selectable_label(self.tab == tab, text.get(lang)).clicked() {
                    actions.push(Action::Tab(tab));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (code, other) = if lang == Lang::De { ("DE", Lang::En) } else { ("EN", Lang::De) };
                if ui.button(code).on_hover_text(texts::LANGUAGE_SWITCH.get(lang)).clicked() {
                    self.set_language(other);
                }
                let dark = ui.visuals().dark_mode;
                let text = if dark { texts::THEME_LIGHT } else { texts::THEME_DARK };
                if ui.button(text.get(lang)).on_hover_text(texts::THEME_SWITCH.get(lang)).clicked() {
                    ui.ctx().set_theme(if dark { egui::Theme::Light } else { egui::Theme::Dark });
                }
                if ui.button(texts::COMPANY.get(lang)).on_hover_text(texts::COMPANY_HINT.get(lang)).clicked() {
                    actions.push(Action::Company);
                }
                ui.menu_button(texts::DATA.get(lang), |ui| {
                    if ui.button(texts::SAVE_BACKUP.get(lang)).clicked() {
                        actions.push(Action::BackUp);
                    }
                    if ui.button(texts::RESTORE.get(lang)).clicked() {
                        actions.push(Action::Restore);
                    }
                });
            });
        });
    }

    fn notice_bar(&mut self, ui: &mut Ui) {
        let palette = theme::palette(ui);
        let (text, color, tint) = match (&self.notice, &self.done) {
            (Some(notice), _) => (notice.clone(), palette.error, palette.error_tint),
            (None, Some((text, path))) => {
                (format!("{} {path}", text.get(self.lang)), palette.accent, palette.accent_tint)
            }
            (None, None) => return,
        };
        let frame = Frame::new().fill(tint).inner_margin(Margin::symmetric(12, 6));
        let mut dismissed = false;
        Panel::top("notice").frame(frame).show(ui, |ui| {
            egui::Sides::new().shrink_left().wrap().show(
                ui,
                |ui| ui.label(RichText::new(text).color(color)),
                |ui| dismissed = ui.button(texts::DISMISS.get(self.lang)).clicked(),
            );
        });
        if dismissed {
            self.notice = None;
            self.done = None;
        }
    }

    fn sidebar(&self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let lang = self.lang;
        egui::Sides::new().show(
            ui,
            |ui| ui.label(RichText::new(texts::PROJECTS.get(lang)).strong()),
            |ui| {
                if ui.button(format!("+ {}", texts::NEW_PROJECT.get(lang))).clicked() {
                    actions.push(Action::ask(Dialog::new_project()));
                }
            },
        );
        ui.add_space(2.0);
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            let import = Button::new(texts::IMPORT.get(lang)).truncate();
            if ui.add(import).on_hover_text(texts::IMPORT_HINT.get(lang)).clicked() {
                actions.push(Action::Import);
            }
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (project, boqs) in &self.projects {
                ui.push_id(project.id, |ui| self.project(ui, project, boqs, actions));
            }
        });
    }

    fn project(&self, ui: &mut Ui, project: &Project, boqs: &[Boq], actions: &mut Vec<Action>) {
        let lang = self.lang;
        egui::Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                let name = ui.label(RichText::new(&project.name).strong());
                if !project.description.is_empty() {
                    name.on_hover_text(&project.description);
                }
            },
            |ui| {
                let menu = ui.menu_button("…", |ui| {
                    if ui.button(texts::NEW_BOQ.get(lang)).clicked() {
                        actions.push(Action::ask(Dialog::new_boq(project.id, boqs.len())));
                    }
                    if ui.button(texts::EDIT_PROJECT.get(lang)).clicked() {
                        actions.push(Action::ask(Dialog::edit_project(project)));
                    }
                    if ui.button(texts::DELETE_PROJECT.get(lang)).clicked() {
                        actions.push(Action::ask(Dialog::delete_project(project)));
                    }
                });
                let name = format!("{} {}", texts::PROJECT_MENU.get(lang), project.name);
                ui.ctx().accesskit_node_builder(menu.response.id, |node| node.set_label(name));
            },
        );
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            for boq in boqs {
                let shown = self.tab == Tab::Boq && self.open_id() == Some(boq.id);
                let button = Button::selectable(shown, format!("{}  {}", boq.name, boq.title)).truncate();
                if ui.add(button).clicked() {
                    actions.push(Action::Open(boq.id));
                }
            }
        });
        ui.add_space(8.0);
    }

    fn shortcuts(&self, ui: &Ui, actions: &mut Vec<Action>) {
        let (Some(open), Tab::Boq, None) = (&self.open, self.tab, &self.dialog) else { return };
        if open.tree.boq.tender.is_some() {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        let section = self.boq_view.target_section(&open.tree);
        if pressed(Key::N) {
            actions.extend(section.map(Action::AddItem));
        }
        if pressed(Key::K) {
            actions.extend(section.map(|id| Action::ask(Dialog::from_catalog(id))));
        }
        if let (true, Some(Selection::Item(id))) = (pressed(Key::D), self.boq_view.selected) {
            actions.push(Action::Duplicate(id));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, window: &mut eframe::Frame) {
        let now = ui.input(|i| i.time);
        if now - self.last_look >= LOOK_EVERY {
            self.last_look = now;
            let result = self.look_for_changes();
            self.report(result);
        }
        let pause = if self.waiting.is_some() { 0.1 } else { LOOK_EVERY };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(pause));

        let mut actions = Vec::new();
        self.shortcuts(ui, &mut actions);

        let palette = theme::palette(ui);
        let bar = Frame::new().fill(palette.sheet).inner_margin(Margin::symmetric(12, 8));
        Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui, &mut actions));
        self.notice_bar(ui);
        let desk = Frame::new().fill(palette.desk).inner_margin(PADDING);
        let sidebar = Panel::left("projects").default_size(250.0).size_range(200.0..=420.0);
        sidebar.frame(desk).show(ui, |ui| self.sidebar(ui, &mut actions));

        let mut scene = Scene { lang: self.lang, drafts: &mut self.drafts, actions: &mut actions };
        match (self.tab, &self.open) {
            (Tab::Catalog, _) => catalog_view::show(ui, &mut self.catalog_view, &mut scene),
            (Tab::Boq, Some(open)) => {
                let project = self.projects.iter().find(|(p, _)| p.id == open.tree.boq.project_id);
                let project = project.map_or("", |(p, _)| &p.name);
                boq_view::show(ui, project, open, &mut self.boq_view, &mut scene);
            }
            (Tab::Boq, None) => {
                CentralPanel::default().show(ui, |ui| {
                    let (title, hint) = if self.projects.is_empty() {
                        (texts::NO_PROJECTS, texts::NO_PROJECTS_HINT)
                    } else {
                        (texts::NO_BOQ, texts::NO_BOQ_HINT)
                    };
                    widgets::empty_state(ui, title.get(self.lang), hint.get(self.lang));
                    ui.add_space(8.0);
                    ui.vertical_centered(|ui| {
                        if self.projects.is_empty() && widgets::primary(ui, texts::NEW_PROJECT.get(self.lang)).clicked()
                        {
                            actions.push(Action::ask(Dialog::new_project()));
                        }
                    });
                });
            }
        }

        self.show_dialog(ui);
        self.choose_file(window);
        self.carry_out(actions);
        let typing = ui.memory(|m| m.focused());
        self.store_drafts(typing);
        if self.drafts.is_focus_pending() {
            ui.ctx().request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let language = if self.lang == Lang::En { "en" } else { "de" };
        storage.set_string("language", language.to_owned());
        if let Some(id) = self.open_id() {
            storage.set_string("boq", id.0.to_string());
        }
    }

    /// Whoever closes the window while typing does not lose the last field.
    fn on_exit(&mut self) {
        self.store_drafts(None);
    }
}
