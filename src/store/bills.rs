use chrono::Datelike;
use diesel::prelude::*;
use std::collections::HashMap;
use std::error::Error;

use crate::domain::{Bill, BillItem, BillStatus};

use super::models::{BillDb, BillItemDb, NewBill, NewBillItem};
use super::schema::{bill_items, bills};
use super::Database;

fn status_str(status: BillStatus) -> &'static str {
    match status {
        BillStatus::Draft => "Draft",
        BillStatus::Sent => "Sent",
        BillStatus::Paid => "Paid",
        BillStatus::Overdue => "Overdue",
        BillStatus::Cancelled => "Cancelled",
    }
}

/// Replaces all items of a bill (part of the caller's transaction).
fn replace_items(
    conn: &mut diesel::SqliteConnection,
    bill_id: i32,
    items: &[BillItem],
) -> Result<(), diesel::result::Error> {
    diesel::delete(bill_items::table.filter(bill_items::bill_id.eq(bill_id))).execute(conn)?;
    let new_items: Vec<NewBillItem> = items
        .iter()
        .map(|item| NewBillItem {
            bill_id,
            item_template_id: item.item_template_id.map(|id| id as i32),
            item_type: item.item_type.clone(),
            unit_price: item.unit_price,
            unit: item.unit.clone(),
            quantity: item.quantity,
            note: item.note.clone(),
        })
        .collect();
    if !new_items.is_empty() {
        diesel::insert_into(bill_items::table).values(&new_items).execute(conn)?;
    }
    Ok(())
}

