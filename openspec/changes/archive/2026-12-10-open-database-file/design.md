# Design

## Context

- `BillManagerApp::new` (`src/app.rs`) opens `Database::new("bills.db")` with `.expect()`. It then fills every field (caches, `next_*_id`, creditor address, IBAN) from the DB and builds the `TypstWorld`. The app struct is never in a "no DB" state.
- `Database::new` (`src/db.rs`) builds an r2d2 pool and runs embedded migrations on whatever path it gets. SQLite creates the file if it is missing.
- The first migration creates `settings`, `clients`, `bills` and `item_templates`. Diesel also records applied migrations in `__diesel_schema_migrations`.
- `TypstWorld::new` scans fonts, which is expensive. It must not be rebuilt when switching databases.
- Native dialogs already use blocking `rfd::FileDialog` calls from inside the UI frame (`save_pdf_to_file`).

Requirements are in `specs/database-file-selection/spec.md`.

## Goals / Non-Goals

**Goals:**
- Switching databases resets all DB-derived state and UI state, so no state from the previous file can leak into the new one.
- `ui.rs` and the DB-backed methods of `BillManagerApp` change as little as possible.
- Opening and creating databases is testable without a GUI.

**Non-Goals:**
- Recent-files list, command-line path argument, drag-and-drop.
- Moving `templates/` or changing how `TypstWorld` resolves files.
- Locking a file against being opened by two app instances at once.

## Decisions

### 1. A shell around `BillManagerApp`, rebuilt on every switch

A new top-level `AppShell` implements `eframe::App` and holds:

```
AppShell
  +-- session: Option<BillManagerApp>   None = start screen
  +-- typst: Arc<TypstWorld>            built once, shared into each session
  +-- config: AppConfig / config path
  +-- error: Option<String>             last open/create error
  +-- title: String                     last title sent to the viewport
```

Opening a database builds a brand-new `BillManagerApp` from a `Database`. Only if that succeeds does it replace `session`. Dropping the old session drops its pool and resets every UI field (open forms, editing buffers, selected tab), with no special clean-up code.

`BillManagerApp::new(cc)` becomes `BillManagerApp::load(db: Database, typst: Arc<TypstWorld>) -> Self`. The loading logic stays the same. `typst` becomes `Arc<TypstWorld>`, and `generate_bill_pdf(&self.typst, ...)` keeps working through deref.

*Alternative considered:* move the DB handle and caches into a `Workspace` struct inside a long-lived `BillManagerApp` (discussed while exploring). It's cleaner in theory, but it would touch every `app.clients` / `app.bills` / ... access in `ui.rs` (about 18 sites) and every DB method. It would also need explicit code to reset the UI state on a switch. The shell gives the same isolation for far less change.

### 2. Shell owns the File menu; deferred file actions

Every frame, the shell draws a menu bar panel first: `File > New... / Open... / Close` (Close is disabled without a session), plus a dismissible error label when `error` is set. Then it either draws the start screen or delegates to `session.ui(ui, frame)`. Clicks only record a `FileAction::{New, Open, Close}`. After rendering, the shell runs the blocking `rfd` dialog and the open/create logic, following the project's deferred-mutation pattern. `BillManagerApp` does not need to know the menu exists.

### 3. Database entry points in `db.rs`

The public `Database::new(path)` is replaced by:

- `Database::open_existing(path)`:
  1. Fail if `path` is not an existing regular file. This check comes first so SQLite never creates a file.
  2. Connect and query `sqlite_master` for the tables `bills` and `__diesel_schema_migrations`. A non-SQLite file fails here with SQLite's "file is not a database" error. That error is wrapped as "could not be opened as a database".
  3. If either table is missing, return "not a bill manager database". Nothing has been written at this point.
  4. Run pending migrations and build the pool.
- `Database::create_new(path)`: fail if `path` exists. Otherwise connect (which creates the file) and run all migrations. If migrations fail, delete the file that was just created.

Both share a private `connect_and_migrate(path)`. The check in step 2 runs on a single plain `SqliteConnection` before the pool exists.

*Alternative considered:* accept any SQLite file and let migrations create the tables. That was rejected because it silently changes unrelated databases.

### 3b. Close forgets the database

File > Close drops the session and sets `last_database` to `None`, so quitting after a close starts on the start screen. This matches what you saw when you quit. The folder of the last opened database is kept separately in memory (`last_dir`), so file dialogs still start there after a close.

*Alternative considered:* closing only the running session and keeping the remembered path. Rejected: the next start would quietly reopen a file you had just closed.

### 4. Config file: JSON in the user config dir

- Path: `dirs::config_dir()/bill-manager/config.json`. If `config_dir()` is `None`, the app runs without remembering anything.
- Contents: `AppConfig { last_database: Option<PathBuf> }`, using serde with `#[serde(default)]` so fields can be added later.
- Loading: a missing file, a read error or a parse error all give `AppConfig::default()` and an `eprintln!` warning.
- Saving: create the directory, write to `config.json.tmp`, then rename. A failure is logged and does not stop the app.
- The stored path is `std::fs::canonicalize`d, so it does not depend on the working directory.
- `load_from(path)` / `save_to(path)` take explicit paths so tests can use a temporary directory.

*Alternative considered:* TOML. It's easier to edit by hand but needs a new crate, while `serde_json` is already a dependency. Another option was eframe's `persistence` feature. It's opaque, tied to the app id, and the path would be needed before the app exists, so it was also rejected.

### 5. Startup resolution

```
config.last_database = Some(p)?
   yes -> open_existing(p) --ok--> session
                           --err-> start screen + error
   no  -> start screen
```

The working directory is never searched. Which database is open is always the result of an explicit choice, either now or remembered from an earlier run.

*Alternative considered:* fall back to `./bills.db` when nothing is remembered, so existing setups open with no prompt. Rejected: it keeps the "depends on where you launched it" behavior this change removes. Opening the file once with Open... costs existing users only one click.

### 6. Dialog details

- Open: `pick_file()`, with filters "Bill database" (`db`, `sqlite`, `sqlite3`) and "All files". It starts in the folder of the current or remembered database, if known.
- New: `save_file()` with default file name `bills.db` and the same filters and starting folder.
- After either one succeeds: replace the session, set `config.last_database`, save the config and clear `error`.

### 7. Window title

`Bill Manager - <file name>`, or `Bill Manager` when no database is open. A `ViewportCommand::Title` is sent only when the computed title differs from `title`, so the command is not sent every frame.

## Risks / Trade-offs

- [Native save dialogs (GTK, portal, macOS) ask "replace?" themselves. If you confirm, the app then refuses because the file exists, which is a confusing extra step.] → The error message says the file exists and to use File > Open instead. Refusing is preferred over deleting a file that might be your only copy of a database.
- [Blocking `rfd` dialogs freeze rendering while they are open.] → The project already accepts this for PDF export. Async dialogs are out of scope.
- [`TypstWorld` and `templates/` still resolve from the working directory, so a database moved elsewhere doesn't take its templates with it.] → Stated as out of scope in the proposal.
- [Two app instances can open the same file.] → SQLite locking keeps writes safe. The caches may go stale, but that is already true today.
- [Time-of-check vs. time-of-use between the existence check and connecting.] → Acceptable for a single-user desktop app.

## Migration Plan

- No data migration. On the first start after upgrading, existing users see the start screen and open their existing `bills.db` with Open... (pending migrations apply as before). From then on, it is remembered.
- Rollback: older builds ignore `config.json` and open `./bills.db` as before.
