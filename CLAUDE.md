# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Swiss QR Bill Manager - A desktop application for managing invoices with Swiss QR bill generation, built with Rust, egui, and Diesel ORM.

## Build and Run Commands

```bash
# Build the application
cargo build

# Run the application
cargo run

# Check for compilation errors without building
cargo check

# Build for release
cargo build --release

# Run tests
cargo test
```

## Architecture

### Application Structure

**Layered architecture with in-memory caching:**

1. **Database Layer** (`src/db.rs`)
   - Diesel ORM with SQLite backend
   - Manages persistence for clients, bills, item templates, and settings
   - Connection pooling via `r2d2`
   - Database file is chosen by the user. There is no default path, and no file is created implicitly
   - Entry points: `Database::open_existing(path)` (existing file only; checks for the `bills` and `__diesel_schema_migrations` tables before migrating, so unrelated files are never modified) and `Database::create_new(path)` (refuses existing paths)
   - Both return `Result<Database, DbOpenError>`; all other database methods return `Result<T, Box<dyn Error>>`

2. **Shell** (`src/shell.rs`, `src/config.rs`)
   - `AppShell` is the `eframe::App`. It owns the shared `Arc<TypstWorld>`, the File menu (New... / Open... / Close; Close forgets the remembered path), the start screen, and `Option<Session>` (an open `BillManagerApp` plus its path)
   - Switching databases builds a fresh `BillManagerApp::load(db, typst)` and replaces the old one only on success, which also resets all UI state
   - The last opened path is stored in `<config dir>/bill-manager/config.json` (`AppConfig`) and reopened on startup. With nothing remembered, the start screen is shown

3. **Application State** (`src/app.rs`)
   - `BillManagerApp` holds both database reference AND in-memory caches
   - Caches must be kept in sync with database on all mutations
   - Pattern: Always update DB first, then update in-memory cache
   - Database access through `Arc<Mutex<Database>>` for thread-safety

4. **UI Layer** (`src/ui.rs`)
   - egui-based immediate mode GUI
   - UI reads from database via `app.get_bills()` (not from cache directly)
   - Uses deferred mutation pattern: collects actions during render, applies after

### Data Flow Pattern

**Read Operations:**
```rust
// UI should fetch fresh data from DB, not use app.bills directly
let bills = app.get_bills().unwrap_or_default();
```

**Write Operations:**
```rust
// 1. Write to database
let db = self.db.lock().unwrap();
db.save_bill(&bill)?;
drop(db);

// 2. Update in-memory cache
if let Some(pos) = self.bills.iter().position(|b| b.id == bill.id) {
    self.bills[pos] = bill;
}
```

### Core Data Models

**Dual model pattern for each entity:**
- Application models (`app.rs`): `Client`, `Bill`, `ItemTemplate` - Used in UI and business logic
- Database models (`models.rs`): `ClientDb`, `BillDb`, `ItemTemplateDb` - Diesel representations
- Conversion happens in `db.rs` methods

**Bill lifecycle:**
1. Draft → Sent → Paid/Overdue (tracked via `BillStatus` enum)
2. PDF generation is separate from bill creation
3. PDFs stored as `Vec<u8>` in database, cached in `Bill.pdf_data`

### PDF Generation

**Two-step process using Typst:**

1. **Template rendering** (`src/invoice.rs`):
   - Uses Typst templates (expected in `templates/` directory)
   - `text_placeholder` crate for variable substitution
   - QR bill rendered by the `payqr-swiss` Typst package
   - `generate_bill_pdf(&TypstWorld, bill, client, creditor)` fills the template and hands it to the world

2. **PDF compilation** (`src/pdf/`, bill-agnostic: only compiles Typst source):
   - `TypstWorld` is a reusable compiler: create once, then `compile_pdf(&[u8]) -> Result<Vec<u8>, TypstError>` any number of times
   - Fonts are scanned and the package cache located at construction; each compile gets its own short-lived `World` view holding the source
   - Local files (e.g. `logo.svg`) resolve relative to the world's root (`templates/`)
   - `AppShell` builds one instance at startup and shares it (`Arc`) with every `BillManagerApp` session (`app.typst`), so switching databases does not repeat the font scan
   - Result stored in database via `save_bill_pdf()` and cached in the bill object
   - Packages are not downloaded automatically; a missing package errors with download instructions

**Package cache location:** `~/.cache/typst/packages/` (or system equivalent)

### Database Schema

**Key tables managed by Diesel:**
- `clients` - Customer information with separate billing addresses
- `bills` - Invoices with JSON-serialized line items
- `item_templates` - Reusable line item templates
- `settings` - Key-value store for app configuration (creditor address, default IBAN)

**Important:** Bill items are stored as JSON string in `bills.items` column, not normalized.

### Special Features

**SCOR Reference Generation:**
- ISO 11649 compliant creditor references
- Format: `RF` + check digits + custom reference string
- Generated via `Bill::generate_scor_reference()` using `iso_11649` crate

**IBAN Validation:**
- Uses `iban` crate for validation
- Supports formatted input (with spaces)
- Function: `validate_iban()` in `app.rs`

**Filename Sanitization:**
- `sanitize_filename()` handles cross-platform path safety
- Replaces problematic characters: `/ \ : * ? " < > |`
- Normalizes whitespace and removes consecutive underscores
- Used for PDF export filenames

## Important Patterns

### Mutex Handling
Always drop mutex guards explicitly before long operations:
```rust
let db = self.db.lock().unwrap();
let result = db.operation();
drop(db);  // Explicit drop before next operation
```

### UI State Management
egui uses immediate mode rendering - collect mutations during render pass, apply afterward:
```rust
let mut item_to_delete: Option<u64> = None;
// ... in render loop ...
if ui.button("Delete").clicked() {
    item_to_delete = Some(id);
}
// ... after render ...
if let Some(id) = item_to_delete {
    app.delete_item(id);
}
```

### Error Handling
- Database operations return `Result<T, Box<dyn Error>>`
- UI-facing methods return `Result<T, String>` for display
- Use `.map_err(|e| format!("Context: {}", e))` when converting

## Diesel Migrations

Migrations are embedded in binary via `embed_migrations!` macro. They run automatically on first database connection. Schema changes require:
1. Create migration: `diesel migration generate migration_name`
2. Rebuild to embed new migrations
3. Schema is auto-regenerated in `src/schema.rs`
