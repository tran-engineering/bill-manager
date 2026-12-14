use diesel::prelude::*;
use diesel::r2d2::{self, ConnectionManager};
use diesel::sqlite::SqliteConnection;
use diesel_migrations::MigrationHarness;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use super::{Database, MIGRATIONS};

/// Enforces foreign keys on every pooled connection (SQLite's default is off).
#[derive(Debug)]
struct ForeignKeys;

impl r2d2::CustomizeConnection<SqliteConnection, r2d2::Error> for ForeignKeys {
    fn on_acquire(&self, conn: &mut SqliteConnection) -> Result<(), r2d2::Error> {
        diesel::sql_query("PRAGMA foreign_keys = ON")
            .execute(conn)
            .map(|_| ())
            .map_err(r2d2::Error::QueryError)
    }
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
        let url = path_str(path)?;

        // Migrations run with foreign keys off: some rebuild tables, and SQLite
        // ignores the pragma inside the transaction each migration runs in.
        let mut conn = SqliteConnection::establish(url).map_err(|e| other(&e))?;
        conn.run_pending_migrations(MIGRATIONS)
            .map_err(|e| other(&format!("failed to run migrations: {}", e)))?;
        drop(conn);

        let manager = ConnectionManager::<SqliteConnection>::new(url);
        let pool = r2d2::Pool::builder()
            .connection_customizer(Box::new(ForeignKeys))
            .build(manager)
            .map_err(|e| other(&e))?;

        Ok(Database { pool })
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
