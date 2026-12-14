//! Upgrading databases created by earlier versions (spec `bill-data-integrity`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use diesel::migration::{MigrationConnection, MigrationSource};
use diesel::prelude::*;
use diesel::sqlite::{Sqlite, SqliteConnection};
use diesel_migrations::MigrationHarness;

use super::{Database, MIGRATIONS};
use crate::domain::BillStatus;

/// First migration of change bill-lifecycle-integrity.
const ITEM_VALUES_MIGRATION: &str = "20261211000000";

fn temp_db() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "bill-manager-migration-test-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("old.db")
}

/// A database as the previous app version left it: only the migrations before
/// `ITEM_VALUES_MIGRATION` applied.
fn old_database(path: &Path) -> SqliteConnection {
    let mut conn = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
    conn.setup().unwrap(); // the migrations bookkeeping table
    let migrations = MigrationSource::<Sqlite>::migrations(&MIGRATIONS).unwrap();
    for migration in migrations
        .iter()
        .filter(|m| m.name().to_string().as_str() < ITEM_VALUES_MIGRATION)
    {
        conn.run_migration(migration).unwrap();
    }
    conn
}

fn exec(conn: &mut SqliteConnection, sql: &str) {
    diesel::sql_query(sql).execute(conn).unwrap();
}

#[test]
fn upgrade_copies_template_values_and_keeps_bills() {
    let path = temp_db();
    {
        let mut conn = old_database(&path);
        exec(&mut conn, "INSERT INTO clients (id, name, email, phone, address_name, address_postal_code, address_city, address_country)
                         VALUES (1, 'Muster AG', '', '', 'Muster AG', '8001', 'Zürich', 'CH')");
        exec(&mut conn, "INSERT INTO item_templates (id, item_type, unit_price, unit) VALUES
                         (1, 'Beratung', 150.0, 'h'), (2, 'Alt', 99.0, 'Stk')");
        exec(&mut conn, "INSERT INTO bills (id, client_id, date, due_date, reference, iban, notes, status, pdf_data, pdf_created_at)
                         VALUES (1, 1, '2026-11-01T00:00:00+01:00', '2026-12-01T00:00:00+01:00', 'RF18OLDREF', 'CH93', 'n', 'Paid', X'25504446', '2026-11-01T10:00:00+01:00')");
        exec(&mut conn, "INSERT INTO bill_items (id, bill_id, item_template_id, quantity, note) VALUES
                         (1, 1, 1, 2.0, 'Workshop'),
                         (2, 1, 2, 3.0, 'von gelöschter Vorlage'),
                         (3, 99, 1, 1.0, 'Rechnung gibt es nicht mehr')");
        // Deleted before the upgrade, as the old app allowed.
        exec(&mut conn, "DELETE FROM item_templates WHERE id = 2");
    }

    let db = Database::open_existing(&path).unwrap();
    let bills = db.get_all_bills().unwrap();
    assert_eq!(bills.len(), 1);
    let bill = &bills[0];

    // Bill itself unchanged.
    assert_eq!(bill.status, BillStatus::Paid);
    assert_eq!(bill.reference, "RF18OLDREF");
    assert_eq!(bill.pdf_data.as_deref(), Some(&b"%PDF"[..]));

    // Item of an existing template: values copied, link kept.
    assert_eq!(bill.items.len(), 2, "the item of the missing bill is dropped");
    let item = &bill.items[0];
    assert_eq!(item.item_template_id, Some(1));
    assert_eq!((item.item_type.as_str(), item.unit_price, item.unit.as_str()), ("Beratung", 150.0, "h"));
    assert_eq!((item.quantity, item.note.as_str()), (2.0, "Workshop"));

    // Item of a template deleted before the upgrade: kept, marked, no link.
    let orphan = &bill.items[1];
    assert_eq!(orphan.item_template_id, None);
    assert_eq!((orphan.item_type.as_str(), orphan.unit_price, orphan.unit.as_str()), ("(deleted template)", 0.0, ""));
    assert_eq!((orphan.quantity, orphan.note.as_str()), (3.0, "von gelöschter Vorlage"));

    // Changing the template afterwards no longer reaches the bill.
    let mut template = db.get_all_item_templates().unwrap().remove(0);
    template.unit_price = 160.0;
    db.save_item_template(&template).unwrap();
    assert_eq!(db.get_all_bills().unwrap()[0].items[0].unit_price, 150.0);
}
