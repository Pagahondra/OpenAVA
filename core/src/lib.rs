//! Domain logic of OpenAVA. No UI and no network code lives here.

pub mod check;
mod date;
pub mod din276;
mod error;
pub mod gaeb;
pub mod i18n;
mod location;
pub mod model;
mod number;
mod numbering;
pub mod pdf;
pub mod placeholder;
mod store;
mod text;

pub use date::{format_date, parse_date};
pub use error::{Entity, Error, Field, Problem, Result};
pub use location::database_path;
pub use number::{Money, Percent, Quantity, UnitPrice, format_percent, parse_percent};
pub use store::{BACKUP_ENDING, Store};
