//! The Leistungskatalog: reusable texts with dated prices.

use std::collections::HashMap;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, Row, params};

use super::boq::{insert_item, item};
use super::{Store, affected, found};
use crate::error::{Entity, Error, Field, Problem, Result};
use crate::model::{
    BoqId, CatalogEntry, CatalogEntryId, CatalogPrice, CatalogPriceId, CatalogText, Item, ItemId, NewCatalogPrice,
    NewItem, PriceSource, SectionId,
};
use crate::number::{Quantity, UnitPrice};
use crate::{placeholder, text};

/// The price of `catalog_entries.id` that applies today: the latest one that has begun.
const PRICE_TODAY: &str = "(SELECT p.unit_price_milli FROM catalog_prices p
      WHERE p.entry_id = catalog_entries.id AND p.valid_from <= date('now', 'localtime')
      ORDER BY p.valid_from DESC, p.id DESC LIMIT 1)";

impl Store {
    pub fn add_catalog_entry(&mut self, new: &CatalogText, price: Option<&NewCatalogPrice>) -> Result<CatalogEntry> {
        self.write(|tx| insert_entry(tx, new, price))
    }

    /// Replaces the texts. Positions made from the entry keep theirs.
    pub fn update_catalog_entry(&mut self, id: CatalogEntryId, new: &CatalogText) -> Result<CatalogEntry> {
        let new = clean(new)?;
        self.write(|tx| {
            let rows = tx.execute(
                "UPDATE catalog_entries SET short_text = ?2, long_text = ?3, unit = ?4, trade = ?5, cost_group = ?6
                 WHERE id = ?1",
                params![id, new.short_text, new.long_text, new.unit, new.trade, new.cost_group],
            )?;
            affected(rows, Entity::CatalogEntry)?;
            entry(tx, id)
        })
    }

    /// Deletes the entry with its prices. Positions made from it stay as they are.
    pub fn delete_catalog_entry(&mut self, id: CatalogEntryId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM catalog_entries WHERE id = ?1", [id])?, Entity::CatalogEntry)
    }

    pub fn catalog_entry(&self, id: CatalogEntryId) -> Result<CatalogEntry> {
        entry(&self.conn, id)
    }

