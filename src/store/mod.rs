//! Persistence: the SQLite database file, managed with Diesel. The only module
//! that knows about Diesel; everything else sees `Database` and domain types.
//!
//! `Database` methods are split by entity, each file adding its own `impl` block:
//! - `open.rs`: opening and creating database files (`DbOpenError`)
//! - `settings.rs`: key-value settings, creditor address, default IBAN
//! - `clients.rs`: clients
//! - `bills.rs`: bills, their items and stored PDFs
//! - `templates.rs`: item templates

use diesel::r2d2::{self, ConnectionManager, Pool};
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{embed_migrations, EmbeddedMigrations};
use std::error::Error;

mod bills;
mod clients;
mod models;
mod open;
mod schema;
mod settings;
mod templates;

#[cfg(test)]
mod migration_tests;
#[cfg(test)]
mod foreign_key_tests;

pub use open::DbOpenError;

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

type DbPool = Pool<ConnectionManager<SqliteConnection>>;

pub struct Database {
    pool: DbPool,
}

impl Database {
    fn get_conn(&self) -> Result<r2d2::PooledConnection<ConnectionManager<SqliteConnection>>, Box<dyn Error>> {
        Ok(self.pool.get()?)
    }
}
