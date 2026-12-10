use chrono::Local;
use std::sync::{Arc, Mutex};

use crate::pdf::TypstWorld;
use crate::store::Database;
use crate::domain::{Address, Bill, BillStatus, Client, ItemTemplate};

/// Sanitizes a string for use as a filename by replacing problematic characters
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            // Replace path separators and other problematic characters
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            // Replace whitespace with underscores
            c if c.is_whitespace() => '_',
            // Keep other characters
            c => c,
        })
        .collect::<String>()
        // Remove consecutive underscores
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<&str>>()
        .join("_")
}

pub struct BillManagerApp {
    pub clients: Vec<Client>,
    pub bills: Vec<Bill>,
    pub item_templates: Vec<ItemTemplate>,
    pub next_client_id: u64,
    pub next_bill_id: u64,
    pub next_template_id: u64,

    // UI State
    pub selected_tab: Tab,
    pub editing_client: Option<Client>,
    pub editing_bill: Option<Bill>,
    pub editing_template: Option<ItemTemplate>,
    pub show_client_form: bool,
    pub show_bill_form: bool,
    pub show_template_form: bool,
    pub bill_error: Option<String>,

    // Creditor info (your business)
    pub creditor_address: Address,
    pub default_iban: String,

    // Database
    pub db: Arc<Mutex<Database>>,

    // Typst compiler, built once (font scan) and reused for every PDF
    pub typst: Arc<TypstWorld>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Clients,
    Bills,
    ItemTemplates,
    Settings,
}

impl Default for Tab {
    fn default() -> Self {
        Tab::Bills
    }
}

impl BillManagerApp {
    /// Builds the app for an already opened database. The Typst world is shared
    /// across databases so switching files does not repeat the font scan.
    pub fn load(db: Database, typst: Arc<TypstWorld>) -> Self {
        let db = Arc::new(Mutex::new(db));

        // Load data from database
        let clients = db.lock().unwrap().get_all_clients().unwrap_or_default();
        let bills = db.lock().unwrap().get_all_bills().unwrap_or_default();
        let item_templates = db.lock().unwrap().get_all_item_templates().unwrap_or_default();

        let next_client_id = db.lock().unwrap().get_next_client_id().unwrap_or(1);
        let next_bill_id = db.lock().unwrap().get_next_bill_id().unwrap_or(1);
        let next_template_id = db.lock().unwrap().get_next_template_id().unwrap_or(1);

        let creditor_address = db
            .lock()
            .unwrap()
            .get_creditor_address()
            .unwrap_or(None)
            .unwrap_or_else(|| Address::new(
                "Your Company Name".to_string(),
                Some("Your Street".to_string()),
                Some("1".to_string()),
                "8000".to_string(),
                "Zurich".to_string(),
                "CH".to_string(),
            ));

        let default_iban = db
            .lock()
            .unwrap()
            .get_default_iban()
            .unwrap_or(None)
            .unwrap_or_else(|| "CH93 0076 2011 6238 5295 7".to_string());

        Self {
            clients,
            bills,
            item_templates,
            next_client_id,
            next_bill_id,
            next_template_id,
            selected_tab: Tab::default(),
            editing_client: None,
            editing_bill: None,
            editing_template: None,
            show_client_form: false,
            show_bill_form: false,
            show_template_form: false,
            bill_error: None,
            creditor_address,
            default_iban,
            db,
            typst,
        }
    }

    pub fn add_client(&mut self, mut client: Client) {
        let db = self.db.lock().unwrap();
        let id = db.save_client(&client).expect("Failed to save client");
        client.id = id;
        drop(db);

        self.clients.push(client);
        self.next_client_id = self.next_client_id.max(id + 1);
    }

    pub fn update_client(&mut self, client: Client) {
        let db = self.db.lock().unwrap();
        db.save_client(&client).expect("Failed to update client");
        drop(db);

        if let Some(pos) = self.clients.iter().position(|c| c.id == client.id) {
            self.clients[pos] = client;
        }
    }

    pub fn delete_client(&mut self, id: u64) {
        let db = self.db.lock().unwrap();
        db.delete_client(id).expect("Failed to delete client");
        drop(db);

        self.clients.retain(|c| c.id != id);
    }

    pub fn add_bill(&mut self, mut bill: Bill) {
        let db = self.db.lock().unwrap();
        let id = db.save_bill(&bill).expect("Failed to save bill");
        bill.id = id;
        drop(db);

        self.bills.push(bill);
        self.next_bill_id = self.next_bill_id.max(id + 1);
    }

