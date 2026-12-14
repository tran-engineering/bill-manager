//! Enforced references between records (spec `bill-data-integrity`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use diesel::prelude::*;
use diesel::sqlite::SqliteConnection;

use super::Database;
use crate::domain::{Bill, BillStatus, Client, ItemTemplate};

fn temp_db() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "bill-manager-fk-test-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("bills.db")
}

fn client(db: &Database) -> u64 {
    db.save_client(&Client { name: "Muster AG".into(), ..Client::default() }).unwrap()
}

#[test]
fn bill_for_missing_client_is_rejected() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();

    let result = db.insert_bill(&Bill { client_id: 999, ..Bill::default() });
    assert!(result.is_err());
    assert!(db.get_all_bills().unwrap().is_empty());
}

#[test]
fn deleting_a_template_clears_item_links() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    let template_id = db
        .save_item_template(&ItemTemplate { item_type: "Beratung".into(), unit_price: 150.0, unit: "h".into(), ..ItemTemplate::default() })
        .unwrap();
    let template = db.get_all_item_templates().unwrap().remove(0);
    let bill = Bill { client_id, items: vec![template.to_bill_item()], ..Bill::default() };
    db.insert_bill(&bill).unwrap();

    db.delete_item_template(template_id).unwrap();

    let item = &db.get_all_bills().unwrap()[0].items[0];
    assert_eq!(item.item_template_id, None);
    assert_eq!((item.item_type.as_str(), item.unit_price), ("Beratung", 150.0));
}

#[test]
fn deleting_a_client_with_bills_is_rejected() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    db.insert_bill(&Bill { client_id, ..Bill::default() }).unwrap();

    assert!(db.delete_client(client_id).is_err());
    assert_eq!(db.get_all_clients().unwrap().len(), 1);
}

/// Old databases may hold bills whose client was deleted while foreign keys
/// were off. Their status must still be changeable (design.md, Risks).
#[test]
fn status_change_of_bill_with_deleted_client_works() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    let (id, _) = db.insert_bill(&Bill { client_id, status: BillStatus::Sent, ..Bill::default() }).unwrap();
    drop(db);
    {
        // As the old app did: delete the client with foreign keys off.
        let mut conn = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
        diesel::sql_query(format!("DELETE FROM clients WHERE id = {client_id}"))
            .execute(&mut conn)
            .unwrap();
    }

    let db = Database::open_existing(&path).unwrap();
    db.set_bill_status(id, BillStatus::Paid).unwrap();
    assert_eq!(db.get_all_bills().unwrap()[0].status, BillStatus::Paid);
}

#[test]
fn references_are_assigned_from_the_real_id_and_kept_on_update() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    let bill = Bill { client_id, reference: "typed by hand".into(), ..Bill::default() };

    let (first_id, first_ref) = db.insert_bill(&bill).unwrap();
    let (second_id, second_ref) = db.insert_bill(&bill).unwrap();
    use chrono::Datelike;
    let year = bill.date.year();
    assert_eq!(first_ref, Bill::generate_scor_reference(first_id, client_id, year));
    assert_eq!(second_ref, Bill::generate_scor_reference(second_id, client_id, year));
    assert_ne!(first_ref, second_ref);

    let mut stored = db.get_all_bills().unwrap().into_iter().find(|b| b.id == first_id).unwrap();
    assert_eq!(stored.reference, first_ref);
    stored.reference = "changed".into();
    stored.notes = "updated".into();
    db.update_bill(&stored).unwrap();
    let again = db.get_all_bills().unwrap().into_iter().find(|b| b.id == first_id).unwrap();
    assert_eq!((again.reference.as_str(), again.notes.as_str()), (first_ref.as_str(), "updated"));
}

#[test]
fn mark_sent_only_from_draft() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    let (id, _) = db.insert_bill(&Bill { client_id, ..Bill::default() }).unwrap();
    let now = chrono::Local::now();

    db.mark_sent(id, b"%PDF-1", &now).unwrap();
    let bill = db.get_all_bills().unwrap().remove(0);
    assert_eq!(bill.status, BillStatus::Sent);
    assert_eq!(bill.pdf_data.as_deref(), Some(&b"%PDF-1"[..]));

    // Already Sent: refused, nothing changes.
    assert!(db.mark_sent(id, b"%PDF-2", &now).is_err());
    assert_eq!(db.get_all_bills().unwrap()[0].pdf_data.as_deref(), Some(&b"%PDF-1"[..]));
}

#[test]
fn set_bill_status_changes_only_the_status() {
    let path = temp_db();
    let db = Database::create_new(&path).unwrap();
    let client_id = client(&db);
    let (id, reference) = db
        .insert_bill(&Bill { client_id, notes: "n".into(), ..Bill::default() })
        .unwrap();

    db.set_bill_status(id, BillStatus::Cancelled).unwrap();
    let bill = db.get_all_bills().unwrap().remove(0);
    assert_eq!(bill.status, BillStatus::Cancelled);
    assert_eq!((bill.reference, bill.notes.as_str()), (reference, "n"));
    assert!(db.set_bill_status(999, BillStatus::Paid).is_err());
}
