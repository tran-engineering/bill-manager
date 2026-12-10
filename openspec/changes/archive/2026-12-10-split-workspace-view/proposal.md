# Proposal

## Why

`BillManagerApp` mixes the data of the open database with view state (tab, forms, error text), so its logic can only be exercised through egui. Failures are handled inconsistently. Database writes `.expect()` and crash the app, a status change drops its error with `.ok()`, and a failed initial load shows an empty workspace without a message. In addition, the bills tab re-reads every bill, stored PDFs included, from SQLite on every frame, while an in-memory bill cache is maintained but never read.

## What Changes

- Split `BillManagerApp` into `Workspace` (open database, cache, operations; no egui) and `WorkspaceView` (tab, form state, toasts; drawn by the shell). `ui.rs` is split into one file per tab.
- The in-memory cache becomes the single source of truth for what the window shows: writes go to the database first, then to the cache, and the UI reads only from the cache. `get_bills()` and the per-frame database read are removed.
- All workspace operations return `Result` instead of panicking or discarding errors. Loading a database's data can fail, and is then handled like any failed open: the current database stays open and the error is shown.
- New user feedback for actions:
  - Failed actions show an in-app error toast that stays until dismissed. Identical messages are merged into one toast with a repeat counter.
  - Generating and saving a PDF report success as an OS notification (new dependency `notify-rust`). If the notification cannot be sent, an in-app toast that disappears on its own is shown instead.
  - A failed save keeps the form open with the entered values. Form validation messages stay inside the form.
- `Arc<Mutex<Database>>` becomes a plain `Database`, since the app is single-threaded and the connection pool already lives inside `Database`.
- The native save dialog for PDF export moves from the workspace into the view.
- `CLAUDE.md`'s data-flow section is rewritten for the new read/write rule.

## Capabilities

### New Capabilities

- `action-feedback`: how the application reports the outcome of user actions: error toasts, success notifications with in-app fallback, keeping shown data and form input consistent when an action fails.

### Modified Capabilities

None. `database-file-selection` already requires that a failed switch keeps the current database open and shows the error. This change makes data-loading failures follow that requirement too, without changing its text.

## Impact

- Code: `src/app.rs` and `src/ui.rs` are replaced by `src/workspace/` (with `view/`). `src/shell/` holds a `WorkspaceView` instead of `BillManagerApp`. In `store`, `save_bill` and `delete_bill` now run in a transaction, so a failed write leaves the database unchanged. Otherwise `store`, `domain`, `invoice` and `pdf` are unchanged.
- Dependencies: adds `notify-rust` (on Linux via D-Bus; it pulls in `zbus` 6 next to the `zbus` 5 already used by `rfd`).
- Docs: `CLAUDE.md` architecture and data-flow sections.
- No database schema, migration, config file or template changes.
- Out of scope (separate data-integrity change): SQLite foreign keys being off, bills orphaned by deleting a client, template edits and deletes changing existing bills, and the SCOR reference of a new bill being based on a guessed id and client 0. Also out of scope: an "Open" action on the PDF notification, and replacing the Linux-only `xdg-open` after saving.
