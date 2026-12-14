//! One open database: its data cache and the operations on it. Knows nothing
//! about egui; `view` draws it.
//!
//! The cache is the single source of truth for what the window shows. Every
//! operation writes to the database first and changes the cache only after the
//! write succeeded, so a failed operation leaves the cache as it was.

use std::sync::Arc;

use chrono::Local;

use crate::domain::{Address, Bill, BillStatus, Client, ItemTemplate};
use crate::pdf::TypstWorld;
use crate::store::Database;

pub mod view;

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

fn default_creditor_address() -> Address {
    Address::new(
        "Your Company Name".to_string(),
        Some("Your Street".to_string()),
        Some("1".to_string()),
        "8000".to_string(),
        "Zurich".to_string(),
        "CH".to_string(),
    )
}

const DEFAULT_IBAN: &str = "CH93 0076 2011 6238 5295 7";

pub struct Workspace {
    db: Database,
    /// Typst compiler, built once (font scan) and shared across databases.
    typst: Arc<TypstWorld>,
    clients: Vec<Client>,
    bills: Vec<Bill>,
    item_templates: Vec<ItemTemplate>,
    creditor_address: Address,
    default_iban: String,
}

impl Workspace {
    /// Reads all data of an opened database. Fails if any of it cannot be read;
    /// settings that were never saved fall back to placeholders.
    pub fn load(db: Database, typst: Arc<TypstWorld>) -> Result<Self, String> {
        let clients = db
            .get_all_clients()
            .map_err(|e| format!("Could not load clients: {e}"))?;
        let bills = db
            .get_all_bills()
            .map_err(|e| format!("Could not load bills: {e}"))?;
        let item_templates = db
            .get_all_item_templates()
            .map_err(|e| format!("Could not load item templates: {e}"))?;
        let creditor_address = db
            .get_creditor_address()
            .map_err(|e| format!("Could not load settings: {e}"))?
            .unwrap_or_else(default_creditor_address);
        let default_iban = db
            .get_default_iban()
            .map_err(|e| format!("Could not load settings: {e}"))?
            .unwrap_or_else(|| DEFAULT_IBAN.to_string());

        Ok(Self {
            db,
            typst,
            clients,
            bills,
            item_templates,
            creditor_address,
            default_iban,
        })
    }

    pub fn clients(&self) -> &[Client] {
        &self.clients
    }

