# Tasks

## 1. Database entry points (`src/db.rs`)

- [x] 1.1 Extract a private `connect_and_migrate(path)` from `Database::new`, and verify `cargo check` passes.
- [x] 1.2 Add `Database::open_existing(path)`. It rejects a missing path or a non-file without creating anything. It checks `sqlite_master` for `bills` and `__diesel_schema_migrations` before migrating. It returns distinct errors for "not a database" and "not a bill manager database". Verify with unit tests in a unique `std::env::temp_dir()` subdirectory covering: missing path (no file created afterwards), a text file (bytes unchanged), a SQLite file with an unrelated table (bytes unchanged), and a valid DB (opens).
- [x] 1.3 Add `Database::create_new(path)`. It refuses an existing path, creates the file and runs all migrations, and removes the file if migrations fail. Verify with unit tests: a new path gives an openable DB with zero clients, bills and templates, and an existing path gives an error with the file's bytes unchanged.
- [x] 1.4 Remove the public `Database::new` and switch callers to the new entry points. Verify `cargo test` passes.

## 2. Config file

- [x] 2.1 Add a config module with `AppConfig { last_database: Option<PathBuf> }` (serde, `#[serde(default)]`), `default_path()` using `dirs::config_dir()/bill-manager/config.json`, `load_from(path)` (missing or invalid file gives the default and a warning), and `save_to(path)` (create the directory, write a temp file, rename). Verify with unit tests: save/load round-trip, a missing file gives the default, invalid JSON gives the default without panicking, and `save_to` creates missing parent directories.

## 3. Make `BillManagerApp` loadable from a database

- [x] 3.1 Change `BillManagerApp::new(cc)` to `BillManagerApp::load(db: Database, typst: Arc<TypstWorld>) -> Self`, and change the `typst` field to `Arc<TypstWorld>`. Verify `cargo check` passes and the existing `invoice` and `pdf` tests still pass with `cargo test`.

## 4. App shell, start screen and File menu

- [x] 4.1 Add `AppShell` (session `Option<BillManagerApp>`, shared `Arc<TypstWorld>`, config and config path, `error`, last `title`) and implement the startup resolution from design decision 5. Point `main.rs` at it. Verify with `cargo run`: with a remembered valid DB it opens directly, and with no config it shows the start screen and creates no file, even when `./bills.db` exists.
- [x] 4.2 Implement the start screen with Open... and New... buttons and the current error message. Run dialogs via a deferred `FileAction` after rendering. Cancelling leaves the screen unchanged. Verify manually: opening a valid DB shows the tabs, cancelling keeps the start screen, and a text file shows the "could not be opened" error.
- [x] 4.3 Add the shell's menu bar with File > Open... / New... and a dismissible error label while a session is active. A successful switch replaces the session and saves the config. A failure keeps the current session. Verify manually: switching from DB A to DB B shows only B's data and closes an open bill form, an invalid file keeps A open with an error, and cancelling changes nothing.
- [x] 4.4 Implement New... with a `save_file` dialog (default name `bills.db`, starting in the current database's folder). Verify manually: a new file opens empty and is remembered, and an existing path shows the "already exists, use Open" error and leaves the file unchanged.
- [x] 4.5 Set the window title to `Bill Manager - <file name>` or `Bill Manager`, sending `ViewportCommand::Title` only when it changes. Verify manually that the title updates after a switch.
- [x] 4.6 Add File > Close (disabled without a session), which drops the session, shows the start screen, and clears `last_database` in the config. File menu order is New..., Open..., Close. Verify manually: Close shows the start screen, restarting afterwards shows the start screen again, and the next Open dialog starts in the closed file's folder.

## 5. Documentation

- [x] 5.1 Update `README.md` (the Running and Data Storage sections): explain how the database file is chosen and remembered, the config file location, File > Open/New, and an upgrade note: existing users open their old `bills.db` once with Open.... `templates/` stays relative to the working directory. Verify the README no longer says a new empty `bills.db` is created automatically.
- [x] 5.2 Update `CLAUDE.md` (Database Layer and Application Structure): the database path is chosen by the user, `AppShell` owns the session and `TypstWorld`, and there are `open_existing`/`create_new` entry points. Verify that no mention of "created automatically" remains.

## 6. Integration check

- [x] 6.1 End-to-end manual run. Start fresh with no config: create `a.db`, add a client, create `b.db`, restart, and confirm `b.db` reopens. Open `a.db` through File > Open and confirm the client is there. Delete `a.db` while it isn't open, restart, and confirm the start screen names the missing file and the app doesn't crash. Run `cargo test` and confirm everything passes.

## Workflow follow-up

- Archive the change once implemented and reviewed, so `database-file-selection` becomes a main spec.
