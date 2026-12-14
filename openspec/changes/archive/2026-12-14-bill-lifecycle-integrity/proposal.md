# Proposal

## Why

A bill is not self-contained. Its items' type, unit price and unit are joined live from item templates, and PDFs are regenerated from live client and creditor addresses. Editing a template therefore changes every past bill, and deleting one makes items vanish from them. Foreign keys are not enforced, so deleting a client leaves bills pointing at nothing. References of new bills are computed from a guessed id and client 0. Issued invoices can change silently, which is not acceptable for documents that were sent to customers.

## What Changes

- **Items keep their own values.** Each bill item stores its item type, unit price and unit. A template only pre-fills an item; the item keeps an optional link to it. Editing or deleting a template no longer affects existing bills.
- **Bill lifecycle with a lock.**
  - Draft bills can be edited and deleted freely.
  - Changing a bill to Sent generates its PDF one last time and locks it. If generating fails, the bill stays Draft.
  - Locked bills (Sent, Paid, Overdue, Cancelled) cannot be edited, regenerated or deleted.
  - Sent, Paid and Overdue can change into each other. Any of them can be Cancelled. Cancelled is terminal, and nothing returns to Draft.
  - **BREAKING (behaviour):** the status can no longer be changed in the bill form, and locked bills cannot be edited or deleted anymore.
- **New status `Cancelled`** to void an issued invoice while keeping it and its PDF.
- **Duplicate** action for any bill: opens a new Draft pre-filled with client, items, IBAN, notes, today's date and the same payment term. Nothing is stored until it's saved.
- **References are assigned automatically** on first save, from the bill's real id, client and year, in the same transaction as the insert. The reference is read-only and the Generate button is removed. Existing bills keep their references.
- **Deleting a client who has bills is blocked** with an error toast. Templates can always be deleted.
- **Foreign keys are enforced** on every database connection.
- **Database migration**: `bill_items` is rebuilt with item type, unit price and unit copied from the templates, and a nullable template link (`ON DELETE SET NULL`). Items whose template was already deleted are kept as "(deleted template)" at 0.00.

## Capabilities

### New Capabilities

- `bill-lifecycle`: bill statuses and allowed changes, the lock on issued bills, generating the PDF when sending, cancelling, duplicating, automatic read-only references, and when bills can be deleted.
- `bill-data-integrity`: bills keep their content when templates or clients change, blocked deletion of clients that have bills, enforced references between records, and migrating existing databases without losing data.

### Modified Capabilities

None. `action-feedback` already covers how blocked or failed actions are reported (error toasts), and `database-file-selection` already requires pending migrations to be applied on open.

## Impact

- Code: `domain` (`BillStatus::Cancelled`, lock and transition rules, optional template link on `BillItem`), `store` (new migration, foreign-key connection hook, item reads without template join, reference assignment on insert, send/cancel writes), `workspace` (lock checks, `send_bill`, duplicate, delete rules), `workspace/view/bills.rs` and `clients.rs` (buttons per status, read-only reference, no status in the form).
- Database: one new migration rebuilding `bill_items`. Existing databases are upgraded on open. The change is not backwards compatible with older app versions (they would read items without the copied values).
- Docs: `CLAUDE.md` (data model, lifecycle, foreign keys).
- No new dependencies.
- Out of scope: setting Overdue automatically after the due date, archiving clients, credit notes, matching incoming QR payments, editing a bill's reference by hand.
