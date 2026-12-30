//! Everything that is asked in a window of its own: creating, renaming, deleting, inserting.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{self, Align, Button, ComboBox, Context, Id, Key, Layout, Modal, RichText, ScrollArea, Ui};
use openava_core::check::Severity;
use openava_core::gaeb::{Tender, offer_x84};
use openava_core::i18n::{Lang, Text};
use openava_core::model::{
    Boq, BoqId, CatalogEntry, CatalogEntryId, CatalogPrice, CatalogPriceId, CatalogText, Company, ItemId, ItemNode,
    NewBoq, NewCatalogPrice, Offer, PriceSource, Project, ProjectId, SectionId, SectionKind, SectionNode,
};
use openava_core::pdf::offer_pdf;
use openava_core::{
    Quantity, Result, Store, UnitPrice, format_date, format_percent, parse_date, parse_percent, placeholder,
};

use crate::files::{self, FileKind};
use crate::{catalog_view, texts, theme, widgets};

/// Offers go to clients in Germany, whatever language the window has.
const OFFER_LANG: Lang = Lang::De;
/// How many projects of a backup are named.
const MAX_PROJECTS: usize = 12;
const MOST_FAULTS: usize = 4;

/// What the dialog asks, with the answers typed so far.
#[derive(Debug)]
pub enum Dialog {
    Project {
        id: Option<ProjectId>,
        name: String,
        description: String,
    },
    Boq {
        id: Result<BoqId, ProjectId>,
        name: String,
        title: String,
        vat: String,
    },
    Entry {
        short_text: String,
        unit: String,
        trade: String,
        price: String,
    },
    Price {
        entry: CatalogEntryId,
        price: String,
        valid_from: String,
        source: PriceSource,
        note: String,
    },
    SaveToCatalog {
        item: ItemId,
        trade: String,
    },
    FromCatalog(Insertion),
    /// With `then`, the offer of this LV is what was asked for.
    Company {
        company: Company,
        then: Option<BoqId>,
    },
    Offer {
        boq: BoqId,
        offer: Offer,
        /// What the check says against sending it.
        faults: Vec<String>,
        /// The client gets a GAEB file back.
        from_tender: bool,
    },
    Import {
        tender: Box<Tender>,
        projects: Vec<(ProjectId, String)>,
        /// Where to put it; a new project if none.
        project: Option<ProjectId>,
    },
    Restore {
        backup: Box<Store>,
        /// What to recognise it by.
        contents: Vec<String>,
    },
    Delete {
        target: Target,
        name: String,
        consequence: Text,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Project(ProjectId),
    Boq(BoqId),
    Section(SectionId),
    Item(ItemId),
    Entry(CatalogEntryId),
    Price(CatalogPriceId),
}

#[derive(Debug)]
pub struct Insertion {
    section: SectionId,
    query: String,
    hits: Vec<CatalogEntry>,
    chosen: Option<CatalogEntry>,
    quantity: String,
    values: HashMap<String, String>,
}

impl Dialog {
    pub fn new_project() -> Self {
        Self::Project { id: None, name: String::new(), description: String::new() }
    }

    pub fn edit_project(project: &Project) -> Self {
        Self::Project { id: Some(project.id), name: project.name.clone(), description: project.description.clone() }
    }

    pub fn delete_project(project: &Project) -> Self {
        let name = project.name.clone();
        Self::Delete { target: Target::Project(project.id), name, consequence: texts::DELETES_CONTENTS }
    }

    /// Suggests the next name in the row: LV 01, LV 02, …
    pub fn new_boq(project: ProjectId, existing: usize) -> Self {
        let name = format!("LV {:02}", existing + 1);
        Self::Boq { id: Err(project), name, title: String::new(), vat: "19".to_owned() }
    }

    pub fn edit_boq(boq: &Boq, lang: Lang) -> Self {
        let vat = format_percent(boq.vat_basis_points, lang);
        Self::Boq { id: Ok(boq.id), name: boq.name.clone(), title: boq.title.clone(), vat }
    }

    pub fn delete_boq(boq: &Boq) -> Self {
        let name = format!("{} {}", boq.name, boq.title);
        Self::Delete { target: Target::Boq(boq.id), name, consequence: texts::DELETES_CONTENTS }
    }

