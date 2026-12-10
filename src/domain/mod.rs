//! Plain domain types and rules. Knows nothing about the GUI, the database or
//! PDF rendering; other modules build on it.

mod address;
mod bill;
mod client;
mod iban;
mod item_template;
mod reference;

pub use address::Address;
pub use bill::{Bill, BillItem, BillStatus};
pub use client::Client;
pub use iban::validate_iban;
pub use item_template::ItemTemplate;
