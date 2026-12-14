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

**Layered architecture with in-memory caching.** Dependencies point one way:

```
shell --> workspace::view --> workspace --> store   --> domain
                                         \--> invoice --> domain, pdf
```

`domain` depends on no other crate module. Keep it free of egui, Diesel and Typst.

1. **Domain** (`src/domain/`)
   - Plain types and rules: `Address`, `Client`, `Bill`, `BillItem`, `BillStatus`, `ItemTemplate`, `validate_iban`, `Bill::generate_scor_reference`
   - Lifecycle rules live here: `BillStatus::can_change_to` / `next_choices`, `Bill::is_locked`, `Bill::duplicate`, `Bill::without_blank_items`
   - One file per entity; `domain/mod.rs` re-exports everything, so import via `crate::domain::{...}`

2. **Database Layer** (`src/store/`)
   - Diesel ORM with SQLite backend. `store` is the only module that uses Diesel: `models.rs` (row structs) and `schema.rs` are private to it, and it exports only `Database` and `DbOpenError`
   - Manages persistence for clients, bills, item templates, and settings
   - Connection pooling via `r2d2`. Every pooled connection enables `PRAGMA foreign_keys` (`ForeignKeys` customizer in `open.rs`); migrations run first on a separate plain connection, because the pragma has no effect inside a migration's transaction
   - Bill writes: `insert_bill` (assigns the reference from the new id in the same transaction), `update_bill` (never writes the reference), `set_bill_status` and `mark_sent` (write only their own columns, so bills whose client was deleted before foreign keys were enforced stay changeable)
   - Database file is chosen by the user. There is no default path, and no file is created implicitly
   - Entry points: `Database::open_existing(path)` (existing file only; checks for the `bills` and `__diesel_schema_migrations` tables before migrating, so unrelated files are never modified) and `Database::create_new(path)` (refuses existing paths)
   - Both return `Result<Database, DbOpenError>`; all other database methods return `Result<T, Box<dyn Error>>`
   - `Database` methods are split over several `impl Database` blocks, one file per concern: `open.rs` (open/create), `settings.rs`, `clients.rs`, `bills.rs`, `templates.rs`. Row <-> domain conversion lives next to the queries in the entity file

3. **Shell** (`src/shell/`: `mod.rs`, `config.rs`)
   - `AppShell` is the only `eframe::App`. It owns the shared `Arc<TypstWorld>`, the File menu (New... / Open... / Close; Close forgets the remembered path), the start screen, and `Option<Session>` (an open `WorkspaceView` plus its path)
   - Opening or switching databases calls `Workspace::load(db, typst)` and replaces the session only if that succeeds, which also resets all UI state. If loading fails, the current session stays open and the error is shown (at startup: on the start screen)
   - The last opened path is stored in `<config dir>/bill-manager/config.json` (`AppConfig`) and reopened on startup. With nothing remembered, the start screen is shown

4. **Workspace** (`src/workspace/mod.rs`, no egui)
   - `Workspace` is one open database: it owns the `Database` (plain, no mutex; the app is single-threaded and `Database` pools its connections), the shared `Arc<TypstWorld>` and the in-memory cache of clients, bills, item templates and settings
   - The cache is the single source of truth for what the window shows (see Data Flow Pattern)
   - Read accessors (`clients()`, `bills()`, `client(id)`, ...) and operations returning `Result<_, String>` with a user-readable message: add/update/delete for each entity, `set_bill_status`, `send_bill`, `save_settings`, `generate_pdf`, `pdf_export` (bytes and suggested filename; no dialog)
   - Enforces the bill lifecycle (spec `bill-lifecycle`), so it holds even if the view is wrong: `update_bill`, `delete_bill` and `generate_pdf` refuse locked bills; `set_bill_status` follows `can_change_to` and refuses Sent (use `send_bill`, which renders the final PDF and marks the bill Sent in one write); `delete_client` refuses clients that still have bills
   - Tests run against a real temporary database (`Database::create_new`) and force write failures by dropping a table through a second connection