    pub fn delete_section(node: &SectionNode) -> Self {
        let kind = if node.section.kind == SectionKind::Lot { "Los" } else { "Titel" };
        let name = format!("{kind} {} {}", node.oz, node.section.title);
        Self::Delete { target: Target::Section(node.section.id), name, consequence: texts::DELETES_CONTENTS }
    }

    pub fn delete_item(node: &ItemNode) -> Self {
        let name = format!("Position {} {}", node.oz, node.item.short_text);
        Self::Delete { target: Target::Item(node.item.id), name, consequence: texts::NO_UNDO }
    }

    pub fn new_entry() -> Self {
        Self::Entry { short_text: String::new(), unit: String::new(), trade: String::new(), price: String::new() }
    }

    pub fn delete_entry(entry: &CatalogEntry) -> Self {
        let name = entry.short_text.clone();
        Self::Delete { target: Target::Entry(entry.id), name, consequence: texts::KEEPS_POSITIONS }
    }

    pub fn new_price(entry: CatalogEntryId) -> Self {
        let (price, valid_from, note) = (String::new(), String::new(), String::new());
        Self::Price { entry, price, valid_from, source: PriceSource::Calculation, note }
    }

    pub fn delete_price(price: &CatalogPrice, lang: Lang) -> Self {
        let name = format!("{} € ({})", price.price.format(lang), format_date(&price.valid_from, lang));
        Self::Delete { target: Target::Price(price.id), name, consequence: texts::KEEPS_POSITIONS }
    }

    pub fn save_to_catalog(item: ItemId) -> Self {
        Self::SaveToCatalog { item, trade: String::new() }
    }

    pub fn from_catalog(section: SectionId) -> Self {
        Self::FromCatalog(Insertion {
            section,
            query: String::new(),
            hits: Vec::new(),
            chosen: None,
            quantity: String::new(),
            values: HashMap::new(),
        })
    }

    pub fn company(store: &Store, then: Option<BoqId>) -> Result<Self> {
        Ok(Self::Company { company: store.company()?, then })
    }

    /// Asks for the company first if it is still missing. Dates are shown as people write them.
    pub fn offer(store: &Store, boq: BoqId, lang: Lang) -> Result<Self> {
        if store.company()?.name.is_empty() {
            return Self::company(store, Some(boq));
        }
        let mut offer = store.offer(boq, OFFER_LANG)?;
        offer.date = format_date(&offer.date, lang);
        offer.valid_until = offer.valid_until.map(|date| format_date(&date, lang));
        let mut findings = store.check_boq(boq)?;
        findings.retain(|finding| finding.code.severity() > Severity::Hint);
        findings.sort_by_key(|finding| std::cmp::Reverse(finding.code.severity()));
        let more = findings.len().saturating_sub(MOST_FAULTS);
        let mut faults: Vec<String> = findings
            .iter()
            .take(MOST_FAULTS)
            .map(|finding| format!("{}  {}", finding.oz, finding.message(lang)).trim_start().to_owned())
            .collect();
        if more > 0 {
            faults.push(format!("+ {more} {}", texts::MORE_FAULTS.get(lang)));
        }
        let from_tender = store.boq(boq)?.tender.is_some();
        Ok(Self::Offer { boq, offer, faults, from_tender })
    }

    pub fn import(tender: Tender, projects: Vec<(ProjectId, String)>) -> Self {
        Self::Import { tender: Box::new(tender), projects, project: None }
    }

    /// Names the projects, so that a person sees whether it is the right backup.
    pub fn restore(backup: Store) -> Result<Self> {
        let projects = backup.projects()?;
        let more = projects.len().saturating_sub(MAX_PROJECTS);
        let name = |project: &Project| Ok(format!("{} ({} LV)", project.name, backup.boqs(project.id)?.len()));
        let mut contents = projects.iter().take(MAX_PROJECTS).map(name).collect::<Result<Vec<_>>>()?;
        if more > 0 {
            contents.push(format!("+ {more}"));
        }
        let company = Some(backup.company()?.name).filter(|name| !name.is_empty());
        contents.splice(0..0, company);
        Ok(Self::Restore { backup: Box::new(backup), contents })
    }

