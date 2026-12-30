//! Projects, LVs, titles and positions.

use std::collections::HashMap;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Store, affected, found, or_taken};
use crate::error::{Entity, Error, Field, Problem, Result};
use crate::model::{
    Boq, BoqId, BoqTree, Item, ItemId, ItemNode, ItemPatch, NewBoq, NewItem, OzLayout, Project, ProjectId, Section,
    SectionId, SectionKind, SectionNode,
};
use crate::number::Money;
use crate::{numbering, text};

const BOQ_COLUMNS: &str = "id, guid, project_id, name, title, level_digits, item_digits, vat_basis_points";
const SECTION_COLUMNS: &str = "id, guid, parent_id, kind, number, title";
const ITEM_COLUMNS: &str = "items.id, items.guid, items.section_id, items.number, items.short_text, items.long_text, \
     items.quantity_milli, items.unit, items.unit_price_milli, items.cost_group, items.catalog_entry_id, \
     items.catalog_price_milli";

impl Store {
    pub fn create_project(&mut self, name: &str, description: &str) -> Result<Project> {
        let name = text::required_line(Field::Name, name, 60)?;
        let description = text::line(Field::Description, description, 100)?;
        self.write(|tx| {
            tx.execute("INSERT INTO projects (name, description) VALUES (?1, ?2)", params![name, description])?;
            project(tx, ProjectId(tx.last_insert_rowid()))
        })
    }

    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut query =
            self.conn.prepare("SELECT id, guid, name, description FROM projects ORDER BY fold(name), id")?;
        let rows = query.query_map([], read_project)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn project(&self, id: ProjectId) -> Result<Project> {
        project(&self.conn, id)
    }

    pub fn update_project(&mut self, id: ProjectId, name: &str, description: &str) -> Result<Project> {
        let name = text::required_line(Field::Name, name, 60)?;
        let description = text::line(Field::Description, description, 100)?;
        self.write(|tx| {
            let sql = "UPDATE projects SET name = ?2, description = ?3 WHERE id = ?1";
            affected(tx.execute(sql, params![id, name, description])?, Entity::Project)?;
            project(tx, id)
        })
    }

    /// Deletes the project with all its LVs.
    pub fn delete_project(&mut self, id: ProjectId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM projects WHERE id = ?1", [id])?, Entity::Project)
    }

    pub fn create_boq(&mut self, project_id: ProjectId, new: &NewBoq) -> Result<Boq> {
        let name = text::required_line(Field::Name, &new.name, 20)?;
        let title = text::required_line(Field::Title, &new.title, 60)?;
        let OzLayout { level_digits, item_digits } = new.layout;
        if !(1..=4).contains(&level_digits) || !(1..=9).contains(&item_digits) {
            return Err(Error::Invalid(Field::Layout, Problem::OutOfRange));
        }
        check_vat(new.vat_basis_points)?;
        self.write(|tx| {
            project(tx, project_id)?;
            let inserted = tx.execute(
                "INSERT INTO boqs (project_id, name, title, level_digits, item_digits, vat_basis_points)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![project_id, name, title, level_digits as i64, item_digits as i64, new.vat_basis_points],
            );
            or_taken(inserted, || Error::NameTaken(name.clone()))?;
            boq(tx, BoqId(tx.last_insert_rowid()))
        })
    }

