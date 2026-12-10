use diesel::prelude::*;
use diesel::r2d2::{self, ConnectionManager, Pool};
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::app::{Bill, BillItem, BillStatus, Client, ItemTemplate};
use crate::models::{BillDb, BillItemDb, ClientDb, ItemTemplateDb, NewBill, NewBillItem, NewClient, NewItemTemplate, Setting};
use crate::schema::{bill_items, bills, clients, item_templates, settings};
use std::collections::HashMap;
use crate::types::Address;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub type DbPool = Pool<ConnectionManager<SqliteConnection>>;

pub struct Database {
    pool: DbPool,
}

/// Why a database file could not be opened or created.
#[derive(Debug)]
pub enum DbOpenError {
    /// Open: no file at the path.
    NotFound(PathBuf),
    /// Open: the path exists but is not a regular file.
    NotAFile(PathBuf),
    /// Open: the file is not a readable SQLite database.
    NotADatabase(PathBuf, String),
    /// Open: a SQLite database, but without the bill manager tables.
    NotABillDatabase(PathBuf),
    /// New: a file already exists at the path.
    AlreadyExists(PathBuf),
    /// Anything else (connection pool, migrations, I/O).
    Other(PathBuf, String),
}

impl fmt::Display for DbOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(p) => write!(f, "Database file not found: {}", p.display()),
            Self::NotAFile(p) => write!(f, "Not a file: {}", p.display()),
            Self::NotADatabase(p, e) => {
                write!(f, "{} could not be opened as a database: {}", p.display(), e)
            }
            Self::NotABillDatabase(p) => write!(
                f,
                "{} is not a bill manager database (its tables are missing)",
                p.display()
            ),
            Self::AlreadyExists(p) => write!(
                f,
                "{} already exists. Use File > Open to open an existing database.",
                p.display()
            ),
            Self::Other(p, e) => write!(f, "Failed to open {}: {}", p.display(), e),
        }
    }
}

impl Error for DbOpenError {}

/// Tables whose presence marks a file as a bill manager database.
const REQUIRED_TABLES: [&str; 2] = ["bills", "__diesel_schema_migrations"];

#[derive(QueryableByName)]
struct TableName {
    #[diesel(sql_type = diesel::sql_types::Text)]
    name: String,
}

fn path_str(path: &Path) -> Result<&str, DbOpenError> {
    path.to_str()
        .ok_or_else(|| DbOpenError::Other(path.to_path_buf(), "path is not valid UTF-8".into()))
}

impl Database {
    /// Opens an existing bill manager database and applies pending migrations.
    /// Never creates a file, and never writes to a file that is not a bill manager database.
    pub fn open_existing(path: &Path) -> Result<Self, DbOpenError> {
        // Checked before connecting: SQLite would otherwise create a missing file.
        if !path.exists() {
            return Err(DbOpenError::NotFound(path.to_path_buf()));
        }
        if !path.is_file() {
            return Err(DbOpenError::NotAFile(path.to_path_buf()));
        }

        let url = path_str(path)?;
        let not_db = |e: &dyn fmt::Display| DbOpenError::NotADatabase(path.to_path_buf(), e.to_string());
        let mut conn = SqliteConnection::establish(url).map_err(|e| not_db(&e))?;
        let tables: Vec<TableName> = diesel::sql_query("SELECT name FROM sqlite_master WHERE type = 'table'")
            .load(&mut conn)
            .map_err(|e| not_db(&e))?;
        drop(conn);

        let has_all = REQUIRED_TABLES
            .iter()
            .all(|required| tables.iter().any(|t| t.name == *required));
        if !has_all {
            return Err(DbOpenError::NotABillDatabase(path.to_path_buf()));
        }

        Self::connect_and_migrate(path)
    }

    /// Creates a new, empty bill manager database with all migrations applied.
    /// Refuses to touch a path where a file already exists.
    pub fn create_new(path: &Path) -> Result<Self, DbOpenError> {
        if path.exists() {
            return Err(DbOpenError::AlreadyExists(path.to_path_buf()));
        }

        Self::connect_and_migrate(path).inspect_err(|_| {
            // Don't leave a half-initialised file behind.
            let _ = std::fs::remove_file(path);
        })
    }

    fn connect_and_migrate(path: &Path) -> Result<Self, DbOpenError> {
        let other = |e: &dyn fmt::Display| DbOpenError::Other(path.to_path_buf(), e.to_string());

        let manager = ConnectionManager::<SqliteConnection>::new(path_str(path)?);
        let pool = r2d2::Pool::builder().build(manager).map_err(|e| other(&e))?;

        let mut conn = pool.get().map_err(|e| other(&e))?;
        conn.run_pending_migrations(MIGRATIONS)
            .map_err(|e| other(&format!("failed to run migrations: {}", e)))?;
        drop(conn);

        Ok(Database { pool })
    }