    fn title(&self) -> Text {
        match self {
            Self::Restore { .. } => texts::RESTORE,
            Self::Import { .. } => texts::IMPORT,
            Self::Company { .. } => texts::COMPANY_TITLE,
            Self::Offer { .. } => texts::OFFER,
            Self::Project { id: None, .. } => texts::NEW_PROJECT,
            Self::Project { .. } => texts::EDIT_PROJECT,
            Self::Boq { id: Err(_), .. } => texts::NEW_BOQ,
            Self::Boq { .. } => texts::EDIT_BOQ,
            Self::Entry { .. } => texts::NEW_ENTRY,
            Self::Price { .. } => texts::NEW_PRICE,
            Self::SaveToCatalog { .. } => texts::SAVE_TO_CATALOG,
            Self::FromCatalog(_) => texts::FROM_CATALOG,
            Self::Delete { .. } => texts::REALLY_DELETE,
        }
    }

    /// The button that carries it out.
    fn verb(&self) -> Text {
        match self {
            Self::Project { id: Some(_), .. } | Self::Boq { id: Ok(_), .. } | Self::SaveToCatalog { .. } => texts::SAVE,
            Self::Project { .. } | Self::Boq { .. } | Self::Entry { .. } | Self::Price { .. } => texts::CREATE,
            Self::FromCatalog(_) => texts::INSERT,
            Self::Import { .. } => texts::IMPORT_VERB,
            Self::Company { .. } => texts::SAVE,
            Self::Restore { .. } => texts::RESTORE_VERB,
            Self::Offer { .. } => texts::SAVE_PDF,
            Self::Delete { .. } => texts::DELETE,
        }
    }

    fn is_ready(&self) -> bool {
        !matches!(self, Self::FromCatalog(Insertion { chosen: None, .. }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Open,
    Cancel,
    Confirm,
    /// Stores an offer without making a file.
    Store,
    /// Makes the X84 instead of the PDF.
    Gaeb,
    ChooseLogo,
}

/// What to show after a dialog has done its work.
#[derive(Debug, Default)]
pub struct Done {
    pub boq: Option<BoqId>,
    pub item: Option<ItemId>,
    pub entry: Option<CatalogEntryId>,
    /// A finished file with its suggested name.
    pub file: Option<(FileKind, String, Vec<u8>)>,
    /// All data are other ones now; with the place of those from before, if there were any.
    pub restored: Option<Option<PathBuf>>,
    /// The next dialog.
    pub next: Option<Dialog>,
}

#[derive(Debug)]
pub struct OpenDialog {
    dialog: Dialog,
    pub error: Option<String>,
    /// The first field takes the cursor once.
    fresh: bool,
    /// Where it was drawn last.
    place: egui::Rect,
    choose_logo: bool,
}

impl OpenDialog {
    pub fn new(mut dialog: Dialog, store: &Store) -> Result<Self> {
        if let Dialog::FromCatalog(insertion) = &mut dialog {
            insertion.hits = store.search_catalog("", catalog_view::MAX_HITS)?;
        }
        Ok(Self { dialog, error: None, fresh: true, place: egui::Rect::NOTHING, choose_logo: false })
    }

    pub fn set_logo(&mut self, picture: Vec<u8>) {
        if let Dialog::Company { company, .. } = &mut self.dialog {
            company.logo = Some(picture);
        }
    }

    pub fn show(&mut self, ctx: &Context, store: &Store, lang: Lang) -> Answer {
        let wide = matches!(self.dialog, Dialog::FromCatalog(_) | Dialog::Offer { .. } | Dialog::Import { .. });
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(20);
        // Decided before drawing: a click on the way out closes the list, not the dialog.
        let popup_open = egui::Popup::is_any_open(ctx);
        let modal = Modal::new(Id::unique("dialog")).frame(frame).show(ctx, |ui| {
            ui.set_width(if wide { 640.0 } else { 400.0 });
            ui.label(RichText::new(self.dialog.title().get(lang).trim_end_matches(" …")).size(17.0).strong());
            ui.add_space(6.0);
            // The buttons below stay in the window, however much is asked.
            let room = (ctx.content_rect().height() - 190.0).max(120.0);
            let area = ScrollArea::vertical().id_salt("content").max_height(room);
            let first = area.show(ui, |ui| self.content(ui, store, lang)).inner;
            if self.fresh {
                self.fresh = false;
                if let Some(first) = first {
                    first.request_focus();
                }
            }
            if let Some(error) = &self.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).color(theme::palette(ui).error));
            }
            ui.add_space(12.0);
            self.buttons(ui, lang)
        });
        // egui centres by the size of the frame before. Without another frame a dialog that has
        // grown would jump under the next click.
        if modal.response.rect != self.place {
            self.place = modal.response.rect;
            ctx.request_repaint();
        }
        let deletes = matches!(self.dialog, Dialog::Delete { .. });
        // Enter confirms, except where it would destroy something. A text field gives up the
        // cursor on Enter; a button keeps it, and then Enter was meant for the button.
        let for_dialog = ctx.input(|i| i.key_pressed(Key::Enter)) && ctx.memory(|m| m.focused().is_none());
        let enter = for_dialog && !deletes && !popup_open && self.dialog.is_ready();
        if std::mem::take(&mut self.choose_logo) {
            Answer::ChooseLogo
        } else if modal.inner != Answer::Open {
            modal.inner
        } else if enter {
            Answer::Confirm
        } else if !popup_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            // Not on a click outside, which would throw away what was typed.
            Answer::Cancel
        } else {
            Answer::Open
        }
    }