    pub fn boqs(&self, project_id: ProjectId) -> Result<Vec<Boq>> {
        let sql = format!("SELECT {BOQ_COLUMNS} FROM boqs WHERE project_id = ?1 ORDER BY fold(name), id");
        let mut query = self.conn.prepare(&sql)?;
        let rows = query.query_map([project_id], read_boq)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The layout of the OZ stays, because the existing numbers depend on it.
    pub fn update_boq(&mut self, id: BoqId, name: &str, title: &str, vat_basis_points: u32) -> Result<Boq> {
        let name = text::required_line(Field::Name, name, 20)?;
        let title = text::required_line(Field::Title, title, 60)?;
        check_vat(vat_basis_points)?;
        self.write(|tx| {
            let updated = tx.execute(
                "UPDATE boqs SET name = ?2, title = ?3, vat_basis_points = ?4 WHERE id = ?1",
                params![id, name, title, vat_basis_points],
            );
            affected(or_taken(updated, || Error::NameTaken(name.clone()))?, Entity::Boq)?;
            boq(tx, id)
        })
    }

    pub fn delete_boq(&mut self, id: BoqId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM boqs WHERE id = ?1", [id])?, Entity::Boq)
    }

    /// Adds a Los or Titel, below `parent` or on the top level. Without a number it takes the next free one.
    pub fn add_section(
        &mut self,
        boq_id: BoqId,
        parent: Option<SectionId>,
        kind: SectionKind,
        number: Option<&str>,
        title: &str,
    ) -> Result<Section> {
        let title = text::section_title(title)?;
        self.write(|tx| {
            let layout = boq(tx, boq_id)?.layout;
            if let Some(parent) = parent {
                if kind == SectionKind::Lot {
                    return Err(Error::LotNotOnTopLevel);
                }
                let belongs: Option<BoqId> =
                    tx.query_row("SELECT boq_id FROM sections WHERE id = ?1", [parent], |row| row.get(0)).optional()?;
                if belongs != Some(boq_id) {
                    return Err(Error::NotFound(Entity::Section));
                }
                if exists(tx, "SELECT 1 FROM items WHERE section_id = ?1", parent)? {
                    return Err(Error::SectionHasItems);
                }
                let levels = level(tx, parent)? + 1;
                let length = levels * layout.level_digits + layout.item_digits;
                if levels > numbering::MAX_LEVELS || length > numbering::MAX_OZ_LENGTH {
                    return Err(Error::TooDeep);
                }
            } else {
                let mixed: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM sections WHERE boq_id = ?1 AND parent_id IS NULL AND kind <> ?2)",
                    params![boq_id, kind],
                    |row| row.get(0),
                )?;
                if mixed {
                    return Err(Error::LotsAndTitlesMixed);
                }
            }

            let number = match number {
                Some(number) => numbering::normalize(number, layout.level_digits)?,
                None => {
                    let sql = "SELECT number FROM sections WHERE boq_id = ?1 AND parent_id IS ?2";
                    let used = numbers(tx, sql, params![boq_id, parent])?;
                    numbering::next(used.iter().map(String::as_str), numbering::SECTION_STEP, layout.level_digits)?
                }
            };
            let inserted = tx.execute(
                "INSERT INTO sections (boq_id, parent_id, kind, number, title) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![boq_id, parent, kind, number, title],
            );
            or_taken(inserted, || Error::NumberTaken(number.clone()))?;
            section(tx, SectionId(tx.last_insert_rowid()))
        })
    }

    pub fn rename_section(&mut self, id: SectionId, title: &str) -> Result<Section> {
        let title = text::section_title(title)?;
        self.write(|tx| {
            let rows = tx.execute("UPDATE sections SET title = ?2 WHERE id = ?1", params![id, title])?;
            affected(rows, Entity::Section)?;
            section(tx, id)
        })
    }

    /// Deletes the title with everything in it.
    pub fn delete_section(&mut self, id: SectionId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM sections WHERE id = ?1", [id])?, Entity::Section)
    }

    pub fn add_item(&mut self, section_id: SectionId, new: &NewItem) -> Result<Item> {
        self.write(|tx| insert_item(tx, section_id, new))
    }

    pub fn item(&self, id: ItemId) -> Result<Item> {
        item(&self.conn, id)
    }

    pub fn update_item(&mut self, id: ItemId, patch: &ItemPatch) -> Result<Item> {
        self.write(|tx| {
            let mut changed = item(tx, id)?;
            if let Some(number) = &patch.number {
                changed.number = numbering::normalize(number, layout_of(tx, changed.section_id)?.item_digits)?;
            }
            if let Some(short_text) = &patch.short_text {
                changed.short_text = text::short_text(short_text)?;
            }
            if let Some(long_text) = &patch.long_text {
                changed.long_text = text::long_text(long_text)?;
            }
            if let Some(unit) = &patch.unit {
                changed.unit = text::unit(unit)?;
            }
            changed.quantity = patch.quantity.unwrap_or(changed.quantity);
            changed.unit_price = patch.unit_price.unwrap_or(changed.unit_price);
            changed.cost_group = patch.cost_group.unwrap_or(changed.cost_group);
            check_total(&changed)?;

            let updated = tx.execute(
                "UPDATE items SET number = ?2, short_text = ?3, long_text = ?4, quantity_milli = ?5, unit = ?6,
                                  unit_price_milli = ?7, cost_group = ?8
                 WHERE id = ?1",
                params![
                    id,
                    changed.number,
                    changed.short_text,
                    changed.long_text,
                    changed.quantity,
                    changed.unit,
                    changed.unit_price,
                    changed.cost_group
                ],
            );
            or_taken(updated, || Error::NumberTaken(changed.number.clone()))?;
            Ok(changed)
        })
    }

    /// Adds a copy at the end of the same title. It keeps its link to the catalogue.
    pub fn duplicate_item(&mut self, id: ItemId) -> Result<Item> {
        self.write(|tx| {
            let Item { section_id, short_text, long_text, quantity, unit, unit_price, cost_group, .. } = item(tx, id)?;
            let new = NewItem { number: None, short_text, long_text, quantity, unit, unit_price, cost_group };
            let copy = insert_item(tx, section_id, &new)?;
            tx.execute(
                "UPDATE items SET (catalog_entry_id, catalog_price_milli) =
                     (SELECT catalog_entry_id, catalog_price_milli FROM items WHERE id = ?2)
                 WHERE id = ?1",
                params![copy.id, id],
            )?;
            item(tx, copy.id)
        })
    }

    pub fn delete_item(&mut self, id: ItemId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?, Entity::Item)
    }

    /// Reads a whole LV, as it was at one moment.
    pub fn boq_tree(&self, id: BoqId) -> Result<BoqTree> {
        let tx = self.conn.unchecked_transaction()?;
        let boq = boq(&tx, id)?;

        let mut items: HashMap<SectionId, Vec<Item>> = HashMap::new();
        let sql = format!(
            "SELECT {ITEM_COLUMNS} FROM items JOIN sections ON sections.id = items.section_id
             WHERE sections.boq_id = ?1 ORDER BY items.number"
        );
        for item in tx.prepare(&sql)?.query_map([id], read_item)? {
            let item = item?;
            items.entry(item.section_id).or_default().push(item);
        }

        let mut sections: HashMap<Option<SectionId>, Vec<Section>> = HashMap::new();
        let sql = format!("SELECT {SECTION_COLUMNS} FROM sections WHERE boq_id = ?1 ORDER BY number");
        for section in tx.prepare(&sql)?.query_map([id], read_section)? {
            let section = section?;
            sections.entry(section.parent_id).or_default().push(section);
        }

        Ok(BoqTree { boq, sections: build(None, "", &mut sections, &mut items) })
    }
}