5. **View** (`src/workspace/view/`)
   - `WorkspaceView` holds the `Workspace`, the selected tab, the open forms (`Option<Form<T>>`: open while `Some`, with the form's own `validation` message), the settings buffer, the toasts and the notifier. `show(ui)` is called by `AppShell` each frame
   - One file per tab: `bills.rs`, `clients.rs`, `templates.rs`, `settings.rs`. Each reads only from the workspace cache
   - Uses deferred mutation pattern: collects actions during render, applies after
   - Feedback for actions (spec `action-feedback`):
     - Every failed operation becomes an error toast (`toast.rs`): it stays until dismissed, and identical messages are merged with a counter
     - A form closes only when saving succeeded; on failure the input stays. Validation messages stay inside the form
     - PDF generated / PDF saved are sent as OS notifications (`notify.rs`, `notify-rust`). If sending fails, an info toast is shown instead, which disappears after 4 s
     - The PDF save dialog (`rfd`) lives in `bills.rs`

### Data Flow Pattern

**Read Operations:** the view reads only from the `Workspace` cache. It never queries the database while drawing.
```rust
for bill in view.ws.bills() { /* ... */ }
```

**Write Operations:** write to the database first, update the cache only if that succeeded, and return the error otherwise. A failed operation leaves the cache unchanged, so the window always shows what is stored.
```rust
pub fn delete_bill(&mut self, id: u64) -> Result<(), String> {
    self.db
        .delete_bill(id)
        .map_err(|e| format!("Could not delete bill: {e}"))?;  // 1. database
    self.bills.retain(|b| b.id != id);                          // 2. cache
    Ok(())
}
```

Cache exactly what the database stores (e.g. `add_bill` drops blank items and caches the id and reference the store assigned). Store writes that need several statements run in one transaction (`insert_bill`, `update_bill`, `delete_bill`), so a failure leaves nothing half-written.

### Core Data Models

**Dual model pattern for each entity:**
- Domain models (`src/domain/`): `Client`, `Bill`, `BillItem`, `ItemTemplate` - Used in UI and business logic
- Database models (`src/store/models.rs`): `ClientDb`, `BillDb`, `BillItemDb`, `ItemTemplateDb` - Diesel representations
- Conversion happens in the `src/store/` entity files (`clients.rs`, `bills.rs`, `templates.rs`)

**Bill lifecycle** (spec `bill-lifecycle`):
1. Draft → Sent (via `send_bill`: generates the final PDF) → any of Sent/Paid/Overdue → Cancelled (final). Nothing goes back to Draft
2. Only Draft bills can be edited, deleted or have their PDF (re)generated. Sent, Paid, Overdue and Cancelled bills are locked; their stored PDF is the document. Duplicate creates a new Draft from any bill
3. The reference is assigned automatically on the first save and is read-only
4. PDFs stored as `Vec<u8>` in database, cached in `Bill.pdf_data`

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
   - `AppShell` builds one instance at startup and shares it (`Arc`) with every `Workspace`, so switching databases does not repeat the font scan
   - Result stored in database via `save_bill_pdf()` and cached in the bill object
   - Packages are not downloaded automatically; a missing package errors with download instructions

**Package cache location:** `~/.cache/typst/packages/` (or system equivalent)

### Database Schema

**Key tables managed by Diesel:**
- `clients` - Customer information with separate billing addresses
- `bills` - Invoices (header data, status, generated PDF)
- `bill_items` - Line items of a bill: `bill_id`, `item_template_id`, `quantity`, `note`
- `item_templates` - Reusable line item templates
- `settings` - Key-value store for app configuration (creditor address, default IBAN)

**Important:** A bill item stores its own item type, unit price, unit, quantity and note (copied from the template when it is added). `item_template_id` is only an optional link (`ON DELETE SET NULL`), so editing or deleting a template never changes existing bills. `bills.client_id` is a foreign key, so a client with bills cannot be deleted.

### Special Features

**SCOR Reference Generation:**
- ISO 11649 compliant creditor references
- Format: `RF` + check digits + custom reference string
- Generated via `Bill::generate_scor_reference()` using `iso_11649` crate

**IBAN Validation:**
- Uses `iban` crate for validation
- Supports formatted input (with spaces)
- Function: `validate_iban()` in `src/domain/iban.rs`

**Filename Sanitization:**
- `sanitize_filename()` handles cross-platform path safety
- Replaces problematic characters: `/ \ : * ? " < > |`
- Normalizes whitespace and removes consecutive underscores
- Used for PDF export filenames (in `src/workspace/mod.rs`)

## Important Patterns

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
    let result = view.ws.delete_item_template(id);
    view.report(result);  // Err --> error toast
}
```

### Error Handling
- Database operations return `Result<T, Box<dyn Error>>`
- `Workspace` operations return `Result<T, String>` with a message meant for the user; convert with `.map_err(|e| format!("Could not ...: {e}"))`
- Never `.expect()`, `.unwrap()` or `.ok()` a database or PDF result in `workspace`: return it, and let the view turn it into an error toast
- Do not `println!` results: successes the user cannot see in the window go through `notify::success`

## Diesel Migrations

Migrations are embedded in binary via `embed_migrations!` macro. They run automatically on first database connection. Schema changes require:
1. Create migration: `diesel migration generate migration_name`
2. Rebuild to embed new migrations
3. Schema is auto-regenerated in `src/store/schema.rs` (set in `diesel.toml`)