    fn buttons(&self, ui: &mut Ui, lang: Lang) -> Answer {
        let palette = theme::palette(ui);
        let fill = if matches!(self.dialog, Dialog::Delete { .. }) { palette.error } else { palette.accent };
        let mut answer = Answer::Open;
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            let text = RichText::new(self.dialog.verb().get(lang)).color(palette.on_accent);
            if ui.add_enabled(self.dialog.is_ready(), Button::new(text).fill(fill)).clicked() {
                answer = Answer::Confirm;
            }
            if matches!(self.dialog, Dialog::Offer { from_tender: true, .. })
                && widgets::primary(ui, texts::SAVE_GAEB.get(lang)).clicked()
            {
                answer = Answer::Gaeb;
            }
            if matches!(self.dialog, Dialog::Offer { .. }) && ui.button(texts::SAVE.get(lang)).clicked() {
                answer = Answer::Store;
            }
            if ui.button(texts::CANCEL.get(lang)).clicked() {
                answer = Answer::Cancel;
            }
        });
        answer
    }

    /// Draws the fields and returns the first one.
    fn content(&mut self, ui: &mut Ui, store: &Store, lang: Lang) -> Option<egui::Response> {
        match &mut self.dialog {
            Dialog::Project { name, description, .. } => {
                let first = widgets::input(ui, texts::NAME.get(lang), "", name);
                widgets::input(ui, texts::DESCRIPTION.get(lang), "", description);
                Some(first)
            }
            Dialog::Boq { name, title, vat, .. } => {
                let first = widgets::input(ui, texts::HEADING.get(lang), "", title);
                widgets::input(ui, texts::NAME.get(lang), texts::NAME_HINT.get(lang), name);
                widgets::input(ui, texts::VAT_RATE.get(lang), "", vat);
                Some(first)
            }
            Dialog::Entry { short_text, unit, trade, price } => {
                let first = widgets::input(ui, texts::SHORT_TEXT.get(lang), "", short_text);
                widgets::input(ui, texts::UNIT.get(lang), "", unit);
                widgets::input(ui, texts::TRADE.get(lang), "", trade);
                widgets::input(ui, texts::PRICE.get(lang), "", price);
                Some(first)
            }
            Dialog::Price { price, valid_from, source, note, .. } => {
                let first = widgets::input(ui, texts::PRICE.get(lang), "", price);
                widgets::input(ui, texts::VALID_FROM.get(lang), texts::VALID_FROM_HINT.get(lang), valid_from);
                let caption = widgets::caption(ui, texts::SOURCE.get(lang));
                let shown = catalog_view::source(*source).get(lang);
                let combo = ComboBox::from_id_salt("source").selected_text(shown).show_ui(ui, |ui| {
                    use PriceSource::{Calculation, Offer, Other, Supplier};
                    for choice in [Calculation, Supplier, Offer, Other] {
                        ui.selectable_value(source, choice, catalog_view::source(choice).get(lang));
                    }
                });
                combo.response.labelled_by(caption.id);
                widgets::input(ui, texts::NOTE.get(lang), "", note);
                Some(first)
            }
            Dialog::Company { company, .. } => {
                let (first, choose) = company_fields(ui, company, lang);
                self.choose_logo |= choose;
                Some(first)
            }
            Dialog::Offer { offer, faults, .. } => Some(offer_fields(ui, offer, faults, lang)),
            Dialog::Import { tender, projects, project } => {
                import_fields(ui, tender, projects, project, lang);
                None
            }
            Dialog::SaveToCatalog { trade, .. } => Some(widgets::input(ui, texts::TRADE.get(lang), "", trade)),
            Dialog::Restore { contents, .. } => {
                ui.label(texts::RESTORE_WARNING.get(lang));
                ui.add_space(6.0);
                widgets::caption(ui, texts::BACKUP_CONTENTS.get(lang));
                if contents.is_empty() {
                    ui.label(texts::NO_PROJECTS.get(lang));
                }
                for line in contents {
                    ui.add(egui::Label::new(&*line).truncate());
                }
                None
            }
            Dialog::Delete { name, consequence, .. } => {
                ui.label(RichText::new(&*name).strong());
                ui.label(consequence.get(lang));
                None
            }
            Dialog::FromCatalog(insertion) => {
                let (first, result) = insertion.show(ui, store, lang);
                if let Err(error) = result {
                    self.error = Some(error.message(lang));
                }
                Some(first)
            }
        }
    }

    pub fn confirm(&self, store: &mut Store, lang: Lang, answer: Answer) -> Result<Done> {
        let mut done = Done::default();
        match &self.dialog {
            Dialog::Project { id: None, name, description } => {
                store.create_project(name, description)?;
            }
            Dialog::Project { id: Some(id), name, description } => {
                store.update_project(*id, name, description)?;
            }
            Dialog::Boq { id, name, title, vat } => {
                let vat = parse_percent(vat, lang)?;
                let boq = match *id {
                    Ok(id) => store.update_boq(id, name, title, vat)?,
                    Err(project) => {
                        store.create_boq(project, &NewBoq { vat_basis_points: vat, ..NewBoq::new(name, title) })?
                    }
                };
                done.boq = Some(boq.id);
            }
            Dialog::Entry { short_text, unit, trade, price } => {
                let text = CatalogText {
                    short_text: short_text.clone(),
                    unit: unit.clone(),
                    trade: trade.clone(),
                    ..CatalogText::default()
                };
                let price = if price.trim().is_empty() {
                    None
                } else {
                    let price = UnitPrice::parse_in(price, lang)?;
                    let source = PriceSource::Calculation;
                    Some(NewCatalogPrice { price, valid_from: None, source, note: String::new() })
                };
                done.entry = Some(store.add_catalog_entry(&text, price.as_ref())?.id);
            }
            Dialog::Price { entry, price, valid_from, source, note } => {
                let valid_from = Some(parse_date(valid_from, lang)).filter(|date| !date.is_empty());
                let price = UnitPrice::parse_in(price, lang)?;
                let new = NewCatalogPrice { price, valid_from, source: *source, note: note.clone() };
                store.add_catalog_price(*entry, &new)?;
            }
            Dialog::SaveToCatalog { item, trade } => {
                done.entry = Some(store.save_item_to_catalog(*item, trade)?.id);
            }
            Dialog::Company { company, then } => {
                store.save_company(company)?;
                done.next = then.map(|boq| Dialog::offer(store, boq, lang)).transpose()?;
            }
            Dialog::Offer { boq, offer, .. } => {
                let valid_until = offer.valid_until.as_deref().map(|date| parse_date(date, lang));
                let offer = Offer {
                    date: parse_date(&offer.date, lang),
                    valid_until: valid_until.filter(|date| !date.is_empty()),
                    ..offer.clone()
                };
                let offer = store.save_offer(*boq, &offer)?;
                let file = match answer {
                    Answer::Store => None,
                    Answer::Gaeb => Some((FileKind::X84, offer_x84(store, *boq)?)),
                    _ => Some((FileKind::Pdf, offer_pdf(store, *boq, OFFER_LANG)?)),
                };
                done.file =
                    file.map(|(kind, file)| (kind, files::name(&format!("Angebot {}", offer.number), kind), file));
            }
            Dialog::Import { tender, project, .. } => done.boq = Some(store.import_tender(*project, tender)?.id),
            Dialog::FromCatalog(insertion) => done.item = insertion.insert(store, lang)?,
            Dialog::Restore { backup, .. } => done.restored = Some(store.restore(backup)?),
            Dialog::Delete { target, .. } => match *target {
                Target::Project(id) => store.delete_project(id)?,
                Target::Boq(id) => store.delete_boq(id)?,
                Target::Section(id) => store.delete_section(id)?,
                Target::Item(id) => store.delete_item(id)?,
                Target::Entry(id) => store.delete_catalog_entry(id)?,
                Target::Price(id) => store.delete_catalog_price(id)?,
            },
        }
        Ok(done)
    }
}