fn build(
    parent: Option<SectionId>,
    prefix: &str,
    sections: &mut HashMap<Option<SectionId>, Vec<Section>>,
    items: &mut HashMap<SectionId, Vec<Item>>,
) -> Vec<SectionNode> {
    let own = sections.remove(&parent).unwrap_or_default();
    own.into_iter()
        .map(|section| {
            let oz = format!("{prefix}{}", section.number);
            let below = format!("{oz}.");
            let children = build(Some(section.id), &below, sections, items);
            let items = items.remove(&section.id).unwrap_or_default();
            let items =
                items.into_iter().map(|item| ItemNode { oz: format!("{below}{}", item.number), item }).collect();
            SectionNode { section, oz, children, items }
        })
        .collect()
}

/// Adds a position within a running transaction.
pub(super) fn insert_item(conn: &Connection, section_id: SectionId, new: &NewItem) -> Result<Item> {
    let short_text = text::short_text(&new.short_text)?;
    let long_text = text::long_text(&new.long_text)?;
    let unit = text::unit(&new.unit)?;
    if let Some(price) = new.unit_price {
        Money::total(new.quantity, price)?;
    }
    let digits = layout_of(conn, section_id)?.item_digits;
    if exists(conn, "SELECT 1 FROM sections WHERE parent_id = ?1", section_id)? {
        return Err(Error::SectionHasSubsections);
    }
    let number = match &new.number {
        Some(number) => numbering::normalize(number, digits)?,
        None => {
            let used = numbers(conn, "SELECT number FROM items WHERE section_id = ?1", [section_id])?;
            numbering::next(used.iter().map(String::as_str), numbering::ITEM_STEP, digits)?
        }
    };
    let inserted = conn.execute(
        "INSERT INTO items (section_id, number, short_text, long_text, quantity_milli, unit, unit_price_milli, cost_group)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![section_id, number, short_text, long_text, new.quantity, unit, new.unit_price, new.cost_group],
    );
    or_taken(inserted, || Error::NumberTaken(number.clone()))?;
    item(conn, ItemId(conn.last_insert_rowid()))
}

