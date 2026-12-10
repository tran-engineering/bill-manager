use diesel::prelude::*;
use std::collections::HashMap;
use std::error::Error;

use crate::domain::{Bill, BillItem, BillStatus};

use super::models::{BillDb, BillItemDb, ItemTemplateDb, NewBill, NewBillItem};
use super::schema::{bill_items, bills, item_templates};
use super::Database;

impl Database {
    pub fn save_bill(&self, bill: &Bill) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let status_str = match bill.status {
            BillStatus::Draft => "Draft",
            BillStatus::Sent => "Sent",
            BillStatus::Paid => "Paid",
            BillStatus::Overdue => "Overdue",
        };

        let bill_id: i32 = if bill.id == 0 {
            // Insert new bill
            let new_bill = NewBill {
                client_id: bill.client_id as i32,
                date: bill.date.to_rfc3339(),
                due_date: bill.due_date.to_rfc3339(),
                reference: bill.reference.clone(),
                iban: bill.iban.clone(),
                notes: bill.notes.clone(),
                status: status_str.to_string(),
                pdf_data: bill.pdf_data.clone(),
                pdf_created_at: bill.pdf_created_at.as_ref().map(|dt| dt.to_rfc3339()),
            };

            diesel::insert_into(bills::table)
                .values(&new_bill)
                .returning(bills::id)
                .get_result::<i32>(&mut conn)?
        } else {
            // Update existing bill
            let bill_db = BillDb {
                id: bill.id as i32,
                client_id: bill.client_id as i32,
                date: bill.date.to_rfc3339(),
                due_date: bill.due_date.to_rfc3339(),
                reference: bill.reference.clone(),
                iban: bill.iban.clone(),
                notes: bill.notes.clone(),
                status: status_str.to_string(),
                pdf_data: bill.pdf_data.clone(),
                pdf_created_at: bill.pdf_created_at.as_ref().map(|dt| dt.to_rfc3339()),
            };

            diesel::update(bills::table.filter(bills::id.eq(bill.id as i32)))
                .set(&bill_db)
                .execute(&mut conn)?;

            bill.id as i32
        };

        // Delete existing items and re-insert
        diesel::delete(bill_items::table.filter(bill_items::bill_id.eq(bill_id)))
            .execute(&mut conn)?;

        let new_items: Vec<NewBillItem> = bill.items.iter()
            .filter(|item| item.item_template_id != 0)
            .map(|item| NewBillItem {
                bill_id,
                item_template_id: item.item_template_id as i32,
                quantity: item.quantity,
                note: item.note.clone(),
            })
            .collect();

        if !new_items.is_empty() {
            diesel::insert_into(bill_items::table)
                .values(&new_items)
                .execute(&mut conn)?;
        }

        Ok(bill_id as u64)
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

    fn bill_item_from_row(item_db: BillItemDb, template: ItemTemplateDb) -> BillItem {
        BillItem {
            item_template_id: item_db.item_template_id as u64,
            item_type: template.item_type,
            quantity: item_db.quantity,
            unit_price: template.unit_price,
            unit: template.unit,
            note: item_db.note,
        }
    }

    pub fn get_bill_by_id(&self, id: u64) -> Result<Option<Bill>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let bill_db: Option<BillDb> = bills::table
            .filter(bills::id.eq(id as i32))
            .first::<BillDb>(&mut conn)
            .optional()?;

        if let Some(b) = bill_db {
            let status = match b.status.as_str() {
                "Draft" => BillStatus::Draft,
                "Sent" => BillStatus::Sent,
                "Paid" => BillStatus::Paid,
                "Overdue" => BillStatus::Overdue,
                _ => BillStatus::Draft,
            };

            let items_db: Vec<(BillItemDb, ItemTemplateDb)> = bill_items::table
                .inner_join(item_templates::table)
                .filter(bill_items::bill_id.eq(id as i32))
                .load::<(BillItemDb, ItemTemplateDb)>(&mut conn)?;

            let items: Vec<BillItem> = items_db.into_iter()
                .map(|(item_db, template)| Self::bill_item_from_row(item_db, template))
                .collect();

            let pdf_created_at = b.pdf_created_at.and_then(|s| {
                chrono::DateTime::parse_from_rfc3339(&s)
                    .ok()
                    .map(|dt| dt.with_timezone(&chrono::Local))
            });

            Ok(Some(Bill {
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
            }))
        } else {
            Ok(None)
        }
    }

    pub fn get_all_bills(&self) -> Result<Vec<Bill>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let bills_db: Vec<BillDb> = bills::table
            .order(bills::date.desc())
            .load::<BillDb>(&mut conn)?;

        let all_items_db: Vec<(BillItemDb, ItemTemplateDb)> = bill_items::table
            .inner_join(item_templates::table)
            .load::<(BillItemDb, ItemTemplateDb)>(&mut conn)?;

        let mut items_by_bill: HashMap<i32, Vec<BillItem>> = HashMap::new();
        for (item_db, template) in all_items_db {
            items_by_bill
                .entry(item_db.bill_id)
                .or_default()
                .push(Self::bill_item_from_row(item_db, template));
        }

        let bills = bills_db.into_iter().map(|b| {
            let status = match b.status.as_str() {
                "Draft" => BillStatus::Draft,
                "Sent" => BillStatus::Sent,
                "Paid" => BillStatus::Paid,
                "Overdue" => BillStatus::Overdue,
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

        diesel::delete(bill_items::table.filter(bill_items::bill_id.eq(id as i32)))
            .execute(&mut conn)?;

        diesel::delete(bills::table.filter(bills::id.eq(id as i32)))
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_next_bill_id(&self) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let max_id: Option<Option<i32>> = bills::table
            .select(diesel::dsl::max(bills::id))
            .first(&mut conn)
            .optional()?;

        Ok((max_id.flatten().unwrap_or(0) + 1) as u64)
    }
}
