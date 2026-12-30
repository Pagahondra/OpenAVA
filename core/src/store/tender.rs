//! LVs that came from a client. They are locked, see [`unlocked`].

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};

use super::boq::{boq, item, project};
use super::{Store, affected, real_date};
use crate::error::{Entity, Error, Field, Result};
use crate::gaeb::{Notice, NoticeCode, Tender, TenderEntry, TenderItem, TenderSurcharge};
use crate::model::{BidderText, Boq, BoqId, ItemId, ProjectId, SectionId};
use crate::text;

const DEFAULT_VAT: u32 = 1_900;

impl Store {
    /// Stores a tender as a new LV, in a new project if none is given.
    pub fn import_tender(&mut self, project_id: Option<ProjectId>, tender: &Tender) -> Result<Boq> {
        self.write(|tx| {
            let project_id = match project_id {
                Some(id) => project(tx, id)?.id,
                None => {
                    let name = text::required_line(Field::Name, &tender.project, 60)?;
                    let description = text::line(Field::Description, &tender.project_description, 100)?;
                    tx.execute("INSERT INTO projects (name, description) VALUES (?1, ?2)", params![name, description])?;
                    ProjectId(tx.last_insert_rowid())
                }
            };
            let name = free_name(tx, project_id, &text::required_line(Field::Name, &tender.name, 20)?)?;
            let title = text::required_line(Field::Title, &tender.title, 60)?;
            tx.execute(
                "INSERT INTO boqs (project_id, name, title, vat_basis_points) VALUES (?1, ?2, ?3, ?4)",
                params![project_id, name, title, tender.vat_basis_points.unwrap_or(DEFAULT_VAT)],
            )?;
            let id = BoqId(tx.last_insert_rowid());
            let info = &tender.info;
            // A date that does not exist is worth less than none.
            let opening = info.opening.as_ref().and_then(|date| real_date(tx, Field::Date, date).ok());
            tx.execute(
                "INSERT INTO tenders (boq_id, award_number, client, opening, opening_time, price_decimals, file)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    text::line(Field::Number, &info.award_number, 60)?,
                    text::block(Field::Client, &info.client)?,
                    opening,
                    info.opening_time,
                    info.price_decimals,
                    tender.file
                ],
            )?;
            for (position, notice) in tender.notices.iter().enumerate() {
                tx.prepare_cached(
                    "INSERT INTO tender_notices (boq_id, position, code, oz, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute(params![id, position as i64, notice.code.id(), notice.oz, notice.detail])?;
            }
            let mut import = Import { tx, boq: id, rank: 0, ids: HashMap::new(), listed: Vec::new() };
            import.entries(None, &tender.entries)?;
            import.surcharges()?;
            boq(tx, id)
        })
    }