pub(super) fn item(conn: &Connection, id: ItemId) -> Result<Item> {
    let sql = format!("SELECT {ITEM_COLUMNS} FROM items WHERE id = ?1");
    found(conn.query_row(&sql, [id], read_item), Entity::Item)
}

fn check_vat(basis_points: u32) -> Result<()> {
    if basis_points > 10_000 { Err(Error::Invalid(Field::Vat, Problem::OutOfRange)) } else { Ok(()) }
}

fn check_total(item: &Item) -> Result<()> {
    match item.unit_price {
        Some(price) => Money::total(item.quantity, price).map(|_| ()),
        None => Ok(()),
    }
}

fn project(conn: &Connection, id: ProjectId) -> Result<Project> {
    let sql = "SELECT id, guid, name, description FROM projects WHERE id = ?1";
    found(conn.query_row(sql, [id], read_project), Entity::Project)
}

fn boq(conn: &Connection, id: BoqId) -> Result<Boq> {
    found(conn.query_row(&format!("SELECT {BOQ_COLUMNS} FROM boqs WHERE id = ?1"), [id], read_boq), Entity::Boq)
}

fn section(conn: &Connection, id: SectionId) -> Result<Section> {
    let sql = format!("SELECT {SECTION_COLUMNS} FROM sections WHERE id = ?1");
    found(conn.query_row(&sql, [id], read_section), Entity::Section)
}

fn layout_of(conn: &Connection, section_id: SectionId) -> Result<OzLayout> {
    let sql = "SELECT boqs.level_digits, boqs.item_digits FROM sections JOIN boqs ON boqs.id = sections.boq_id
               WHERE sections.id = ?1";
    let layout = conn.query_row(sql, [section_id], |row| {
        Ok(OzLayout { level_digits: digits(row, 0)?, item_digits: digits(row, 1)? })
    });
    found(layout, Entity::Section)
}

/// 1 for a title on the top level.
fn level(conn: &Connection, id: SectionId) -> Result<usize> {
    let sql = "WITH RECURSIVE up (id, parent_id) AS (
                   SELECT id, parent_id FROM sections WHERE id = ?1
                   UNION ALL
                   SELECT s.id, s.parent_id FROM sections s JOIN up ON s.id = up.parent_id
               )
               SELECT count(*) FROM up";
    let levels: u32 = conn.query_row(sql, [id], |row| row.get(0))?;
    Ok(levels as usize)
}

fn exists(conn: &Connection, sql: &str, id: SectionId) -> Result<bool> {
    Ok(conn.query_row(sql, [id], |_| Ok(())).optional()?.is_some())
}

fn numbers(conn: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Vec<String>> {
    let mut query = conn.prepare(sql)?;
    let rows = query.query_map(params, |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn digits(row: &Row<'_>, column: usize) -> rusqlite::Result<usize> {
    row.get::<_, u8>(column).map(usize::from)
}

fn read_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project { id: row.get(0)?, guid: row.get(1)?, name: row.get(2)?, description: row.get(3)? })
}

fn read_boq(row: &Row<'_>) -> rusqlite::Result<Boq> {
    Ok(Boq {
        id: row.get(0)?,
        guid: row.get(1)?,
        project_id: row.get(2)?,
        name: row.get(3)?,
        title: row.get(4)?,
        layout: OzLayout { level_digits: digits(row, 5)?, item_digits: digits(row, 6)? },
        vat_basis_points: row.get(7)?,
    })
}

fn read_section(row: &Row<'_>) -> rusqlite::Result<Section> {
    Ok(Section {
        id: row.get(0)?,
        guid: row.get(1)?,
        parent_id: row.get(2)?,
        kind: row.get(3)?,
        number: row.get(4)?,
        title: row.get(5)?,
    })
}

fn read_item(row: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get(0)?,
        guid: row.get(1)?,
        section_id: row.get(2)?,
        number: row.get(3)?,
        short_text: row.get(4)?,
        long_text: row.get(5)?,
        quantity: row.get(6)?,
        unit: row.get(7)?,
        unit_price: row.get(8)?,
        cost_group: row.get(9)?,
        catalog_entry_id: row.get(10)?,
        catalog_price: row.get(11)?,
    })
}

impl ToSql for SectionKind {
    fn to_sql(&self, target: Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Self::Lot => "lot",
            Self::Title => "title",
        }
        .to_sql(target)
    }
}

impl FromSql for SectionKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "lot" => Ok(Self::Lot),
            "title" => Ok(Self::Title),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}
