# Design

## Context

After `modularize-domain-store-shell`, `src/app.rs` holds `BillManagerApp` and `src/ui.rs` draws it. See proposal.md - Why for the problems. Facts that shape the design:

- The app is single-threaded. `Database` already wraps an r2d2 pool, so `Arc<Mutex<Database>>` only adds `lock().unwrap()` noise.
- `ui.rs` uses 27 distinct `app.*` fields and methods directly, including typing into `app.creditor_address` and calling `save_settings()` on every change.
- `bill_error` is one field shared by the bill list (PDF errors) and the bill form (validation), so messages show up in the wrong place.
- egui is 0.38. The toast crates `egui-notify` 0.24 and `egui-toast` 0.23 require egui ^0.37 and cannot be used.

## Goals / Non-Goals

**Goals:**
- `Workspace` can be built and tested without egui, using a temporary database file.
- One rule for data: database first, then cache. The UI reads only the cache.
- Every failure path ends in a toast or a form message (see `specs/action-feedback/spec.md`).

**Non-Goals:**
- Data-integrity fixes (foreign keys, orphaned bills, template edits changing existing bills, SCOR reference of new bills). Planned as a separate change.
- Running database or PDF work on a background thread.
- Notification actions (an "Open" button), or replacing `xdg-open` after saving.

## Target layout

```
src/workspace/
  mod.rs          Workspace: db, typst, cache, operations (no egui)
  view/
    mod.rs        WorkspaceView { ws, tab, forms, toasts, notifier }
                  show(ui) - called by the shell
    toast.rs      Toasts: list, dedupe, expiry, drawing
    notify.rs     Notifier trait + OsNotifier (notify-rust)
    bills.rs      bill list + bill form
    clients.rs    client list + client form
    templates.rs  item template list + form
    settings.rs   settings form

shell --> workspace::view --> workspace --> store, invoice --> domain
```

`src/app.rs` and `src/ui.rs` are removed. `sanitize_filename` moves to `workspace/mod.rs` (it builds the suggested export filename).

## Decisions

**Workspace API.** Read accessors return slices or references: `clients()`, `bills()`, `item_templates()`, `client(id)`, `creditor_address()`, `default_iban()`, `next_bill_id()`. Every mutating operation returns `Result<_, String>` with a user-readable message ("Could not delete client: ..."):
`add_client`, `update_client`, `delete_client`, the same for bills and item templates, `set_bill_status`, `save_settings(address, iban)`, `generate_pdf(bill_id)`, and `pdf_export(bill_id) -> Result<(Vec<u8>, String /*suggested filename*/), String>`.
Each one writes to the database first and changes the cache only after success. On failure it returns early, so the cache stays unchanged. `next_client_id` and `next_template_id` are dropped, because nothing reads them.

**`Workspace::load(db, typst) -> Result<Workspace, String>`.** Any read failure while loading is an error instead of `unwrap_or_default()`. Missing settings still fall back to the current placeholder creditor address and IBAN (that's not an error). The shell builds the workspace before replacing the session, so a failed load keeps the current database open and shows the error, as `database-file-selection` requires. At startup the start screen is shown with the error.

**Plain `Database`.** `Workspace` owns `Database` directly. No mutex, no explicit `drop(db)`.

**View owns form buffers.** `WorkspaceView` holds the editing copies (`editing_client`, `editing_bill`, `editing_template`) and a settings buffer (creditor address + IBAN copied from the workspace when the view is created). A form is closed only when its save returns `Ok`. On `Err` the buffer is kept and an error toast is pushed. The settings tab edits its buffer and calls `save_settings` on change (behaviour as today). If that fails, the typed text remains in the field, while the workspace keeps the last stored values.

**Validation messages are per form.** `bill_error` is replaced by a `validation: Option<String>` stored next to each form's buffer. It's cleared when the form closes, so it can't appear in the list or in a reopened form.

**Toasts (own module, no dependency).**

```
Toast { kind: Error | Info, text, count: u32, created: Instant }

push_error(text)  if an Error toast with the same text exists: count += 1
                  else append
push_info(text)   append; expires INFO_TTL (4 s) after `created`
prune(now)        drop expired Info toasts
dismiss(index)
show(ctx)         egui::Area anchored RIGHT_BOTTOM, Order::Foreground,
                  one frame per toast, "x" button, "(xN)" when count > 1;
                  if Info toasts exist: ctx.request_repaint_after(time
                  until the next one expires)
```

The logic (`push_*`, `prune`, `dismiss`) takes `now` as a parameter, so it can be unit-tested without egui. Only `show` touches egui. Dedupe compares against Error toasts only, since Info toasts expire anyway.

**Notifications behind a trait.**

```rust
trait Notifier { fn notify(&self, summary: &str, body: &str) -> Result<(), String>; }
struct OsNotifier;   // notify_rust::Notification::new().appname("Bill Manager")
                     //   .summary(..).body(..).show().map(|_| ()).map_err(to_string)
```

`WorkspaceView` holds a `Box<dyn Notifier>`. `success(view, summary, body)` calls the notifier, and on `Err` calls `toasts.push_info(...)`. Tests use a notifier that always fails or records calls. `notify-rust` is used with default features (zbus backend on Linux). The extra `zbus` 6 next to `rfd`'s `zbus` 5 is accepted.

**PDF export flow.** The bills view calls `ws.pdf_export(id)` for bytes and filename, opens the `rfd` save dialog itself, writes the file, then notifies with the path and runs `xdg-open` as today. Cancel does nothing (no toast, no notification). A write error becomes an error toast.

**PDF generation uses the cache.** `generate_pdf` reads the bill and client from the cache, renders, stores via `save_bill_pdf`, then updates `pdf_data` / `pdf_created_at` in the cache. The previous extra `get_bill_by_id` round trip is dropped.

**Multi-statement writes are transactions.** `store::save_bill` (bill row, then delete and re-insert items) and `store::delete_bill` (items, then bill row) run inside `conn.transaction(..)`. Without that, a failure after the first statement would leave a half-written bill in the database while the cache keeps the old state, which would break the "shown data matches the database" requirement. All other store writes are a single statement.

**Tests force write failures through a second connection.** Workspace tests create a database with `Database::create_new` in a temp dir, then open a second `SqliteConnection` to the same file and `DROP TABLE` the table the operation needs. The operation then fails for real, and the test checks that it returned `Err` and the cache is unchanged. This needs no test hooks in `store`.

## Risks / Trade-offs

- [The `notify-rust` D-Bus call blocks the UI thread] -> It's a short local call. If stutter shows up, move sending to a spawned thread behind the same `Notifier` trait, without changing behaviour.
- [No notification service (minimal window managers, CI) means `show()` fails] -> Covered by the in-app fallback, which is required by the spec.
- [macOS unbundled binaries may not show notifications, and `show()` may still return `Ok`] -> Accepted: the main target is Linux. Noted for later packaging.
- [The cache holds all PDF blobs in memory] -> Same as today (already loaded at start). The per-frame reload goes away, which is a net improvement.
- [Large UI diff] -> Port each tab mechanically into its file first, then switch it to the `Workspace` API, and keep the toast/notification work separate in tasks.

## Migration Plan

No data migration. The database, config file and templates are unchanged. Rollback is a git revert.