    /// Finds entries that contain all words of the query, also inside compound words:
    /// "beton" finds "Stahlbetonwand". Hits in the short text come first. An empty query lists everything.
    pub fn search_catalog(&self, query: &str, limit: usize) -> Result<Vec<CatalogEntry>> {
        let query = text::fold(query);
        // SQLite counts in i64.
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let words: Vec<&str> = query.split_whitespace().collect();
        let all_in = |column: &str| {
            let conditions: Vec<String> = (1..=words.len()).map(|i| format!("instr({column}, ?{i}) > 0")).collect();
            if conditions.is_empty() { "1".to_owned() } else { conditions.join(" AND ") }
        };
        let sql = format!(
            "SELECT id, short_text, long_text, unit, trade, cost_group, {PRICE_TODAY}
             FROM (SELECT *, fold(short_text) AS short, fold(short_text || ' ' || trade || ' ' || long_text) AS everything
                   FROM catalog_entries) AS catalog_entries
             WHERE {}
             ORDER BY {} DESC, short, id LIMIT {limit}",
            all_in("everything"),
            all_in("short"),
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(words), read_entry)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_catalog_price(&mut self, id: CatalogEntryId, new: &NewCatalogPrice) -> Result<CatalogPrice> {
        self.write(|tx| {
            entry(tx, id)?;
            insert_price(tx, id, new)
        })
    }

    /// All prices of an entry, the newest first.
    pub fn catalog_prices(&self, id: CatalogEntryId) -> Result<Vec<CatalogPrice>> {
        let sql = "SELECT id, unit_price_milli, valid_from, source, note FROM catalog_prices
                   WHERE entry_id = ?1 ORDER BY valid_from DESC, id DESC";
        let mut query = self.conn.prepare(sql)?;
        let rows = query.query_map([id], read_price)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// For prices entered by mistake.
    pub fn delete_catalog_price(&mut self, id: CatalogPriceId) -> Result<()> {
        affected(self.conn.execute("DELETE FROM catalog_prices WHERE id = ?1", [id])?, Entity::CatalogPrice)
    }

    /// Copies an entry into an LV with today's price. Later changes to the catalogue do not reach the position.
    /// `values` fills the placeholders; those left open are reported by the check.
    pub fn insert_from_catalog(
        &mut self,
        section_id: SectionId,
        id: CatalogEntryId,
        quantity: Quantity,
        values: &HashMap<String, String>,
    ) -> Result<Item> {
        self.write(|tx| {
            let entry = entry(tx, id)?;
            let new = NewItem {
                number: None,
                short_text: placeholder::fill(&entry.short_text, values),
                long_text: placeholder::fill(&entry.long_text, values),
                quantity,
                unit: entry.unit,
                unit_price: entry.price,
                cost_group: entry.cost_group,
            };
            let created = insert_item(tx, section_id, &new)?;
            tx.execute(
                "UPDATE items SET catalog_entry_id = ?2, catalog_price_milli = ?3 WHERE id = ?1",
                params![created.id, id, entry.price],
            )?;
            item(tx, created.id)
        })
    }

    /// Makes a new catalogue entry from a position, with its price dated today.
    pub fn save_item_to_catalog(&mut self, id: ItemId, trade: &str) -> Result<CatalogEntry> {
        self.write(|tx| {
            let item = item(tx, id)?;
            let new = CatalogText {
                short_text: item.short_text,
                long_text: item.long_text,
                unit: item.unit,
                trade: trade.to_owned(),
                cost_group: item.cost_group,
            };
            let price = item.unit_price.map(|price| NewCatalogPrice {
                price,
                valid_from: None,
                source: PriceSource::Offer,
                note: String::new(),
            });
            insert_entry(tx, &new, price.as_ref())
        })
    }

    /// Positions whose catalogue price has changed since they were inserted, with the price of today.
    pub fn outdated_catalog_prices(&self, id: BoqId) -> Result<HashMap<ItemId, UnitPrice>> {
        let sql = format!(
            "SELECT item_id, today FROM (
                 SELECT items.id AS item_id, items.catalog_price_milli AS then_price, {PRICE_TODAY} AS today
                 FROM items
                 JOIN sections ON sections.id = items.section_id
                 JOIN catalog_entries ON catalog_entries.id = items.catalog_entry_id
                 WHERE sections.boq_id = ?1)
             WHERE today IS NOT NULL AND today IS NOT then_price"
        );
        let mut query = self.conn.prepare(&sql)?;
        let rows = query.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn clean(new: &CatalogText) -> Result<CatalogText> {
    let short_text = text::short_text(&new.short_text)?;
    let unit = text::unit(&new.unit)?;
    if short_text.is_empty() {
        return Err(Error::Invalid(Field::ShortText, Problem::Empty));
    }
    if unit.is_empty() {
        return Err(Error::Invalid(Field::Unit, Problem::Empty));
    }
    Ok(CatalogText {
        short_text,
        long_text: text::long_text(&new.long_text)?,
        unit,
        trade: text::note(Field::Trade, &new.trade)?,
        cost_group: new.cost_group,
    })
}

fn insert_entry(conn: &Connection, new: &CatalogText, price: Option<&NewCatalogPrice>) -> Result<CatalogEntry> {
    let new = clean(new)?;
    conn.execute(
        "INSERT INTO catalog_entries (short_text, long_text, unit, trade, cost_group) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new.short_text, new.long_text, new.unit, new.trade, new.cost_group],
    )?;
    let id = CatalogEntryId(conn.last_insert_rowid());
    if let Some(price) = price {
        insert_price(conn, id, price)?;
    }
    entry(conn, id)
}

fn insert_price(conn: &Connection, id: CatalogEntryId, new: &NewCatalogPrice) -> Result<CatalogPrice> {
    let note = text::note(Field::Note, &new.note)?;
    let valid_from = match &new.valid_from {
        None => conn.query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))?,
        Some(date) => {
            // SQLite turns 30 February into 2 March, so only an unchanged date is a real one.
            let real: Option<String> = conn.query_row("SELECT date(?1)", [date], |row| row.get(0))?;
            real.filter(|real| real == date).ok_or(Error::Invalid(Field::Date, Problem::NotADate))?
        }
    };
    conn.execute(
        "INSERT INTO catalog_prices (entry_id, unit_price_milli, valid_from, source, note) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, new.price, valid_from, new.source, note],
    )?;
    let price_id = CatalogPriceId(conn.last_insert_rowid());
    Ok(CatalogPrice { id: price_id, price: new.price, valid_from, source: new.source, note })
}

fn entry(conn: &Connection, id: CatalogEntryId) -> Result<CatalogEntry> {
    let sql = format!(
        "SELECT id, short_text, long_text, unit, trade, cost_group, {PRICE_TODAY} FROM catalog_entries WHERE id = ?1"
    );
    found(conn.query_row(&sql, [id], read_entry), Entity::CatalogEntry)
}

fn read_entry(row: &Row<'_>) -> rusqlite::Result<CatalogEntry> {
    Ok(CatalogEntry {
        id: row.get(0)?,
        short_text: row.get(1)?,
        long_text: row.get(2)?,
        unit: row.get(3)?,
        trade: row.get(4)?,
        cost_group: row.get(5)?,
        price: row.get(6)?,
    })
}

fn read_price(row: &Row<'_>) -> rusqlite::Result<CatalogPrice> {
    Ok(CatalogPrice {
        id: row.get(0)?,
        price: row.get(1)?,
        valid_from: row.get(2)?,
        source: row.get(3)?,
        note: row.get(4)?,
    })
}

impl ToSql for PriceSource {
    fn to_sql(&self, target: Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Self::Calculation => "calculation",
            Self::Supplier => "supplier",
            Self::Offer => "offer",
            Self::Other => "other",
        }
        .to_sql(target)
    }
}

impl FromSql for PriceSource {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "calculation" => Ok(Self::Calculation),
            "supplier" => Ok(Self::Supplier),
            "offer" => Ok(Self::Offer),
            "other" => Ok(Self::Other),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}