/// Returns the first field and whether a picture is to be chosen.
fn company_fields(ui: &mut Ui, company: &mut Company, lang: Lang) -> (egui::Response, bool) {
    ui.label(widgets::muted(ui, texts::COMPANY_HINT.get(lang)));
    let first = widgets::input(ui, texts::COMPANY_NAME.get(lang), "", &mut company.name);
    widgets::area(ui, texts::ADDRESS.get(lang), 2, &mut company.address);
    widgets::area(ui, texts::CONTACT.get(lang), 3, &mut company.contact);
    widgets::area(ui, texts::FOOTER.get(lang), 3, &mut company.footer);
    let state = if company.logo.is_some() { texts::LOGO_THERE } else { texts::LOGO_NONE };
    widgets::caption(ui, &format!("{}: {}", texts::LOGO.get(lang), state.get(lang)));
    let mut choose = false;
    ui.horizontal(|ui| {
        choose = ui.button(texts::CHOOSE_PICTURE.get(lang)).clicked();
        if company.logo.is_some() && ui.button(texts::REMOVE.get(lang)).clicked() {
            company.logo = None;
        }
    });
    (first, choose)
}

/// Shows what was read, before anything is stored.
fn import_fields(
    ui: &mut Ui,
    tender: &Tender,
    projects: &[(ProjectId, String)],
    project: &mut Option<ProjectId>,
    lang: Lang,
) {
    ui.label(RichText::new(format!("{}  {}", tender.name, tender.title)).strong());
    ui.add_space(4.0);
    let info = &tender.info;
    let opening = widgets::opening(info, lang).unwrap_or_default();
    let facts = [
        (texts::CLIENT_OF_TENDER, info.client.replace('\n', ", ")),
        (texts::AWARD_NUMBER, info.award_number.clone()),
        (texts::OPENING, opening),
        (texts::POSITIONS, tender.positions().to_string()),
    ];
    for (name, value) in facts.iter().filter(|(_, value)| !value.is_empty()) {
        widgets::caption(ui, name.get(lang));
        ui.label(value);
    }
    ui.add_space(6.0);

    let caption = widgets::caption(ui, texts::INTO_PROJECT.get(lang));
    let new = format!("{} {}", texts::INTO_NEW.get(lang), tender.project);
    let shown = projects.iter().find(|(id, _)| Some(*id) == *project).map_or(&new, |(_, name)| name);
    let combo = ComboBox::from_id_salt("project").width(ui.available_width()).truncate().selected_text(shown);
    let combo = combo.show_ui(ui, |ui| {
        ui.selectable_value(project, None, &new);
        for (id, name) in projects {
            ui.push_id(id, |ui| ui.selectable_value(project, Some(*id), name));
        }
    });
    combo.response.labelled_by(caption.id);

    if !tender.notices.is_empty() {
        let palette = theme::palette(ui);
        ui.add_space(8.0);
        ui.label(RichText::new(texts::NOTICES.get(lang)).color(palette.warning));
        let height = ui.text_style_height(&egui::TextStyle::Small);
        let area = ScrollArea::vertical().id_salt("notices").max_height(130.0).auto_shrink([false, true]);
        area.show_rows(ui, height, tender.notices.len(), |ui, range| {
            for notice in &tender.notices[range] {
                let color = if notice.code.is_warning() { palette.warning } else { palette.muted };
                let text = format!("{}  {}", notice.oz, notice.message(lang));
                ui.add(egui::Label::new(RichText::new(text.trim_start()).small().color(color)).truncate());
            }
        });
    }
}

