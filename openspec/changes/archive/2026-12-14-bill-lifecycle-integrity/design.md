# Design

## Context

See proposal.md - Why. Current state that shapes the approach:

- `bill_items` has `bill_id`, `item_template_id NOT NULL`, `quantity`, `note`. `store::get_all_bills` loads items with `inner_join(item_templates)`, so items of deleted templates are silently dropped.
- Foreign keys are declared in the migrations but never enforced: no `PRAGMA foreign_keys = ON`.
- `store::open::connect_and_migrate` builds the r2d2 pool, then runs migrations on a pooled connection. Diesel runs each migration in a transaction, and SQLite ignores `PRAGMA foreign_keys` inside a transaction.
- `BillItem.item_template_id` is a `u64` where `0` means "none". `Workspace::as_stored` drops items with `0`, mirroring `store::save_bill`.
- The bill form has a status dropdown and an editable reference with a Generate button. New bills get a reference computed from `next_bill_id()` and client `0`.
- Feedback for actions is defined by `action-feedback`: every failed operation becomes an error toast.

## Goals / Non-Goals

**Goals:**
- Bill content is stored with the bill. Templates and clients only pre-fill.
- Status rules live in `domain`, are enforced in `Workspace` (so they hold even if the view is wrong), and are reflected by the view (actions not offered).
- The schema migration is lossless for everything that still exists and is tested against a database in the old format.

**Non-Goals:**
- Copying client or creditor addresses onto bills. The stored PDF of a locked bill is the document.
- Automatic Overdue, client archiving, credit notes, payment matching.

## Decisions

### Domain

- `BillStatus` gains `Cancelled`. `Bill::is_locked()` is `status != Draft`.
- `BillStatus::can_change_to(self, next) -> bool` encodes the allowed changes: `Draft -> Sent`; any change between `Sent`, `Paid` and `Overdue`; `{Sent, Paid, Overdue} -> Cancelled`. Nothing leaves `Cancelled`, and nothing goes to `Draft`. `BillStatus::next_choices(self) -> Vec<BillStatus>` lists the targets for the view.
- `BillItem.item_template_id` becomes `Option<u64>`. Templates pre-fill through `ItemTemplate::to_bill_item()` (`Some(id)` + copied values), as today.
- `Bill::duplicate(&self, today) -> Bill` builds the pre-filled new draft: `id = 0`, empty reference, status Draft, no PDF, `date = today`, `due_date = today + (due_date - date)`, items cloned. It is a pure function, so it's unit-testable.
- A blank item is one with an empty `item_type`. `Bill::without_blank_items()` replaces the `item_template_id != 0` filter.

### Store

- **Migration `20261211000000_bill_items_values`** (in `up.sql`; `down.sql` reverses the shape and loses the copied values, which is acceptable):

  ```sql
  CREATE TABLE bill_items_new (
      id INTEGER PRIMARY KEY NOT NULL,
      bill_id INTEGER NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
      item_template_id INTEGER REFERENCES item_templates(id) ON DELETE SET NULL,
      item_type TEXT NOT NULL,
      unit_price REAL NOT NULL,
      unit TEXT NOT NULL,
      quantity REAL NOT NULL DEFAULT 1.0,
      note TEXT NOT NULL DEFAULT ''
  );
  INSERT INTO bill_items_new (id, bill_id, item_template_id, item_type, unit_price, unit, quantity, note)
  SELECT i.id, i.bill_id, t.id,
         COALESCE(t.item_type, '(deleted template)'), COALESCE(t.unit_price, 0.0), COALESCE(t.unit, ''),
         i.quantity, i.note
  FROM bill_items i
  LEFT JOIN item_templates t ON t.id = i.item_template_id
  WHERE i.bill_id IN (SELECT id FROM bills);   -- items of already deleted bills are unreachable garbage
  DROP TABLE bill_items;
  ALTER TABLE bill_items_new RENAME TO bill_items;
  ```

  `t.id` (not `i.item_template_id`) makes the link `NULL` for deleted templates. `schema.rs` and `models.rs` are regenerated or updated accordingly.