impl Database {
    /// Changes only the status column. Leaving `client_id` out of the update
    /// keeps old bills whose client was deleted changeable: SQLite re-checks a
    /// foreign key whenever its column is part of an UPDATE.
    pub fn set_bill_status(&self, id: u64, status: BillStatus) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;
        let changed = diesel::update(bills::table.filter(bills::id.eq(id as i32)))
            .set(bills::status.eq(status_str(status)))
            .execute(&mut conn)?;
        if changed == 0 {
            return Err(format!("bill #{id} not found").into());
        }
        Ok(())
    }

    /// Inserts a new bill with its items and assigns its creditor reference from
    /// the real id, client and year, all in one transaction. Returns id and
    /// reference. The bill's own `id` and `reference` are ignored.
    pub fn insert_bill(&self, bill: &Bill) -> Result<(u64, String), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let saved = conn.transaction::<_, diesel::result::Error, _>(|conn| {
            let new_bill = NewBill {
                client_id: bill.client_id as i32,
                date: bill.date.to_rfc3339(),
                due_date: bill.due_date.to_rfc3339(),
                reference: String::new(),
                iban: bill.iban.clone(),
                notes: bill.notes.clone(),
                status: status_str(bill.status).to_string(),
                pdf_data: bill.pdf_data.clone(),
                pdf_created_at: bill.pdf_created_at.as_ref().map(|dt| dt.to_rfc3339()),
            };
            let id = diesel::insert_into(bills::table)
                .values(&new_bill)
                .returning(bills::id)
                .get_result::<i32>(conn)?;

            let reference =
                Bill::generate_scor_reference(id as u64, bill.client_id, bill.date.year());
            diesel::update(bills::table.filter(bills::id.eq(id)))
                .set(bills::reference.eq(&reference))
                .execute(conn)?;

            replace_items(conn, id, &bill.items)?;
            Ok((id as u64, reference))
        })?;

        Ok(saved)
    }

    /// Updates an existing bill and replaces its items in one transaction, so a
    /// failure leaves nothing half-written. Never changes the reference.
    pub fn update_bill(&self, bill: &Bill) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;
        let id = bill.id as i32;

        conn.transaction::<_, diesel::result::Error, _>(|conn| {
            let changed = diesel::update(bills::table.filter(bills::id.eq(id)))
                .set((
                    bills::client_id.eq(bill.client_id as i32),
                    bills::date.eq(bill.date.to_rfc3339()),
                    bills::due_date.eq(bill.due_date.to_rfc3339()),
                    bills::iban.eq(&bill.iban),
                    bills::notes.eq(&bill.notes),
                    bills::status.eq(status_str(bill.status)),
                    bills::pdf_data.eq(&bill.pdf_data),
                    bills::pdf_created_at.eq(bill.pdf_created_at.as_ref().map(|dt| dt.to_rfc3339())),
                ))
                .execute(conn)?;
            if changed == 0 {
                return Err(diesel::result::Error::NotFound);
            }
            replace_items(conn, id, &bill.items)
        })?;

        Ok(())
    }

    /// Stores the bill's final PDF and sets it to Sent, only if it is still
    /// Draft. Fails without changes otherwise.
    pub fn mark_sent(
        &self,
        id: u64,
        pdf_data: &[u8],
        created_at: &chrono::DateTime<chrono::Local>,
    ) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;
        let changed = diesel::update(
            bills::table
                .filter(bills::id.eq(id as i32))
                .filter(bills::status.eq(status_str(BillStatus::Draft))),
        )
        .set((
            bills::pdf_data.eq(Some(pdf_data)),
            bills::pdf_created_at.eq(Some(created_at.to_rfc3339())),
            bills::status.eq(status_str(BillStatus::Sent)),
        ))
        .execute(&mut conn)?;
        if changed == 0 {
            return Err(format!("bill #{id} is not a draft").into());
        }
        Ok(())
    }

    pub fn save_bill_pdf(&self, bill_id: u64, pdf_data: &[u8], created_at: &chrono::DateTime<chrono::Local>) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::update(bills::table.filter(bills::id.eq(bill_id as i32)))
            .set((
                bills::pdf_data.eq(Some(pdf_data)),
                bills::pdf_created_at.eq(Some(created_at.to_rfc3339())),
            ))
            .execute(&mut conn)?;

        Ok(())
    }

    fn bill_item_from_row(item_db: BillItemDb) -> BillItem {
        BillItem {
            item_template_id: item_db.item_template_id.map(|id| id as u64),
            item_type: item_db.item_type,
            quantity: item_db.quantity,
            unit_price: item_db.unit_price,
            unit: item_db.unit,
            note: item_db.note,
        }
    }

    pub fn get_all_bills(&self) -> Result<Vec<Bill>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let bills_db: Vec<BillDb> = bills::table
            .order(bills::date.desc())
            .load::<BillDb>(&mut conn)?;

        // Items carry their own values; templates are not joined.
        let all_items_db: Vec<BillItemDb> = bill_items::table
            .order(bill_items::id)
            .load::<BillItemDb>(&mut conn)?;

        let mut items_by_bill: HashMap<i32, Vec<BillItem>> = HashMap::new();
        for item_db in all_items_db {
            items_by_bill
                .entry(item_db.bill_id)
                .or_default()
                .push(Self::bill_item_from_row(item_db));
        }

        let bills = bills_db.into_iter().map(|b| {
            let status = match b.status.as_str() {
                "Draft" => BillStatus::Draft,
                "Sent" => BillStatus::Sent,
                "Paid" => BillStatus::Paid,
                "Overdue" => BillStatus::Overdue,
                "Cancelled" => BillStatus::Cancelled,
                _ => BillStatus::Draft,
            };

            let pdf_created_at = b.pdf_created_at.and_then(|s| {
                chrono::DateTime::parse_from_rfc3339(&s)
                    .ok()
                    .map(|dt| dt.with_timezone(&chrono::Local))
            });

            let items = items_by_bill.remove(&b.id).unwrap_or_default();

            Bill {
                id: b.id as u64,
                client_id: b.client_id as u64,
                date: chrono::DateTime::parse_from_rfc3339(&b.date)
                    .unwrap()
                    .with_timezone(&chrono::Local),
                due_date: chrono::DateTime::parse_from_rfc3339(&b.due_date)
                    .unwrap()
                    .with_timezone(&chrono::Local),
                reference: b.reference,
                iban: b.iban,
                notes: b.notes,
                status,
                items,
                pdf_data: b.pdf_data,
                pdf_created_at,
            }
        }).collect();

        Ok(bills)
    }

    pub fn delete_bill(&self, id: u64) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        conn.transaction::<_, diesel::result::Error, _>(|conn| {
            diesel::delete(bill_items::table.filter(bill_items::bill_id.eq(id as i32)))
                .execute(conn)?;
            diesel::delete(bills::table.filter(bills::id.eq(id as i32)))
                .execute(conn)?;
            Ok(())
        })?;

        Ok(())
    }
}