    /// What the client's file contains but OpenAVA shows differently or not at all.
    pub fn tender_notices(&self, id: BoqId) -> Result<Vec<Notice>> {
        let sql = "SELECT code, oz, detail FROM tender_notices WHERE boq_id = ?1 ORDER BY position";
        let mut query = self.conn.prepare(sql)?;
        let rows = query.query_map([id], |row| {
            let code: String = row.get(0)?;
            let code = NoticeCode::ALL.into_iter().find(|known| known.id() == code).unwrap_or(NoticeCode::Ignored);
            Ok(Notice { code, oz: row.get(1)?, detail: row.get(2)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The client's file as it was received.
    pub(crate) fn tender_file(&self, id: BoqId) -> Result<Option<Vec<u8>>> {
        let sql = "SELECT file FROM tenders WHERE boq_id = ?1";
        Ok(self.conn.query_row(sql, [id], |row| row.get(0)).optional()?)
    }

    /// The gaps in the texts of an LV that the bidder fills in.
    pub fn bidder_texts(&self, id: BoqId) -> Result<HashMap<ItemId, Vec<BidderText>>> {
        let sql = "SELECT item_id, mark, caption, value FROM bidder_texts
                   JOIN items ON items.id = item_id JOIN sections ON sections.id = items.section_id
                   WHERE sections.boq_id = ?1 ORDER BY item_id, mark";
        let mut texts: HashMap<ItemId, Vec<BidderText>> = HashMap::new();
        let mut query = self.conn.prepare(sql)?;
        let rows = query.query_map([id], |row| {
            Ok((row.get(0)?, BidderText { mark: row.get(1)?, caption: row.get(2)?, value: row.get(3)? }))
        })?;
        for row in rows {
            let (item, text) = row?;
            texts.entry(item).or_default().push(text);
        }
        Ok(texts)
    }

    pub fn fill_in(&mut self, id: ItemId, mark: u32, value: &str) -> Result<()> {
        let value = text::lines(Field::BidderText, value, text::MAX_LINE)?;
        self.write(|tx| {
            item(tx, id)?;
            let sql = "UPDATE bidder_texts SET value = ?3 WHERE item_id = ?1 AND mark = ?2";
            affected(tx.execute(sql, params![id, mark, value])?, Entity::BidderText)
        })
    }
}

struct Import<'a> {
    tx: &'a Connection,
    boq: BoqId,
    /// Counts everything in the order of the file.
    rank: i64,
    /// The positions by their ID in the file.
    ids: HashMap<&'a str, i64>,
    /// The surcharges on listed positions, which may come later in the file.
    listed: Vec<(i64, &'a TenderSurcharge)>,
}

impl<'a> Import<'a> {
    fn entries(&mut self, parent: Option<SectionId>, entries: &'a [TenderEntry]) -> Result<()> {
        for entry in entries {
            self.rank += 1;
            match entry {
                TenderEntry::Note { title, text } => {
                    let sql = "INSERT INTO notes (boq_id, section_id, rank, title, text) VALUES (?1, ?2, ?3, ?4, ?5)";
                    self.tx.prepare_cached(sql)?.execute(params![self.boq, parent, self.rank, title, text])?;
                }
                TenderEntry::Section(section) => {
                    let implied = section.number.is_empty();
                    let number = if implied { "-" } else { &section.number };
                    let sql = "INSERT INTO sections (boq_id, parent_id, kind, number, title, rank, implied)
                               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
                    let values = params![self.boq, parent, section.kind, number, section.title, self.rank, implied];
                    self.tx.prepare_cached(sql)?.execute(values)?;
                    self.entries(Some(SectionId(self.tx.last_insert_rowid())), &section.entries)?;
                }
                // The reader puts positions without a title into a section of their own.
                TenderEntry::Item(item) => self.item(parent.ok_or(Error::NotFound(Entity::Section))?, item)?,
            }
        }
        Ok(())
    }

    fn item(&mut self, section: SectionId, item: &'a TenderItem) -> Result<()> {
        let sql = "INSERT INTO items (section_id, number, short_text, long_text, quantity_milli, unit, kind,
                                      alternative_group, alternative_serial, rank, quantity_open, surcharge, marked)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)";
        self.tx.prepare_cached(sql)?.execute(params![
            section,
            item.number,
            item.short_text,
            item.long_text,
            item.quantity,
            item.unit,
            item.kind,
            item.alternatives.map(|a| a.group),
            item.alternatives.map(|a| a.serial),
            self.rank,
            item.quantity_open,
            item.surcharge.as_ref().map(|s| s.on),
            item.marked
        ])?;
        let id = self.tx.last_insert_rowid();
        match &item.surcharge {
            Some(surcharge) => self.listed.push((id, surcharge)),
            None if item.id.is_empty() => {}
            None => drop(self.ids.insert(&item.id, id)),
        }
        for text in &item.bidder_texts {
            let sql = "INSERT INTO bidder_texts (item_id, mark, caption) VALUES (?1, ?2, ?3)";
            self.tx.prepare_cached(sql)?.execute(params![id, text.mark, text.caption])?;
        }
        Ok(())
    }

    /// The reader has pointed out references that lead nowhere.
    fn surcharges(&self) -> Result<()> {
        for (id, surcharge) in &self.listed {
            for (position, (target, quantity)) in surcharge.listed.iter().enumerate() {
                let Some(target) = self.ids.get(target.as_str()) else { continue };
                let sql = "INSERT INTO surcharge_items (item_id, position, target_id, quantity_milli)
                           VALUES (?1, ?2, ?3, ?4)";
                self.tx.prepare_cached(sql)?.execute(params![id, position as i64, target, quantity])?;
            }
        }
        Ok(())
    }
}

/// The name of the file, or the same with a number if the project already has an LV called that.
fn free_name(conn: &Connection, project: ProjectId, name: &str) -> Result<String> {
    let mut taken = conn.prepare("SELECT 1 FROM boqs WHERE project_id = ?1 AND name = ?2")?;
    let mut free = name.to_owned();
    let mut n = 2;
    while taken.exists(params![project, free])? {
        let ending = format!(" ({n})");
        let short: String = name.chars().take(20 - ending.len().min(20)).collect();
        free = format!("{}{ending}", short.trim_end());
        n += 1;
    }
    Ok(free)
}

/// Refuses changes to the structure, texts and quantities of a client's LV.
pub(super) fn unlocked(conn: &Connection, id: BoqId) -> Result<()> {
    let locked = conn.query_row("SELECT 1 FROM tenders WHERE boq_id = ?1", [id], |_| Ok(())).optional()?.is_some();
    if locked { Err(Error::Locked) } else { Ok(()) }
}

/// The same for the LV that a title belongs to. A title that does not exist is not locked.
pub(super) fn section_unlocked(conn: &Connection, id: SectionId) -> Result<()> {
    match conn.query_row("SELECT boq_id FROM sections WHERE id = ?1", [id], |row| row.get(0)).optional()? {
        Some(boq) => unlocked(conn, boq),
        None => Ok(()),
    }
}
