use std::fmt;

use crate::gaeb::GaebError;
use crate::i18n::{Lang, Text};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong in the core. `Display` is English, for logs and
/// assistants; [`Error::message`] is what a person sees.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    Database(rusqlite::Error),
    /// The file is a SQLite database of another application.
    NotOpenAva,
    /// The file was written by a newer version of OpenAVA.
    NewerSchema,
    /// A backup that is incomplete or was changed.
    DamagedBackup,
    BackupFailed(String),
    /// Without a copy in the old format, a file is not upgraded.
    NoCopyBeforeUpgrade(String),
    NotFound(Entity),
    Invalid(Field, Problem),
    /// Another title or position already has this number.
    NumberTaken(String),
    /// Another LV of the project already has this name.
    NameTaken(String),
    /// No free number is left with the digits of this LV.
    NumbersExhausted,
    SectionHasItems,
    SectionHasSubsections,
    LotNotOnTopLevel,
    /// There is no position before it that an alternative could replace.
    NothingToReplace,
    /// Others are alternatives to this position.
    HasAlternatives,
    LotsAndTitlesMixed,
    TooDeep,
    /// An offer needs a sender.
    CompanyMissing,
    Pdf(String),
    Gaeb(GaebError),
    /// The LV came from a client. Only prices and what the client left open can be filled in.
    Locked,
    /// Quantity × unit price exceeds what GAEB can represent.
    TotalTooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    Project,
    Boq,
    Section,
    Item,
    CatalogEntry,
    CatalogPrice,
    BidderText,
    Surcharge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Title,
    Description,
    Number,
    ShortText,
    LongText,
    Quantity,
    Unit,
    UnitPrice,
    CostGroup,
    Vat,
    Trade,
    Date,
    Note,
    Layout,
    Address,
    Contact,
    Footer,
    Logo,
    OfferNumber,
    ValidUntil,
    Client,
    Intro,
    Closing,
    BidderText,
    Surcharge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Empty,
    TooLong(usize),
    TooManyLines(usize),
    /// Only digits, A–Z, a–z and `_`, and not just zeros or underscores.
    BadNumber,
    NotANumber,
    TooManyDecimals(u32),
    OutOfRange,
    NotADate,
    /// Not a PNG or JPEG, or a very large one.
    NotAPicture,
    BeforeOfferDate,
    Unknown,
}

impl Entity {
    const fn text(self) -> Text {
        match self {
            Self::Project => Text::new("Projekt", "project"),
            Self::Boq => Text::new("Leistungsverzeichnis", "LV"),
            Self::Section => Text::new("Titel", "section"),
            Self::Item => Text::new("Position", "item"),
            Self::CatalogEntry => Text::new("Katalogeintrag", "catalogue entry"),
            Self::CatalogPrice => Text::new("Katalogpreis", "catalogue price"),
            Self::BidderText => Text::new("Bieterangabe", "gap for the bidder"),
            Self::Surcharge => Text::new("Zuschlagsposition", "Zuschlagsposition"),
        }
    }
}

impl Field {
    const fn text(self) -> Text {
        match self {
            Self::Name => Text::new("Name", "name"),
            Self::Title => Text::new("Bezeichnung", "title"),
            Self::Description => Text::new("Beschreibung", "description"),
            Self::Number => Text::new("Nummer", "number"),
            Self::ShortText => Text::new("Kurztext", "short text"),
            Self::LongText => Text::new("Langtext", "long text"),
            Self::Quantity => Text::new("Menge", "quantity"),
            Self::Unit => Text::new("Einheit", "unit"),
            Self::UnitPrice => Text::new("Einheitspreis", "unit price"),
            Self::CostGroup => Text::new("Kostengruppe", "cost group"),
            Self::Vat => Text::new("Umsatzsteuer", "VAT"),
            Self::Trade => Text::new("Gewerk", "trade"),
            Self::Date => Text::new("Datum", "date"),
            Self::Note => Text::new("Notiz", "note"),
            Self::Layout => Text::new("Aufbau der Ordnungszahl", "layout of the OZ"),
            Self::Address => Text::new("Anschrift", "address"),
            Self::Contact => Text::new("Kontakt", "contact"),
            Self::Footer => Text::new("Fußzeile", "footer"),
            Self::Logo => Text::new("Logo", "logo"),
            Self::OfferNumber => Text::new("Angebotsnummer", "offer number"),
            Self::ValidUntil => Text::new("Gültig bis", "valid until"),
            Self::Client => Text::new("Empfänger", "client"),
            Self::Intro => Text::new("Einleitung", "opening text"),
            Self::Closing => Text::new("Schlusstext", "closing text"),
            Self::BidderText => Text::new("Bieterangabe", "gap for the bidder"),
            Self::Surcharge => Text::new("Zuschlag", "surcharge"),
        }
    }
}