fn offer_fields(ui: &mut Ui, offer: &mut Offer, faults: &[String], lang: Lang) -> egui::Response {
    if !faults.is_empty() {
        let warning = theme::palette(ui).warning;
        ui.label(RichText::new(texts::FAULTS.get(lang)).color(warning));
        for fault in faults {
            ui.add(egui::Label::new(RichText::new(fault).small().color(warning)).truncate());
        }
        ui.add_space(4.0);
    }
    let valid_until = offer.valid_until.get_or_insert_default();
    let first = ui.columns(3, |columns| {
        let first = widgets::input(&mut columns[0], texts::OFFER_NUMBER.get(lang), "", &mut offer.number);
        widgets::input(&mut columns[1], texts::DATE.get(lang), "", &mut offer.date);
        widgets::input(&mut columns[2], texts::VALID_UNTIL.get(lang), "", valid_until);
        first
    });
    widgets::area(ui, texts::CLIENT.get(lang), 4, &mut offer.client);
    widgets::area(ui, texts::INTRO.get(lang), 4, &mut offer.intro);
    widgets::area(ui, texts::CLOSING.get(lang), 3, &mut offer.closing);
    ui.add_space(4.0);
    ui.checkbox(&mut offer.long_texts, texts::WITH_LONG_TEXTS.get(lang));
    first
}

