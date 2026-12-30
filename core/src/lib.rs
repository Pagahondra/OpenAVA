//! Domain logic of OpenAVA. No UI and no network code lives here.

pub mod check;
pub mod din276;
mod error;
pub mod i18n;
pub mod model;
mod number;
mod numbering;
pub mod placeholder;
mod store;
mod text;

pub use error::{Entity, Error, Field, Problem, Result};
pub use number::{Money, Quantity, UnitPrice};
pub use store::Store;
