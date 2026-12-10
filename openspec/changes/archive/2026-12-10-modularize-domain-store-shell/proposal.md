# Proposal

## Why

`app.rs` mixes the domain types (`Client`, `Bill`, `BillItem`, `ItemTemplate`, `BillStatus`, SCOR reference, IBAN validation) with the per-database application state. As a result, `db.rs` and `invoice.rs` both import the app-state module, which creates the cycles `app <-> db` and `app <-> invoice`. Persistence internals (`schema.rs`, `models.rs`) are visible to the whole crate, and `BillManagerApp` implements `eframe::App` even though only `AppShell` is the real application. Untangling this now gives the planned follow-up change (splitting workspace data from view state) a clean base.

## What Changes

- New `domain` module holding the plain domain types and rules now in `app.rs` and `types.rs` (`Address`). It does not depend on egui, Diesel, Typst or any other crate module.
- New `store` module replacing `db.rs`, `models.rs` and `schema.rs`. Opening/creating files, the per-entity operations and settings each get their own file. The Diesel schema and row models become private to `store`.
- `shell.rs` and `config.rs` move into a `shell` module.
- `BillManagerApp` no longer implements `eframe::App`. It exposes a plain `show` method that `AppShell` calls, so `AppShell` is the only `eframe::App`.
- `app.rs`, `ui.rs` and `invoice.rs` import domain types from `domain` instead of `app`.
- `diesel.toml` points `print_schema` at the new schema location.
- `CLAUDE.md` architecture section updated to the new layout. The outdated statement that bill items are stored as JSON in `bills.items` is corrected: they live in the `bill_items` table.

No user-visible behaviour changes. No **BREAKING** changes (the database format and config file are untouched).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is a pure restructuring. Neither `database-file-selection` nor `typst-pdf-rendering` requirements change, so the change sets `skip_specs: true`.

## Impact

- Code: every module under `src/` except `pdf/` is moved or has changed imports. `pdf/` is unchanged.
- Build config: `diesel.toml`.
- Docs: `CLAUDE.md`.
- No new dependencies. No changes to the database schema or migrations, the config file format, or templates.
- Out of scope (follow-up change): splitting `BillManagerApp` into workspace data and view state, replacing `.expect()` with `Result`, moving the save dialog out of `save_pdf_to_file`, splitting `ui.rs` per tab, and the issue that editing an item template changes past bills.
