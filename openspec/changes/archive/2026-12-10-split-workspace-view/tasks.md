# Tasks

## 1. Workspace (no egui)

- [x] 1.1 Create `src/workspace/mod.rs` with `Workspace` owning a plain `Database`, the shared `Arc<TypstWorld>` and the cache. Add `load(db, typst) -> Result<Workspace, String>` (read failures are errors, missing settings fall back to the current placeholders) and the read accessors from design.md. Move `sanitize_filename` here. Verify with a unit test that loading a fresh `Database::create_new` database succeeds with empty lists and placeholder settings
- [x] 1.2 Add the mutating operations (`add/update/delete` for clients, bills and item templates, `set_bill_status`, `save_settings`), each writing to the database first and changing the cache only on success, returning `Result<_, String>`. Verify with unit tests: each succeeds and updates the cache, and with the table dropped through a second connection, `delete_client` and `set_bill_status` return `Err` and leave the cache unchanged
- [x] 1.3 Add `generate_pdf(bill_id)` (reads bill and client from the cache, stores via `save_bill_pdf`, updates the cached bill) and `pdf_export(bill_id) -> Result<(Vec<u8>, String), String>` (no dialog). Verify with unit tests: `pdf_export` for a bill without PDF returns `Err`, the suggested filename is sanitized, and an `#[ignore]`d test generates a real PDF and finds it in the cache
- [x] 1.4 Run `store::save_bill` and `store::delete_bill` in a transaction. Verify with a workspace test that drops `bill_items`, then `update_bill` and `set_bill_status` return `Err`, and both the cache and the reloaded database still show the old bill (no half-written row)

## 2. Toasts and notifications

- [x] 2.1 Create `src/workspace/view/toast.rs` with `Toasts` (`push_error` with dedupe and counter, `push_info` with 4 s expiry, `prune(now)`, `dismiss`) and `show(ctx)` drawing in the bottom-right corner with `request_repaint_after` while Info toasts exist. Verify with unit tests: identical errors are merged with count, different errors stay separate, errors never expire, info toasts expire after the TTL, dismiss removes
- [x] 2.2 Add `notify-rust` to `Cargo.toml`. Create `src/workspace/view/notify.rs` with the `Notifier` trait, `OsNotifier`, and a `success` helper that falls back to `push_info` when notifying fails. Verify with unit tests using a failing and a recording notifier, and check that `cargo build` succeeds

## 3. WorkspaceView and shell

- [x] 3.1 Create `src/workspace/view/mod.rs` with `WorkspaceView` (workspace, tab, form buffers with per-form `validation`, settings buffer, toasts, notifier) and `show(ui)`. Port the tabs from `ui.rs` into `bills.rs`, `clients.rs`, `templates.rs`, `settings.rs`, reading only from the `Workspace` accessors. Verify `cargo check` passes and `grep -rn 'get_bills' src` finds nothing
- [x] 3.2 Route all results: forms close only on `Ok` and keep their buffer on `Err`; every `Err` becomes `push_error`; validation messages stay in the form and are cleared when it closes; PDF generation and save report success through the notifier; the save dialog lives in `bills.rs`, and cancel shows nothing. Verify `grep -rnE '\.expect\(|\.ok\(\)|println!' src/workspace` finds nothing outside tests
- [x] 3.3 Switch `src/shell/` to hold `WorkspaceView` in `Session`, build it with `Workspace::load` before replacing the session (on `Err`: keep the current session and show the error; at startup: start screen with the error). Remove `src/app.rs` and `src/ui.rs`. Verify `cargo test` passes and `ls src/app.rs src/ui.rs` fails

## 4. Documentation

- [x] 4.1 Update `CLAUDE.md`: replace the `app.rs`/`ui.rs` sections with `workspace/` and `workspace/view/`, rewrite "Data Flow Pattern" (database first, then cache; the UI reads only the cache; operations return `Result`), describe toasts and notifications, remove the mutex-handling section, update the error-handling section. Verify `grep -nE 'get_bills|BillManagerApp|lock\(\)\.unwrap|src/ui.rs|src/app.rs' CLAUDE.md` finds nothing

## 5. Integration check

- [x] 5.1 Run `cargo clippy --all-targets` and `cargo test`. Verify all tests pass and there are no new clippy warnings compared to `main`
- [x] 5.2 Run the app manually: open, create, switch and close databases as before; generate and save a PDF and see an OS notification each time; start the app with `DBUS_SESSION_BUS_ADDRESS=/nonexistent` and see in-app toasts that disappear instead; make the folder containing the open database read-only (`chmod a-w`; SQLite then cannot create its journal), then delete a client and type in a settings field: the app keeps running, the client stays listed, and one error toast with a counter is shown
