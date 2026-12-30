//! The own company and the offers.

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Store, found, real_date, today};
use crate::error::{Entity, Error, Field, Problem, Result};
use crate::i18n::{Lang, Text};
use crate::model::{BoqId, Company, Offer};
use crate::{pdf, text};

const MAX_TEXT: usize = 5_000;

const INTRO: Text = Text::new(
    "Sehr geehrte Damen und Herren,\n\nvielen Dank für Ihre Anfrage. Gerne bieten wir Ihnen die folgenden Leistungen an:",
    "Dear Sir or Madam,\n\nthank you for your enquiry. We are pleased to offer you the following work:",
);
const CLOSING: Text = Text::new(
    "Wir freuen uns auf Ihren Auftrag.\n\nMit freundlichen Grüßen",
    "We look forward to your order.\n\nYours faithfully",
);

impl Store {
    /// Empty until it has been filled in.
    pub fn company(&self) -> Result<Company> {
        let sql = "SELECT name, address, contact, footer, logo FROM company";
        let row = self.conn.query_row(sql, [], |row| {
            Ok(Company {
                name: row.get(0)?,
                address: row.get(1)?,
                contact: row.get(2)?,
                footer: row.get(3)?,
                logo: row.get(4)?,
            })
        });
        Ok(row.optional()?.unwrap_or_default())
    }

    pub fn save_company(&mut self, new: &Company) -> Result<Company> {
        let company = Company {
            name: text::required_line(Field::Name, &new.name, 100)?,
            address: text::block(Field::Address, &new.address)?,
            contact: text::block(Field::Contact, &new.contact)?,
            footer: text::block(Field::Footer, &new.footer)?,
            logo: new.logo.clone(),
        };
        if let Some(logo) = &company.logo {
            pdf::check_logo(logo)?;
        }
        self.conn.execute(
            "INSERT OR REPLACE INTO company (id, name, address, contact, footer, logo) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
            params![company.name, company.address, company.contact, company.footer, company.logo],
        )?;
        Ok(company)
    }

    /// The offer for an LV. As long as none is stored, a suggestion made from earlier offers.
    pub fn offer(&self, id: BoqId, lang: Lang) -> Result<Offer> {
        let conn = &self.conn;
        let sql = "SELECT project_id, client FROM boqs LEFT JOIN tenders ON boq_id = id WHERE id = ?1";
        let (project, tender_client): (i64, Option<String>) =
            found(conn.query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?))), Entity::Boq)?;
        if let Some(offer) = stored(conn, "boq_id = ?1", id.0)? {
            return Ok(offer);
        }
        let last = stored(conn, "?1 = ?1", 0)?;
        let same_project = stored(conn, "boq_id IN (SELECT id FROM boqs WHERE project_id = ?1)", project)?;
        let date = today(conn)?;
        Ok(Offer {
            number: free_number(conn, last.as_ref(), &date)?,
            valid_until: conn.query_row("SELECT date(?1, '+30 days')", [&date], |row| row.get(0))?,
            date,
            client: tender_client
                .filter(|client| !client.is_empty())
                .or_else(|| same_project.map(|offer| offer.client))
                .unwrap_or_default(),
            intro: last.as_ref().map_or_else(|| INTRO.get(lang).to_owned(), |offer| offer.intro.clone()),
            closing: last.as_ref().map_or_else(|| CLOSING.get(lang).to_owned(), |offer| offer.closing.clone()),
            long_texts: last.is_none_or(|offer| offer.long_texts),
        })
    }

    pub fn save_offer(&mut self, id: BoqId, new: &Offer) -> Result<Offer> {
        let number = text::required_line(Field::OfferNumber, &new.number, 40)?;
        let client = text::block(Field::Client, &new.client)?;
        let intro = text::lines(Field::Intro, &new.intro, MAX_TEXT)?;
        let closing = text::lines(Field::Closing, &new.closing, MAX_TEXT)?;
        self.write(|tx| {
            found(tx.query_row("SELECT 1 FROM boqs WHERE id = ?1", [id], |_| Ok(())), Entity::Boq)?;
            let date = real_date(tx, Field::Date, &new.date)?;
            let valid_until = match &new.valid_until {
                Some(until) => Some(real_date(tx, Field::ValidUntil, until)?),
                None => None,
            };
            // Both are written as YYYY-MM-DD, so the order of the texts is that of the days.
            if valid_until.as_ref().is_some_and(|until| *until < date) {
                return Err(Error::Invalid(Field::ValidUntil, Problem::BeforeOfferDate));
            }
            let offer = Offer { number, date, valid_until, client, intro, closing, long_texts: new.long_texts };
            tx.execute(
                "INSERT OR REPLACE INTO offers
                     (boq_id, number, offer_date, valid_until, client, intro, closing, long_texts)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    offer.number,
                    offer.date,
                    offer.valid_until,
                    offer.client,
                    offer.intro,
                    offer.closing,
                    offer.long_texts
                ],
            )?;
            Ok(offer)
        })
    }
}

/// The latest offer that meets the condition.
fn stored(conn: &Connection, condition: &str, value: i64) -> Result<Option<Offer>> {
    let sql = format!(
        "SELECT number, offer_date, valid_until, client, intro, closing, long_texts FROM offers
         WHERE {condition} ORDER BY offer_date DESC, boq_id DESC LIMIT 1"
    );
    Ok(conn.query_row(&sql, [value], read_offer).optional()?)
}

fn read_offer(row: &Row<'_>) -> rusqlite::Result<Offer> {
    Ok(Offer {
        number: row.get(0)?,
        date: row.get(1)?,
        valid_until: row.get(2)?,
        client: row.get(3)?,
        intro: row.get(4)?,
        closing: row.get(5)?,
        long_texts: row.get(6)?,
    })
}

/// Continues the numbers of the earlier offers, or starts with `2026-001`.
fn free_number(conn: &Connection, last: Option<&Offer>, today: &str) -> Result<String> {
    let year = today.get(..4).unwrap_or_default();
    let mut number = match last {
        Some(last) => following(&last.number, last.date.get(..4).unwrap_or_default(), year),
        None => format!("{year}-001"),
    };
    let mut taken = conn.prepare("SELECT 1 FROM offers WHERE number = ?1")?;
    while !number.is_empty() && taken.exists([&number])? {
        number = following(&number, year, year);
    }
    Ok(number)
}

/// Counts the figures at the end up by one. In a new year they start again, if the number
/// names the year. Empty if there is nothing to count.
fn following(number: &str, its_year: &str, year: &str) -> String {
    let head = number.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &number[head.len()..];
    let width = digits.len();
    if its_year != year && head.contains(its_year) {
        return format!("{}{:0width$}", head.replacen(its_year, year, 1), 1);
    }
    digits.parse::<u64>().ok().and_then(|n| n.checked_add(1)).map_or_else(String::new, |n| format!("{head}{n:0width$}"))
}

#[cfg(test)]
mod tests {
    use super::following;

    #[test]
    fn numbers_go_on() {
        assert_eq!(following("2026-009", "2026", "2026"), "2026-010");
        assert_eq!(following("A 99", "2026", "2026"), "A 100");
        assert_eq!(following("2026-014", "2026", "2027"), "2027-001");
        assert_eq!(following("A 7", "2026", "2027"), "A 8");
        assert_eq!(following("Musterhaus", "2026", "2026"), "");
        assert_eq!(following("18446744073709551615", "2026", "2026"), "");
        assert_eq!(following("", "2026", "2026"), "");
    }
}
