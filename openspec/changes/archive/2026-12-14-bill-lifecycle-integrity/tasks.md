# Tasks

## 1. Domain rules

- [x] 1.1 Add `BillStatus::Cancelled`, `Bill::is_locked()`, `BillStatus::can_change_to` and `BillStatus::next_choices` as in design.md, and map `"Cancelled"` in `store` and `Display`. Verify with unit tests covering every allowed change and that nothing reaches Draft or leaves Cancelled
- [x] 1.2 Change `BillItem.item_template_id` to `Option<u64>` (update `to_bill_item`, `store`, `workspace` and the bill form) and add `Bill::without_blank_items()` (drops items with empty `item_type`). Verify `cargo test` passes, plus a unit test that an item with `None` template but a type is kept and a blank one dropped
- [x] 1.3 Add `Bill::duplicate(&self, today)`. Verify with a unit test of the spec example (2026-11-01 / 2026-12-01 duplicated on 2026-12-11 gives due 2027-01-10, id 0, empty reference, Draft, no PDF, same items, IBAN and notes)

## 2. Store and migration

- [x] 2.1 Add migration `20261211000000_bill_items_values` (`up.sql` / `down.sql` from design.md) and update `schema.rs` and `models.rs`. Read items without the template join. Verify with a test that builds a database with only the previous migrations, inserts old-format rows (item of a template in use, item of a deleted template, item of a deleted bill), opens it with `Database::open_existing`, and checks the copied values, the "(deleted template)" item and the dropped garbage row, plus unchanged bill status and reference
- [x] 2.2 Run migrations on a plain connection, then build the pool with a `CustomizeConnection` that enables `PRAGMA foreign_keys`. Verify with tests: inserting a bill for a non-existent client fails and leaves the database unchanged; deleting a template sets its items' link to NULL; changing the status of a bill whose client was deleted (inserted before foreign keys were enabled) still succeeds (pause and report if it doesn't, see design.md Risks)
- [x] 2.3 Split `save_bill` into `insert_bill` (assigns the reference from the real id in the same transaction, returns id and reference) and `update_bill` (never writes the reference); add `set_bill_status` (writes only the status column), and `mark_sent` (PDF + status only if still Draft); the client's bill count comes from the workspace cache (see design.md). Verify with tests: two inserted bills get different references derived from their ids; `update_bill` keeps the reference; `mark_sent` on a non-Draft bill fails without changes; `set_bill_status` changes only the status

## 3. Workspace

- [x] 3.1 Enforce the lifecycle in `Workspace`: `update_bill`, `delete_bill` and `generate_pdf` refuse locked bills; `set_bill_status` checks `can_change_to` and rejects Sent; add `send_bill` (render, `mark_sent`, update the cache; on error the cache stays Draft). Remove `next_bill_id()`. Verify with workspace tests for each refusal, a status change sequence Sent -> Paid -> Overdue -> Cancelled, and `send_bill` failing on a dropped `bills` table with the cached bill still Draft
- [x] 3.2 `add_bill` stores `without_blank_items()` and caches the assigned id and reference; `delete_client` refuses clients with bills ("<name> still has N bills"); `delete_item_template` clears the link on cached items. Verify with workspace tests for each, including that editing and deleting a template leaves cached and reloaded bills unchanged

## 4. View

- [x] 4.1 Bills list: offer actions per status as in the design.md table, status dropdown from `next_choices()` (Sent calls `send_bill`), "Locked" label, Cancelled shown weak/strikethrough, Duplicate opens the form with `bill.duplicate(today)`. Verify `cargo check` passes and `grep -n 'next_bill_id\|BillStatus::Draft, "Draft"' src/workspace/view/bills.rs` finds nothing
- [x] 4.2 Bill form: remove the status dropdown and the Generate button, and show the reference read-only ("assigned when saved" for new bills). Verify `grep -n 'generate_scor_reference\|status_select' src/workspace/view` finds nothing

## 5. Documentation

- [x] 5.1 Update `CLAUDE.md` (bill items store their own values, lifecycle and lock rules with where they live, foreign keys and the migration connection, references assigned on insert) and add a note to `README.md` to back up the database file before the first open with this version. Verify `grep -n 'joined from .item_templates.\|editing a template changes' CLAUDE.md` finds nothing

## 6. Integration check

- [x] 6.1 Run `cargo clippy --all-targets` and `cargo test` (including `-- --ignored`). Verify all tests pass and there are no new clippy warnings compared to `main`
- [x] 6.2 Manually, on a **copy** of a real database from the current version: open it and check that existing bills show the same items, totals, statuses and references; edit a template's price and confirm old bills don't change; send a draft (PDF generated, bill locked, only Paid/Overdue/Cancelled offered); cancel a bill; duplicate a bill and save it (new reference) and duplicate another and cancel the form (nothing stored); try to delete a client that has bills (error toast)