    fn get_conn(&self) -> Result<r2d2::PooledConnection<ConnectionManager<SqliteConnection>>, Box<dyn Error>> {
        Ok(self.pool.get()?)
    }

    // Settings operations
    pub fn save_setting(&self, key: &str, value: &str) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::replace_into(settings::table)
            .values(&Setting {
                key: key.to_string(),
                value: value.to_string(),
            })
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let result = settings::table
            .filter(settings::key.eq(key))
            .select(settings::value)
            .first::<String>(&mut conn)
            .optional()?;

        Ok(result)
    }

    pub fn save_creditor_address(&self, address: &Address) -> Result<(), Box<dyn Error>> {
        let json = serde_json::to_string(address)?;
        self.save_setting("creditor_address", &json)
    }

    pub fn get_creditor_address(&self) -> Result<Option<Address>, Box<dyn Error>> {
        if let Some(json) = self.get_setting("creditor_address")? {
            let address: Address = serde_json::from_str(&json)?;
            Ok(Some(address))
        } else {
            Ok(None)
        }
    }

    pub fn save_default_iban(&self, iban: &str) -> Result<(), Box<dyn Error>> {
        self.save_setting("default_iban", iban)
    }

    pub fn get_default_iban(&self) -> Result<Option<String>, Box<dyn Error>> {
        self.get_setting("default_iban")
    }

    // Client operations
    pub fn save_client(&self, client: &Client) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        if client.id == 0 {
            // Insert new client
            let new_client = NewClient {
                name: client.name.clone(),
                email: client.email.clone(),
                phone: client.phone.clone(),
                address_name: client.address.name.clone(),
                address_street: client.address.street.clone(),
                address_building_number: client.address.building_number.clone(),
                address_postal_code: client.address.postal_code.clone(),
                address_city: client.address.city.clone(),
                address_country: client.address.country.clone(),
                billing_address_name: Some(client.billing_address.name.clone()),
                billing_address_street: client.billing_address.street.clone(),
                billing_address_building_number: client.billing_address.building_number.clone(),
                billing_address_postal_code: Some(client.billing_address.postal_code.clone()),
                billing_address_city: Some(client.billing_address.city.clone()),
                billing_address_country: Some(client.billing_address.country.clone()),
            };

            let id = diesel::insert_into(clients::table)
                .values(&new_client)
                .returning(clients::id)
                .get_result::<i32>(&mut conn)?;

            Ok(id as u64)
        } else {
            // Update existing client
            let client_db = ClientDb {
                id: client.id as i32,
                name: client.name.clone(),
                email: client.email.clone(),
                phone: client.phone.clone(),
                address_name: client.address.name.clone(),
                address_street: client.address.street.clone(),
                address_building_number: client.address.building_number.clone(),
                address_postal_code: client.address.postal_code.clone(),
                address_city: client.address.city.clone(),
                address_country: client.address.country.clone(),
                billing_address_name: Some(client.billing_address.name.clone()),
                billing_address_street: client.billing_address.street.clone(),
                billing_address_building_number: client.billing_address.building_number.clone(),
                billing_address_postal_code: Some(client.billing_address.postal_code.clone()),
                billing_address_city: Some(client.billing_address.city.clone()),
                billing_address_country: Some(client.billing_address.country.clone()),
            };

            diesel::update(clients::table.filter(clients::id.eq(client.id as i32)))
                .set(&client_db)
                .execute(&mut conn)?;

            Ok(client.id)
        }
    }

    pub fn get_all_clients(&self) -> Result<Vec<Client>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let clients_db: Vec<ClientDb> = clients::table
            .order(clients::name.asc())
            .load::<ClientDb>(&mut conn)?;

        let clients = clients_db.into_iter().map(|c| {
            let billing_address = if c.billing_address_name.is_some()
                && c.billing_address_postal_code.is_some()
                && c.billing_address_city.is_some()
                && c.billing_address_country.is_some() {
                Address {
                    name: c.billing_address_name.unwrap(),
                    street: c.billing_address_street.clone(),
                    building_number: c.billing_address_building_number.clone(),
                    postal_code: c.billing_address_postal_code.unwrap(),
                    city: c.billing_address_city.unwrap(),
                    country: c.billing_address_country.unwrap(),
                }
            } else {
                // Use regular address as billing address for backward compatibility
                Address {
                    name: c.address_name.clone(),
                    street: c.address_street.clone(),
                    building_number: c.address_building_number.clone(),
                    postal_code: c.address_postal_code.clone(),
                    city: c.address_city.clone(),
                    country: c.address_country.clone(),
                }
            };

            Client {
                id: c.id as u64,
                name: c.name,
                email: c.email,
                phone: c.phone,
                address: Address {
                    name: c.address_name,
                    street: c.address_street,
                    building_number: c.address_building_number,
                    postal_code: c.address_postal_code,
                    city: c.address_city,
                    country: c.address_country,
                },
                billing_address,
            }
        }).collect();

        Ok(clients)
    }

    pub fn delete_client(&self, id: u64) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::delete(clients::table.filter(clients::id.eq(id as i32)))
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_next_client_id(&self) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let max_id: Option<Option<i32>> = clients::table
            .select(diesel::dsl::max(clients::id))
            .first(&mut conn)
            .optional()?;

        Ok((max_id.flatten().unwrap_or(0) + 1) as u64)
    }

    // Bill operations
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

    // Item template operations
    pub fn save_item_template(&self, template: &ItemTemplate) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        if template.id == 0 {
            // Insert new template
            let new_template = NewItemTemplate {
                item_type: template.item_type.clone(),
                unit_price: template.unit_price,
                unit: template.unit.clone(),
            };

            let id = diesel::insert_into(item_templates::table)
                .values(&new_template)
                .returning(item_templates::id)
                .get_result::<i32>(&mut conn)?;

            Ok(id as u64)
        } else {
            // Update existing template
            let template_db = ItemTemplateDb {
                id: template.id as i32,
                item_type: template.item_type.clone(),
                unit_price: template.unit_price,
                unit: template.unit.clone(),
            };

            diesel::update(item_templates::table.filter(item_templates::id.eq(template.id as i32)))
                .set(&template_db)
                .execute(&mut conn)?;

            Ok(template.id)
        }
    }

    pub fn get_all_item_templates(&self) -> Result<Vec<ItemTemplate>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let templates_db: Vec<ItemTemplateDb> = item_templates::table
            .order(item_templates::item_type.asc())
            .load::<ItemTemplateDb>(&mut conn)?;

        let templates = templates_db.into_iter().map(|t| {
            ItemTemplate {
                id: t.id as u64,
                item_type: t.item_type,
                unit_price: t.unit_price,
                unit: t.unit,
            }
        }).collect();

        Ok(templates)
    }

    pub fn delete_item_template(&self, id: u64) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::delete(item_templates::table.filter(item_templates::id.eq(id as i32)))
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_next_template_id(&self) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let max_id: Option<Option<i32>> = item_templates::table
            .select(diesel::dsl::max(item_templates::id))
            .first(&mut conn)
            .optional()?;

        Ok((max_id.flatten().unwrap_or(0) + 1) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Fresh, empty directory under the system temp dir.
    fn temp_dir() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bill-manager-db-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_missing_path_fails_without_creating_file() {
        let path = temp_dir().join("missing.db");
        let err = Database::open_existing(&path).err().unwrap();
        assert!(matches!(err, DbOpenError::NotFound(_)), "{err}");
        assert!(!path.exists());
    }

    #[test]
    fn open_directory_fails() {
        let dir = temp_dir();
        let err = Database::open_existing(&dir).err().unwrap();
        assert!(matches!(err, DbOpenError::NotAFile(_)), "{err}");
    }

    #[test]
    fn open_text_file_fails_and_leaves_it_unchanged() {
        let path = temp_dir().join("notes.db");
        let content = b"this is definitely not a SQLite database, just some plain text\n".repeat(20);
        fs::write(&path, &content).unwrap();

        let err = Database::open_existing(&path).err().unwrap();
        assert!(matches!(err, DbOpenError::NotADatabase(..)), "{err}");
        assert_eq!(fs::read(&path).unwrap(), content);
    }

    #[test]
    fn open_unrelated_sqlite_fails_and_leaves_it_unchanged() {
        let path = temp_dir().join("other.db");
        {
            let mut conn = SqliteConnection::establish(path.to_str().unwrap()).unwrap();
            diesel::sql_query("CREATE TABLE things (id INTEGER PRIMARY KEY, name TEXT)")
                .execute(&mut conn)
                .unwrap();
        }
        let before = fs::read(&path).unwrap();

        let err = Database::open_existing(&path).err().unwrap();
        assert!(matches!(err, DbOpenError::NotABillDatabase(_)), "{err}");
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn open_valid_database_succeeds() {
        let path = temp_dir().join("bills.db");
        drop(Database::create_new(&path).unwrap());

        let db = Database::open_existing(&path).unwrap();
        assert!(db.get_all_clients().unwrap().is_empty());
    }

    #[test]
    fn create_new_gives_empty_database() {
        let path = temp_dir().join("new.db");
        let db = Database::create_new(&path).unwrap();
        assert!(path.is_file());
        assert!(db.get_all_clients().unwrap().is_empty());
        assert!(db.get_all_bills().unwrap().is_empty());
        assert!(db.get_all_item_templates().unwrap().is_empty());
    }

    #[test]
    fn create_new_refuses_existing_file() {
        let path = temp_dir().join("existing.db");
        fs::write(&path, b"keep me").unwrap();

        let err = Database::create_new(&path).err().unwrap();
        assert!(matches!(err, DbOpenError::AlreadyExists(_)), "{err}");
        assert_eq!(fs::read(&path).unwrap(), b"keep me");
    }
}