- **Foreign keys on every connection.** A `CustomizeConnection` (`ForeignKeys`) runs `PRAGMA foreign_keys = ON` in `on_acquire`. Migrations must not run with it, so `connect_and_migrate` first runs `run_pending_migrations` on a plain `SqliteConnection::establish` (foreign keys off), drops it, then builds the pool with `.connection_customizer(Box::new(ForeignKeys))`. `open_existing` keeps its table check before either step.
- **Items are read without a join**: `BillItemDb` carries the copied columns and converts directly. `save_bill` writes them.
- **Reference on insert.** `Database::insert_bill(&Bill) -> Result<(u64, String)>` inserts with an empty reference, computes `Bill::generate_scor_reference(id, client_id, date.year())` and updates the row, all inside one transaction, and returns id and reference. `update_bill(&Bill)` never writes the reference column. (`save_bill` is split into these two.)
- **Status changes write only the status.** `Database::set_bill_status(id, status)` updates just the `status` column. SQLite re-checks a foreign key whenever its column appears in an `UPDATE`, even with an unchanged value, so a full-row update fails for old bills whose client was deleted (verified during implementation). Writing only `status` keeps such bills changeable.
- **Send in one transaction.** `Database::mark_sent(id, pdf, created_at)` stores the PDF and sets status `Sent` in one `UPDATE ... WHERE id = ? AND status = 'Draft'`. Zero rows changed means an error, which guards against a stale cache.
- **Status strings**: `"Cancelled"` is added to the status mapping. Unknown strings keep falling back as today.
- **Client deletion check.** No store method: the workspace counts the client's bills in its cache (which matches the database). The foreign key (default `NO ACTION`) blocks it at database level as a backstop.

### Workspace

- `update_bill`, `delete_bill` and `generate_pdf` return `Err("Bill #n is locked ...")` for locked bills. `delete_bill` also refuses locked bills.
- `set_bill_status(id, next)` checks `can_change_to`. `next == Sent` is rejected there, and the view calls `send_bill` instead.
- `send_bill(id)`: render the PDF from the cache (as `generate_pdf` does), then `db.mark_sent`, then update the cache (PDF, timestamp, status). On any error the cache stays Draft.
- `add_bill` stores `bill.without_blank_items()`, gets `(id, reference)` from `insert_bill`, and caches the bill with both.
- `delete_client(id)` counts the client's bills from the cache first and returns `Err("Muster AG still has 3 bills")` without touching the database. The database foreign key is the backstop.
- `delete_item_template` needs no special handling. `ON DELETE SET NULL` clears the links, and the workspace sets `item_template_id = None` on cached items with that id so the cache matches.
- `next_bill_id()` is removed, since references are no longer previewed.

### View (`bills.rs`)

| Status    | Edit | Delete | Generate/Regenerate PDF | Save PDF | Duplicate | Status choices        |
|-----------|------|--------|-------------------------|----------|-----------|-----------------------|
| Draft     | yes  | yes    | yes                     | if PDF   | yes       | Sent (calls `send_bill`) |
| Sent/Paid/Overdue | -  | -  | -                    | yes      | yes       | the other two + Cancelled |
| Cancelled | -    | -      | -                       | yes      | yes       | none (label only)     |

- The status dropdown lists `next_choices()`. Locked bills show a "Locked" label. Cancelled bills are shown with a weak/strikethrough style.
- Bill form: the status dropdown and the Generate button are removed. The reference is a read-only label ("assigned when saved" for new bills).
- Duplicate opens `bill_form = Some(Form::new(bill.duplicate(today)))`. Nothing is stored until Save.
- Clients view: no change in layout. The delete error comes from the workspace as an error toast.

## Risks / Trade-offs

- [The migration runs on real user data and cannot be undone by the app] -> It is tested against a database built with the *previous* migrations and filled with old-format rows (template in use, deleted template, item of deleted bill), checking the copied values. `DbOpenError` already reports migration failures, and the transaction rolls the migration back on error.
- [Bills whose client was deleted in the past violate the enforced foreign key] -> Verified: SQLite re-checks the foreign key on every `UPDATE` that names `client_id`, even with the same value, but not on updates that leave it out. Status changes and `mark_sent` therefore write only their own columns, and a test covers it. Editing a Draft orphan requires choosing an existing client (the bill form already validates this), which makes the full-row update valid. No data is changed by the migration.
- [Generating the PDF on Send is slow on the UI thread (~1 s)] -> Same as "Generate PDF" today, so it's acceptable. Background rendering stays out of scope.
- [Older app versions opening an upgraded database would misread items] -> Accepted. It's a single-user desktop app and is noted in the proposal.
- [Removing the status from the form changes a familiar workflow] -> Status changes stay one click away in the list.

## Migration Plan

The schema migration runs automatically the first time each database is opened with the new version (existing `database-file-selection` behaviour). Recommend a backup copy of the database file before the first open (mentioned in the release notes / README). Rollback: restore that copy. `down.sql` restores the old shape but loses copied values that no template has.