    pub fn update_bill(&mut self, bill: Bill) {
        let db = self.db.lock().unwrap();
        db.save_bill(&bill).expect("Failed to update bill");
        drop(db);

        // Update in-memory cache
        if let Some(pos) = self.bills.iter().position(|b| b.id == bill.id) {
            self.bills[pos] = bill;
        }
    }

    pub fn delete_bill(&mut self, id: u64) {
        let db = self.db.lock().unwrap();
        db.delete_bill(id).expect("Failed to delete bill");
        drop(db);

        self.bills.retain(|b| b.id != id);
    }

    pub fn save_settings(&self) {
        let db = self.db.lock().unwrap();
        db.save_creditor_address(&self.creditor_address)
            .expect("Failed to save creditor address");
        db.save_default_iban(&self.default_iban)
            .expect("Failed to save default IBAN");
    }

    pub fn get_client(&self, id: u64) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id)
    }

    pub fn get_bills(&self) -> Result<Vec<Bill>, String> {
        let db = self.db.lock().unwrap();
        db.get_all_bills()
            .map_err(|e| format!("Failed to fetch bills: {}", e))
    }

    pub fn add_item_template(&mut self, mut template: ItemTemplate) {
        let db = self.db.lock().unwrap();
        let id = db.save_item_template(&template).expect("Failed to save template");
        template.id = id;
        drop(db);

        self.item_templates.push(template);
        self.next_template_id = self.next_template_id.max(id + 1);
    }

    pub fn update_item_template(&mut self, template: ItemTemplate) {
        let db = self.db.lock().unwrap();
        db.save_item_template(&template).expect("Failed to update template");
        drop(db);

        if let Some(pos) = self.item_templates.iter().position(|t| t.id == template.id) {
            self.item_templates[pos] = template;
        }
    }

    pub fn delete_item_template(&mut self, id: u64) {
        let db = self.db.lock().unwrap();
        db.delete_item_template(id).expect("Failed to delete template");
        drop(db);

        self.item_templates.retain(|t| t.id != id);
    }

    pub fn generate_pdf(&mut self, bill_id: u64) -> Result<(), String> {
        // Fetch bill from database
        let db = self.db.lock().unwrap();
        let bill = db.get_bill_by_id(bill_id)
            .map_err(|e| format!("Database error: {}", e))?
            .ok_or_else(|| "Bill not found".to_string())?;
        drop(db);

        let client = self.get_client(bill.client_id)
            .ok_or_else(|| "Client not found".to_string())?;

        // Generate PDF in memory
        let pdf_data = crate::invoice::generate_bill_pdf(&self.typst, &bill, client, &self.creditor_address)?;
        let now = Local::now();

        // Save to database
        let db = self.db.lock().unwrap();
        db.save_bill_pdf(bill_id, &pdf_data, &now)
            .map_err(|e| format!("Failed to save PDF to database: {}", e))?;
        drop(db);

        // Update bill in memory cache
        if let Some(bill) = self.bills.iter_mut().find(|b| b.id == bill_id) {
            bill.pdf_data = Some(pdf_data);
            bill.pdf_created_at = Some(now);
        }

        Ok(())
    }

    pub fn save_pdf_to_file(&self, bill_id: u64) -> Result<Option<std::path::PathBuf>, String> {
        let db = self.db.lock().unwrap();
        let bill = db.get_bill_by_id(bill_id)
            .map_err(|e| format!("Database error: {}", e))?
            .ok_or_else(|| "Bill not found".to_string())?;
        drop(db);

        // Get client name for the filename
        let client_name = self.get_client(bill.client_id)
            .map(|c| sanitize_filename(&c.name))
            .unwrap_or_else(|| "Unknown".to_string());

        let reference = sanitize_filename(&bill.reference);

        // Use native file dialog
        let file_dialog = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(&format!("invoice_{}_{}.pdf", client_name, reference));

        if let Some(path) = file_dialog.save_file() {
            // Fetch bill from database

            if let Some(pdf_data) = &bill.pdf_data {
                std::fs::write(&path, pdf_data)
                    .map_err(|e| format!("Failed to save PDF: {}", e))?;
                return Ok(Some(path));
            } else {
                return Err("PDF not generated yet".to_string());
            }
        }

        Ok(None)
    }

    pub fn update_bill_status(&mut self, bill_id: u64, new_status: BillStatus) {
        if let Some(bill) = self.bills.iter_mut().find(|b| b.id == bill_id) {
            bill.status = new_status;
            let db = self.db.lock().unwrap();
            db.save_bill(bill).ok();
        }
    }
}