impl Problem {
    fn message(self, lang: Lang) -> String {
        let text = match self {
            Self::TooLong(max) => {
                return match lang {
                    Lang::De => format!("höchstens {max} Zeichen erlaubt"),
                    Lang::En => format!("at most {max} characters allowed"),
                };
            }
            Self::TooManyLines(max) => {
                return match lang {
                    Lang::De => format!("höchstens {max} Zeilen erlaubt"),
                    Lang::En => format!("at most {max} lines allowed"),
                };
            }
            Self::TooManyDecimals(max) => {
                return match lang {
                    Lang::De => format!("höchstens {max} Nachkommastellen erlaubt"),
                    Lang::En => format!("at most {max} decimals allowed"),
                };
            }
            Self::Empty => Text::new("darf nicht leer sein", "must not be empty"),
            Self::BadNumber => Text::new(
                "nur Ziffern, Buchstaben ohne Umlaute und _ erlaubt, nicht nur Nullen",
                "only digits, A-Z, a-z and _ allowed, and not just zeros",
            ),
            Self::NotANumber => Text::new("ist keine gültige Zahl", "is not a valid number"),
            Self::OutOfRange => Text::new("liegt außerhalb des erlaubten Bereichs", "is out of range"),
            Self::NotADate => Text::new("ist kein gültiges Datum", "is not a valid date (YYYY-MM-DD)"),
            Self::NotAPicture => Text::new(
                "ist kein lesbares PNG- oder JPEG-Bild bis 5 MB und 4000 × 4000 Punkte",
                "is not a readable PNG or JPEG picture of at most 5 MB and 4000 × 4000 pixels",
            ),
            Self::BeforeOfferDate => Text::new("liegt vor dem Angebotsdatum", "is before the date of the offer"),
            Self::Unknown => Text::new("ist nicht bekannt", "is unknown"),
        };
        text.get(lang).to_owned()
    }
}

impl Error {
    pub fn message(&self, lang: Lang) -> String {
        let text = match self {
            Self::Database(e) => {
                return match lang {
                    Lang::De => format!("Datenbankfehler: {e}"),
                    Lang::En => format!("database error: {e}"),
                };
            }
            Self::Pdf(e) => {
                return match lang {
                    Lang::De => format!("Das PDF konnte nicht erstellt werden: {e}"),
                    Lang::En => format!("the PDF could not be created: {e}"),
                };
            }
            Self::BackupFailed(e) => {
                return match lang {
                    Lang::De => format!("Die Sicherung konnte nicht geschrieben werden: {e}"),
                    Lang::En => format!("the backup could not be written: {e}"),
                };
            }
            Self::NoCopyBeforeUpgrade(e) => {
                return match lang {
                    Lang::De => format!(
                        "Diese Version stellt die Daten auf ein neues Format um. Vorher legt sie eine Kopie an, und das \
                         ist nicht gelungen: {e}. Die Daten sind unverändert"
                    ),
                    Lang::En => format!(
                        "this version changes the format of the data. It makes a copy first, and that failed: {e}. \
                         The data are unchanged"
                    ),
                };
            }
            Self::Gaeb(e) => return e.message(lang),
            Self::NotFound(entity) => {
                let name = entity.text().get(lang);
                return match lang {
                    Lang::De => format!("{name} nicht gefunden"),
                    Lang::En => format!("{name} not found"),
                };
            }
            Self::Invalid(field, problem) => {
                return format!("{}: {}", field.text().get(lang), problem.message(lang));
            }
            Self::NumberTaken(number) => {
                return match lang {
                    Lang::De => format!("Die Nummer {number} ist hier schon vergeben"),
                    Lang::En => format!("number {number} is already taken here"),
                };
            }
            Self::NameTaken(name) => {
                return match lang {
                    Lang::De => format!("Im Projekt gibt es schon ein LV „{name}“"),
                    Lang::En => format!("the project already has an LV named {name:?}"),
                };
            }
            Self::NotOpenAva => {
                Text::new("Die Datei ist keine OpenAVA-Datenbank", "the file is not an OpenAVA database")
            }
            Self::DamagedBackup => {
                Text::new("Die Sicherung ist beschädigt oder unvollständig", "the backup is damaged or incomplete")
            }
            Self::NewerSchema => Text::new(
                "Die Datei stammt aus einer neueren Version von OpenAVA",
                "the file was written by a newer version of OpenAVA",
            ),
            Self::Locked => Text::new(
                "Das LV stammt vom Auftraggeber; ändern lassen sich nur Preise und offene Angaben",
                "the LV is the client's; only prices and what was left open can be changed",
            ),
            Self::NumbersExhausted => Text::new("Hier ist keine Nummer mehr frei", "no free number is left here"),
            Self::SectionHasItems => Text::new(
                "Der Titel enthält schon Positionen und kann keine Untertitel aufnehmen",
                "the section already holds items and cannot take subsections",
            ),
            Self::SectionHasSubsections => Text::new(
                "Der Titel enthält Untertitel; Positionen gehören in die unterste Ebene",
                "the section holds subsections; items belong on the lowest level",
            ),
            Self::NothingToReplace => Text::new(
                "Vor dieser Position steht im Titel keine, zu der sie eine Alternative sein könnte",
                "no position before it in the title that it could be an alternative to",
            ),
            Self::HasAlternatives => Text::new(
                "Zu dieser Position gibt es Alternativen; sie kann nicht selbst eine sein",
                "the position has alternatives and cannot be one itself",
            ),
            Self::LotNotOnTopLevel => {
                Text::new("Lose sind nur auf der obersten Ebene erlaubt", "lots are only allowed on the top level")
            }
            Self::LotsAndTitlesMixed => Text::new(
                "Auf der obersten Ebene stehen entweder nur Lose oder nur Titel",
                "the top level holds either only lots or only titles",
            ),
            Self::TooDeep => Text::new(
                "Mehr Gliederungsebenen lässt der Aufbau der Ordnungszahl nicht zu",
                "the layout of the OZ does not allow more levels",
            ),
            Self::CompanyMissing => Text::new(
                "Für ein Angebot fehlen noch die eigenen Firmendaten",
                "an offer needs the data of your own company first",
            ),
            Self::TotalTooLarge => Text::new("Der Gesamtpreis ist zu groß", "the total price is too large"),
        };
        text.get(lang).to_owned()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(e) => Some(e),
            _ => None,
        }
    }
}

impl From<GaebError> for Error {
    fn from(e: GaebError) -> Self {
        Self::Gaeb(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}