impl Insertion {
    fn show(&mut self, ui: &mut Ui, store: &Store, lang: Lang) -> (egui::Response, Result<()>) {
        let mut result = Ok(());
        let search = widgets::input(ui, texts::SEARCH.get(lang), texts::SEARCH_HINT.get(lang), &mut self.query);
        if search.changed() {
            match store.search_catalog(&self.query, catalog_view::MAX_HITS) {
                Ok(hits) => self.hits = hits,
                Err(error) => result = Err(error),
            }
        }
        let chosen = self.chosen.as_ref().map(|entry| entry.id);
        let mut clicked = None;
        widgets::sheet(ui).inner_margin(4).show(ui, |ui| {
            let height = ui.spacing().interact_size.y;
            let area = ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).auto_shrink(false);
            if self.hits.is_empty() {
                let nothing = if self.query.trim().is_empty() { texts::NO_ENTRIES } else { texts::NOTHING_FOUND };
                ui.label(RichText::new(nothing.get(lang)).color(theme::palette(ui).muted));
                return;
            }
            area.show_rows(ui, height, self.hits.len(), |ui, range| {
                ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                    for entry in &self.hits[range] {
                        let price = entry
                            .price
                            .map_or_else(String::new, |price| format!("{} € / {}", price.format(lang), entry.unit));
                        let text = egui::RichText::new(&entry.short_text);
                        let button = Button::selectable(chosen == Some(entry.id), text).truncate();
                        if ui.add(button.right_text(price)).clicked() {
                            clicked = Some(entry.clone());
                        }
                    }
                });
            });
        });
        let mut just_chosen = clicked.is_some();
        if just_chosen {
            self.chosen = clicked;
        }
        // The cursor goes on to the first open question.
        let mut ask = |ui: &mut Ui, label: &str, text: &mut String| {
            let response = widgets::input(ui, label, "", text);
            if std::mem::take(&mut just_chosen) {
                response.request_focus();
            }
        };
        if let Some(entry) = &self.chosen {
            ui.add_space(6.0);
            for name in placeholder::names(&format!("{}\n{}", entry.short_text, entry.long_text)) {
                let value = self.values.entry(name.clone()).or_default();
                ask(ui, &name, value);
            }
            let label = format!("{} ({})", texts::QUANTITY.get(lang), entry.unit);
            ask(ui, &label, &mut self.quantity);
            ui.add_space(4.0);
            let preview = RichText::new(placeholder::fill(&entry.short_text, &self.values)).strong();
            ui.add(egui::Label::new(preview).truncate());
        }
        (search, result)
    }

    fn insert(&self, store: &mut Store, lang: Lang) -> Result<Option<ItemId>> {
        let Some(entry) = &self.chosen else { return Ok(None) };
        let quantity =
            if self.quantity.trim().is_empty() { Quantity::ZERO } else { Quantity::parse_in(&self.quantity, lang)? };
        Ok(Some(store.insert_from_catalog(self.section, entry.id, quantity, &self.values)?.id))
    }
}