    pub fn client(&self, id: u64) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id)
    }

    pub fn bill(&self, id: u64) -> Option<&Bill> {
        self.bills.iter().find(|b| b.id == id)
    }

    pub fn bills(&self) -> &[Bill] {
        &self.bills
    }

    pub fn item_templates(&self) -> &[ItemTemplate] {
        &self.item_templates
    }

    pub fn creditor_address(&self) -> &Address {
        &self.creditor_address
    }

    pub fn default_iban(&self) -> &str {
        &self.default_iban
    }

    /// The cached bill if it exists and is still a Draft; locked bills cannot
    /// be edited, regenerated or deleted (spec `bill-lifecycle`).
    fn draft(&self, id: u64) -> Result<&Bill, String> {
        let bill = self.bill(id).ok_or_else(|| format!("Bill #{id} not found"))?;
        if bill.is_locked() {
            return Err(format!("Bill #{id} is locked ({}) and cannot be changed", bill.status));
        }
        Ok(bill)
    }

    /// Renders the invoice PDF of a cached bill.
    fn render_pdf(&self, bill: &Bill) -> Result<Vec<u8>, String> {
        let client = self
            .client(bill.client_id)
            .ok_or_else(|| format!("Client of bill #{} not found", bill.id))?;
        crate::invoice::generate_bill_pdf(&self.typst, bill, client, &self.creditor_address)
    }

    pub fn add_client(&mut self, mut client: Client) -> Result<u64, String> {
        let id = self
            .db
            .save_client(&client)
            .map_err(|e| format!("Could not save client: {e}"))?;
        client.id = id;
        self.clients.push(client);
        Ok(id)
    }

    pub fn update_client(&mut self, client: Client) -> Result<(), String> {
        self.db
            .save_client(&client)
            .map_err(|e| format!("Could not save client: {e}"))?;
        if let Some(cached) = self.clients.iter_mut().find(|c| c.id == client.id) {
            *cached = client;
        }
        Ok(())
    }

    /// Deletes a client without bills. Bills keep their client, so a client
    /// with bills is refused before the database is touched.
    pub fn delete_client(&mut self, id: u64) -> Result<(), String> {
        let bill_count = self.bills.iter().filter(|b| b.client_id == id).count();
        if bill_count > 0 {
            let name = self.client(id).map_or("This client", |c| c.name.as_str());
            let noun = if bill_count == 1 { "bill" } else { "bills" };
            return Err(format!("{name} still has {bill_count} {noun}"));
        }
        self.db
            .delete_client(id)
            .map_err(|e| format!("Could not delete client: {e}"))?;
        self.clients.retain(|c| c.id != id);
        Ok(())
    }

    /// Stores a new bill as Draft (without PDF) and caches it with its id and
    /// automatically assigned reference.
    pub fn add_bill(&mut self, bill: Bill) -> Result<u64, String> {
        // Blank items are neither stored nor cached.
        let mut bill = bill.without_blank_items();
        bill.status = BillStatus::Draft;
        bill.pdf_data = None;
        bill.pdf_created_at = None;
        let (id, reference) = self
            .db
            .insert_bill(&bill)
            .map_err(|e| format!("Could not save bill: {e}"))?;
        bill.id = id;
        bill.reference = reference;
        self.bills.push(bill);
        Ok(id)
    }

    /// Saves changes to a Draft bill. Status, PDF and reference stay as stored.
    pub fn update_bill(&mut self, bill: Bill) -> Result<(), String> {
        let current = self.draft(bill.id)?;
        let mut bill = bill.without_blank_items();
        bill.status = current.status;
        bill.pdf_data = current.pdf_data.clone();
        bill.pdf_created_at = current.pdf_created_at;
        self.db
            .update_bill(&bill)
            .map_err(|e| format!("Could not save bill: {e}"))?;
        if let Some(cached) = self.bills.iter_mut().find(|b| b.id == bill.id) {
            // The reference is never changed by an update.
            bill.reference = std::mem::take(&mut cached.reference);
            *cached = bill;
        }
        Ok(())
    }

    /// Deletes a Draft bill; locked bills are cancelled instead.
    pub fn delete_bill(&mut self, id: u64) -> Result<(), String> {
        self.draft(id)?;
        self.db
            .delete_bill(id)
            .map_err(|e| format!("Could not delete bill: {e}"))?;
        self.bills.retain(|b| b.id != id);
        Ok(())
    }

    /// Changes the status of a locked bill (Sent, Paid, Overdue, Cancelled) as
    /// allowed by `BillStatus::can_change_to`. Sending a draft is `send_bill`.
    pub fn set_bill_status(&mut self, id: u64, status: BillStatus) -> Result<(), String> {
        let current = self.bill(id).ok_or_else(|| format!("Bill #{id} not found"))?.status;
        if status == BillStatus::Sent && current == BillStatus::Draft {
            return Err(format!("Bill #{id} must be sent with its PDF (send_bill)"));
        }
        if !current.can_change_to(status) {
            return Err(format!("Bill #{id} cannot change from {current} to {status}"));
        }
        self.db
            .set_bill_status(id, status)
            .map_err(|e| format!("Could not change status of bill #{id}: {e}"))?;
        if let Some(cached) = self.bills.iter_mut().find(|b| b.id == id) {
            cached.status = status;
        }
        Ok(())
    }

    pub fn add_item_template(&mut self, mut template: ItemTemplate) -> Result<u64, String> {
        let id = self
            .db
            .save_item_template(&template)
            .map_err(|e| format!("Could not save item template: {e}"))?;
        template.id = id;
        self.item_templates.push(template);
        Ok(id)
    }

    pub fn update_item_template(&mut self, template: ItemTemplate) -> Result<(), String> {
        self.db
            .save_item_template(&template)
            .map_err(|e| format!("Could not save item template: {e}"))?;
        if let Some(cached) = self.item_templates.iter_mut().find(|t| t.id == template.id) {
            *cached = template;
        }
        Ok(())
    }

    pub fn delete_item_template(&mut self, id: u64) -> Result<(), String> {
        self.db
            .delete_item_template(id)
            .map_err(|e| format!("Could not delete item template: {e}"))?;
        self.item_templates.retain(|t| t.id != id);
        // The database cleared the links (ON DELETE SET NULL); the items keep
        // their copied values.
        for item in self.bills.iter_mut().flat_map(|b| b.items.iter_mut()) {
            if item.item_template_id == Some(id) {
                item.item_template_id = None;
            }
        }
        Ok(())
    }

    /// Stores the creditor address and default IBAN. Each value is cached only
    /// once it was written, so a partial failure is reflected exactly.
    pub fn save_settings(&mut self, address: &Address, iban: &str) -> Result<(), String> {
        self.db
            .save_creditor_address(address)
            .map_err(|e| format!("Could not save settings: {e}"))?;
        self.creditor_address = address.clone();
        self.db
            .save_default_iban(iban)
            .map_err(|e| format!("Could not save settings: {e}"))?;
        self.default_iban = iban.to_string();
        Ok(())
    }

    /// Renders a Draft bill's invoice PDF, stores it with the bill and caches it.
    pub fn generate_pdf(&mut self, bill_id: u64) -> Result<(), String> {
        let pdf_data = self.render_pdf(self.draft(bill_id)?)?;
        let now = Local::now();
        self.db
            .save_bill_pdf(bill_id, &pdf_data, &now)
            .map_err(|e| format!("Could not store PDF of bill #{bill_id}: {e}"))?;

        if let Some(cached) = self.bills.iter_mut().find(|b| b.id == bill_id) {
            cached.pdf_data = Some(pdf_data);
            cached.pdf_created_at = Some(now);
        }
        Ok(())
    }

    /// Issues a Draft bill: renders its final PDF from the current data, then
    /// stores the PDF and sets it to Sent in one write. On any failure the bill
    /// stays Draft with its previous PDF.
    pub fn send_bill(&mut self, bill_id: u64) -> Result<(), String> {
        let pdf_data = self
            .render_pdf(self.draft(bill_id)?)
            .map_err(|e| format!("Could not send bill #{bill_id}: {e}"))?;
        let now = Local::now();
        self.db
            .mark_sent(bill_id, &pdf_data, &now)
            .map_err(|e| format!("Could not send bill #{bill_id}: {e}"))?;

        if let Some(cached) = self.bills.iter_mut().find(|b| b.id == bill_id) {
            cached.pdf_data = Some(pdf_data);
            cached.pdf_created_at = Some(now);
            cached.status = BillStatus::Sent;
        }
        Ok(())
    }

    /// The stored PDF of a bill and a suggested file name for saving it.
    pub fn pdf_export(&self, bill_id: u64) -> Result<(Vec<u8>, String), String> {
        let bill = self
            .bills
            .iter()
            .find(|b| b.id == bill_id)
            .ok_or_else(|| format!("Bill #{bill_id} not found"))?;
        let pdf = bill
            .pdf_data
            .clone()
            .ok_or_else(|| format!("No PDF generated yet for bill #{bill_id}"))?;

        let client_name = self
            .client(bill.client_id)
            .map(|c| sanitize_filename(&c.name))
            .unwrap_or_else(|| "Unknown".to_string());
        let reference = sanitize_filename(&bill.reference);
        Ok((pdf, format!("invoice_{client_name}_{reference}.pdf")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Fresh, empty directory under the system temp dir.
    pub(crate) fn temp_dir() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bill-manager-ws-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A workspace on a new database, and the database file's path.
    pub(crate) fn new_workspace() -> (Workspace, PathBuf) {
        let path = temp_dir().join("bills.db");
        let db = Database::create_new(&path).unwrap();
        let ws = Workspace::load(db, Arc::new(TypstWorld::new("templates"))).unwrap();
        (ws, path)
    }

    #[test]
    fn load_fresh_database() {
        let (ws, _) = new_workspace();
        assert!(ws.clients().is_empty());
        assert!(ws.bills().is_empty());
        assert!(ws.item_templates().is_empty());
        assert_eq!(ws.creditor_address().name, "Your Company Name");
        assert_eq!(ws.default_iban(), DEFAULT_IBAN);
    }

    /// Makes every write to `table` fail by dropping it behind the workspace's back.
    pub(crate) fn drop_table(path: &std::path::Path, table: &str) {
        use diesel::{Connection, RunQueryDsl, SqliteConnection};
        let mut conn = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
        diesel::sql_query(format!("DROP TABLE {table}")).execute(&mut conn).unwrap();
    }

    fn client(name: &str) -> Client {
        Client { name: name.to_string(), ..Client::default() }
    }

    /// An empty bill for a newly added client (foreign keys require one).
    fn bill_of(ws: &mut Workspace) -> Bill {
        let client_id = ws.add_client(client("Muster AG")).unwrap();
        Bill { client_id, ..Bill::default() }
    }

    fn template(item_type: &str, price: f64) -> ItemTemplate {
        ItemTemplate { item_type: item_type.to_string(), unit_price: price, unit: "h".to_string(), ..ItemTemplate::default() }
    }

    /// Reloads the database to compare the cache with what was really stored.
    fn reloaded(path: &std::path::Path) -> Workspace {
        Workspace::load(Database::open_existing(path).unwrap(), Arc::new(TypstWorld::new("templates"))).unwrap()
    }

    #[test]
    fn client_operations_update_cache_and_database() {
        let (mut ws, path) = new_workspace();
        let id = ws.add_client(client("Muster AG")).unwrap();
        assert_eq!(ws.client(id).unwrap().name, "Muster AG");

        let mut changed = ws.client(id).unwrap().clone();
        changed.name = "Muster GmbH".to_string();
        ws.update_client(changed).unwrap();
        assert_eq!(ws.client(id).unwrap().name, "Muster GmbH");
        assert_eq!(reloaded(&path).client(id).unwrap().name, "Muster GmbH");

        ws.delete_client(id).unwrap();
        assert!(ws.clients().is_empty());
        assert!(reloaded(&path).clients().is_empty());
    }

    #[test]
    fn bill_operations_cache_what_is_stored() {
        let (mut ws, path) = new_workspace();
        let client_id = ws.add_client(client("Muster AG")).unwrap();
        let tpl_id = ws.add_item_template(template("Beratung", 150.0)).unwrap();
        let tpl = ws.item_templates()[0].clone();

        // The default bill has one item without template; it is not stored.
        let mut bill = Bill { client_id, ..Bill::default() };
        bill.items.push(tpl.to_bill_item());
        let id = ws.add_bill(bill).unwrap();
        let cached = ws.bills()[0].clone();
        assert_eq!(cached.id, id);
        assert_eq!(cached.items.len(), 1);
        assert_eq!(cached.items[0].item_template_id, Some(tpl_id));
        assert_eq!(reloaded(&path).bills()[0].items.len(), 1);

        let mut changed = cached.clone();
        changed.notes = "Danke".to_string();
        ws.update_bill(changed).unwrap();
        assert_eq!(ws.bills()[0].notes, "Danke");

        ws.delete_bill(id).unwrap();
        assert!(ws.bills().is_empty());
        assert!(reloaded(&path).bills().is_empty());
    }

    #[test]
    fn template_and_settings_operations() {
        let (mut ws, path) = new_workspace();
        let id = ws.add_item_template(template("Beratung", 150.0)).unwrap();
        let mut changed = ws.item_templates()[0].clone();
        changed.unit_price = 160.0;
        ws.update_item_template(changed).unwrap();
        assert_eq!(ws.item_templates()[0].unit_price, 160.0);
        ws.delete_item_template(id).unwrap();
        assert!(ws.item_templates().is_empty());

        let mut address = ws.creditor_address().clone();
        address.name = "Example GmbH".to_string();
        ws.save_settings(&address, "CH56 0483 5012 3456 7800 9").unwrap();
        assert_eq!(ws.creditor_address().name, "Example GmbH");
        let again = reloaded(&path);
        assert_eq!(again.creditor_address().name, "Example GmbH");
        assert_eq!(again.default_iban(), "CH56 0483 5012 3456 7800 9");
    }

    #[test]
    fn failed_delete_keeps_cache() {
        let (mut ws, path) = new_workspace();
        let id = ws.add_client(client("Muster AG")).unwrap();
        drop_table(&path, "clients");

        let err = ws.delete_client(id).unwrap_err();
        assert!(err.starts_with("Could not delete client"), "{err}");
        assert_eq!(ws.clients().len(), 1);
    }

    /// Sends a stored bill without rendering a PDF (needs no Typst package).
    fn mark_sent(ws: &mut Workspace, id: u64) {
        let now = Local::now();
        ws.db.mark_sent(id, b"%PDF-test", &now).unwrap();
        let cached = ws.bills.iter_mut().find(|b| b.id == id).unwrap();
        cached.status = BillStatus::Sent;
        cached.pdf_data = Some(b"%PDF-test".to_vec());
        cached.pdf_created_at = Some(now);
    }

    /// A stored Sent bill and its id.
    fn sent_bill(ws: &mut Workspace) -> u64 {
        let bill = bill_of(ws);
        let id = ws.add_bill(bill).unwrap();
        mark_sent(ws, id);
        id
    }

    #[test]
    fn failed_status_change_keeps_cache() {
        let (mut ws, path) = new_workspace();
        let id = sent_bill(&mut ws);
        drop_table(&path, "bills");

        assert!(ws.set_bill_status(id, BillStatus::Paid).is_err());
        assert_eq!(ws.bills()[0].status, BillStatus::Sent);
    }

    #[test]
    fn new_bills_are_stored_as_draft_with_their_own_reference() {
        let (mut ws, path) = new_workspace();
        let mut bill = bill_of(&mut ws);
        bill.status = BillStatus::Paid;
        bill.reference = "typed by hand".to_string();
        bill.pdf_data = Some(b"stale".to_vec());
        let first = ws.add_bill(bill.clone()).unwrap();
        let second = ws.add_bill(bill).unwrap();

        let stored = reloaded(&path);
        for (cached, stored) in ws.bills().iter().zip(stored.bills()) {
            assert_eq!(cached.status, BillStatus::Draft);
            assert!(cached.pdf_data.is_none());
            assert_eq!(cached.reference, stored.reference);
            assert_eq!(stored.status, BillStatus::Draft);
        }
        let reference = |id| ws.bills().iter().find(|b| b.id == id).unwrap().reference.clone();
        assert_ne!(reference(first), reference(second));
        assert!(reference(first).starts_with("RF"), "{}", reference(first));
    }

    #[test]
    fn locked_bills_cannot_be_edited_regenerated_or_deleted() {
        let (mut ws, path) = new_workspace();
        let id = sent_bill(&mut ws);

        let mut changed = ws.bills()[0].clone();
        changed.notes = "changed".to_string();
        let err = ws.update_bill(changed).unwrap_err();
        assert!(err.contains("locked"), "{err}");
        assert!(ws.generate_pdf(id).unwrap_err().contains("locked"));
        assert!(ws.send_bill(id).unwrap_err().contains("locked"));
        assert!(ws.delete_bill(id).unwrap_err().contains("locked"));

        assert_eq!(ws.bills()[0].notes, "");
        let stored = reloaded(&path);
        assert_eq!(stored.bills().len(), 1);
        assert_eq!(stored.bills()[0].notes, "");
        // Saving the stored PDF stays possible.
        assert_eq!(ws.pdf_export(id).unwrap().0, b"%PDF-test");
    }

    #[test]
    fn update_bill_keeps_status_pdf_and_reference() {
        let (mut ws, path) = new_workspace();
        let bill = bill_of(&mut ws);
        let id = ws.add_bill(bill).unwrap();
        let reference = ws.bills()[0].reference.clone();

        let mut changed = ws.bills()[0].clone();
        changed.status = BillStatus::Paid;
        changed.reference = "RF00".to_string();
        ws.update_bill(changed).unwrap();

        for bill in [&ws.bills()[0], &reloaded(&path).bills()[0]] {
            assert_eq!(bill.id, id);
            assert_eq!(bill.status, BillStatus::Draft);
            assert_eq!(bill.reference, reference);
        }
    }

    #[test]
    fn status_changes_follow_the_lifecycle() {
        let (mut ws, path) = new_workspace();
        let bill = bill_of(&mut ws);
        let draft = ws.add_bill(bill).unwrap();
        // A draft is only sent (with its PDF) through send_bill.
        assert!(ws.set_bill_status(draft, BillStatus::Sent).is_err());
        assert!(ws.set_bill_status(draft, BillStatus::Paid).is_err());
        assert_eq!(ws.bills()[0].status, BillStatus::Draft);

        let id = sent_bill(&mut ws);
        for status in [BillStatus::Paid, BillStatus::Overdue, BillStatus::Cancelled] {
            ws.set_bill_status(id, status).unwrap();
            assert_eq!(ws.bill(id).unwrap().status, status);
            assert_eq!(reloaded(&path).bill(id).unwrap().status, status);
        }
        for status in [BillStatus::Draft, BillStatus::Sent, BillStatus::Paid] {
            assert!(ws.set_bill_status(id, status).is_err(), "Cancelled -> {status}");
        }
        assert_eq!(reloaded(&path).bill(id).unwrap().status, BillStatus::Cancelled);
        assert!(ws.bill(id).unwrap().pdf_data.is_some(), "a cancelled bill keeps its PDF");
    }

    #[test]
    fn failed_send_keeps_the_bill_draft() {
        // No Typst package and no logo: rendering fails.
        let dir = temp_dir();
        let db = Database::create_new(&dir.join("bills.db")).unwrap();
        let typst = Arc::new(TypstWorld::with_options(&dir, &dir, false));
        let mut ws = Workspace::load(db, typst).unwrap();
        let bill = bill_of(&mut ws);
        let id = ws.add_bill(bill).unwrap();

        let err = ws.send_bill(id).unwrap_err();
        assert!(err.starts_with(&format!("Could not send bill #{id}")), "{err}");
        assert_eq!(ws.bills()[0].status, BillStatus::Draft);
        assert!(ws.bills()[0].pdf_data.is_none());
        assert_eq!(reloaded(&dir.join("bills.db")).bills()[0].status, BillStatus::Draft);
    }

    #[test]
    fn client_with_bills_cannot_be_deleted() {
        let (mut ws, path) = new_workspace();
        let bill = bill_of(&mut ws);
        let client_id = bill.client_id;
        ws.add_bill(bill.clone()).unwrap();
        ws.add_bill(bill).unwrap();

        assert_eq!(ws.delete_client(client_id).unwrap_err(), "Muster AG still has 2 bills");
        assert_eq!(ws.clients().len(), 1);
        assert_eq!(reloaded(&path).clients().len(), 1);
    }

    #[test]
    fn template_changes_do_not_reach_bills() {
        let (mut ws, path) = new_workspace();
        let tpl_id = ws.add_item_template(template("Beratung", 150.0)).unwrap();
        let mut bill = bill_of(&mut ws);
        bill.items = vec![ws.item_templates()[0].to_bill_item()];
        ws.add_bill(bill).unwrap();

        let mut changed = ws.item_templates()[0].clone();
        changed.item_type = "Support".to_string();
        changed.unit_price = 200.0;
        ws.update_item_template(changed).unwrap();
        for bill in [&ws.bills()[0], &reloaded(&path).bills()[0]] {
            assert_eq!(bill.items[0].item_type, "Beratung");
            assert_eq!(bill.items[0].unit_price, 150.0);
            assert_eq!(bill.items[0].item_template_id, Some(tpl_id));
        }

        ws.delete_item_template(tpl_id).unwrap();
        for bill in [&ws.bills()[0], &reloaded(&path).bills()[0]] {
            assert_eq!(bill.items[0].item_type, "Beratung");
            assert_eq!(bill.items[0].unit_price, 150.0);
            assert_eq!(bill.items[0].unit, "h");
            assert_eq!(bill.items[0].item_template_id, None);
        }
    }

    /// One text column of a bill row, read directly (works with `bill_items` dropped).
    fn bill_column(path: &std::path::Path, id: u64, column: &str) -> String {
        use diesel::{Connection, QueryableByName, RunQueryDsl, SqliteConnection};
        #[derive(QueryableByName)]
        struct Value {
            #[diesel(sql_type = diesel::sql_types::Text)]
            value: String,
        }
        let mut conn = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
        diesel::sql_query(format!("SELECT {column} AS value FROM bills WHERE id = {id}"))
            .get_result::<Value>(&mut conn)
            .unwrap()
            .value
    }

    #[test]
    fn failed_bill_write_leaves_no_half_written_row() {
        let (mut ws, path) = new_workspace();
        let bill = Bill { notes: "old".to_string(), ..bill_of(&mut ws) };
        let id = ws.add_bill(bill).unwrap();
        // The bill row can still be written; replacing its items then fails.
        drop_table(&path, "bill_items");

        let mut changed = ws.bills()[0].clone();
        changed.notes = "new".to_string();
        assert!(ws.update_bill(changed).is_err());
        assert_eq!(ws.bills()[0].notes, "old");
        assert_eq!(bill_column(&path, id, "notes"), "old");
    }

    #[test]
    fn failed_settings_save_keeps_cache() {
        let (mut ws, path) = new_workspace();
        drop_table(&path, "settings");
        let mut address = ws.creditor_address().clone();
        address.name = "Example GmbH".to_string();

        assert!(ws.save_settings(&address, "x").is_err());
        assert_eq!(ws.creditor_address().name, "Your Company Name");
        assert_eq!(ws.default_iban(), DEFAULT_IBAN);
    }

    #[test]
    fn pdf_export_without_pdf_fails() {
        let (mut ws, _) = new_workspace();
        let bill = bill_of(&mut ws);
        let id = ws.add_bill(bill).unwrap();
        let err = ws.pdf_export(id).unwrap_err();
        assert!(err.contains("No PDF generated yet"), "{err}");
    }

    /// Needs `@preview/payqr-swiss` in the local Typst package cache.
    #[test]
    #[ignore = "requires @preview/payqr-swiss in the Typst package cache"]
    fn generate_and_export_pdf() {
        let (mut ws, path) = new_workspace();
        let mut muster = client("Muster AG / Zürich");
        muster.address.postal_code = "8001".to_string();
        muster.address.city = "Zürich".to_string();
        muster.billing_address = muster.address.clone();
        let client_id = ws.add_client(muster).unwrap();
        ws.add_item_template(template("Beratung", 150.0)).unwrap();
        let mut bill = Bill { client_id, iban: DEFAULT_IBAN.to_string(), ..Bill::default() };
        bill.items = vec![ws.item_templates()[0].to_bill_item()];
        let id = ws.add_bill(bill).unwrap();

        ws.generate_pdf(id).unwrap();
        assert!(ws.bills()[0].pdf_created_at.is_some());
        let (pdf, name) = ws.pdf_export(id).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(name.starts_with("invoice_Muster_AG_Zürich_RF"), "{name}");
        assert!(name.ends_with(".pdf"));
        assert_eq!(reloaded(&path).bills()[0].pdf_data.as_deref(), Some(pdf.as_slice()));

        // Sending renders the final PDF and locks the bill.
        ws.send_bill(id).unwrap();
        let sent = reloaded(&path);
        assert_eq!(ws.bills()[0].status, BillStatus::Sent);
        assert_eq!(sent.bills()[0].status, BillStatus::Sent);
        assert_eq!(sent.bills()[0].pdf_data, ws.bills()[0].pdf_data);
    }

    /// Needs `@preview/payqr-swiss` in the local Typst package cache.
    #[test]
    #[ignore = "requires @preview/payqr-swiss in the Typst package cache"]
    fn send_failing_to_store_keeps_the_bill_draft() {
        let (mut ws, path) = new_workspace();
        let bill = Bill { iban: DEFAULT_IBAN.to_string(), ..bill_of(&mut ws) };
        let id = ws.add_bill(bill).unwrap();
        drop_table(&path, "bills");

        let err = ws.send_bill(id).unwrap_err();
        assert!(err.starts_with(&format!("Could not send bill #{id}")), "{err}");
        assert_eq!(ws.bills()[0].status, BillStatus::Draft);
        assert!(ws.bills()[0].pdf_data.is_none());
    }

    #[test]
    fn sanitize_filename_replaces_and_collapses() {
        assert_eq!(sanitize_filename("Muster AG / Zürich"), "Muster_AG_Zürich");
        assert_eq!(sanitize_filename("a:*?b"), "a_b");
    }
}
