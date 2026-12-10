# Proposal

## Why

The app always opens `bills.db` in the current working directory. Where your data lives therefore depends on where the app was launched from. You can't keep separate files (for example, one per business or per year), and you can't store the file in a synced folder. You should be able to choose the database file, and the app should remember that choice between runs.

## What Changes

- On startup, the app reopens the database file it used last, if that file still exists and is valid.
- If there is no remembered file, or it can't be opened, the app shows a start screen with **Open...** and **New...** buttons. If the remembered file failed to open, the screen also shows the reason.
- A **File** menu in the main window offers **New...** and **Open...** for switching to another database while the app runs, and **Close** for returning to the start screen. Close also forgets the remembered database, so the next start shows the start screen.
- **Open...** accepts only existing SQLite files that already contain the bill manager's tables. Pending migrations then run on them as they do today. Unrelated SQLite files are never migrated.
- **New...** creates a new, empty database at a path you choose and applies all migrations. It refuses a path that already exists.
- The path of the last successfully opened database is stored in a small per-user config file outside the database.
- The window title shows the name of the open database file.
- If no file is remembered, the app always shows the start screen. It no longer looks for or creates `bills.db` in the working directory. Existing users open their current `bills.db` once with **Open...**, and from then on it is remembered.
- Opening a database file that is missing or invalid no longer crashes the app. The error is shown on the start screen.

## Capabilities

### New Capabilities
- `database-file-selection`: choosing, creating, switching and remembering the SQLite database file the app works on, including validating a file before opening it and handling failures without crashing.

### Modified Capabilities
<!-- none: typst-pdf-rendering is unaffected; the Typst root stays `templates/` relative to the working directory -->

## Impact

- `src/main.rs`: launches a new top-level shell instead of `BillManagerApp` directly.
- `src/app.rs`: `BillManagerApp::new` becomes a constructor that takes a database path and a shared `TypstWorld` and returns an error instead of panicking. The rest of `BillManagerApp` and all DB-backed methods stay as they are.
- `src/db.rs`: adds a check that a file is a bill manager database, and separate entry points for opening an existing database and creating a new one.
- New module for the shell (start screen, File menu, switching databases) and for loading and saving the config file.
- `src/ui.rs`: the top panel makes room for the File menu. The tab rendering is unchanged.
- Dependencies: none new. Uses `dirs`, `rfd` and `serde_json`, which are already in the project.
- Out of scope: the `templates/` directory stays relative to the working directory. A recent-files list is also out of scope.
