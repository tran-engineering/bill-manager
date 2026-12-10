# Tasks

## 1. Domain module

- [x] 1.1 Create `src/domain/` with `address.rs` (moved from `types.rs` via `git mv`), `client.rs`, `item_template.rs`, `bill.rs`, `reference.rs`, `iban.rs` and a `mod.rs` that re-exports them. Move the types and functions out of `app.rs` unchanged. Verify `cargo check` passes and `src/types.rs` no longer exists
- [x] 1.2 Switch `app.rs`, `ui.rs`, `invoice.rs` (including its test module) and `db.rs` to import from `crate::domain`. Verify `grep -rn 'crate::app::{.*\(Bill\|Client\|ItemTemplate\)' src` and `grep -rn 'crate::types' src` find nothing, and `cargo test` passes
- [x] 1.3 Verify `domain` has no crate-internal or GUI/DB deps: `grep -rnE 'crate::|egui|diesel|typst' src/domain` finds only `crate::domain` / `super::` paths

## 2. Store module

- [x] 2.1 `git mv` `db.rs`, `models.rs`, `schema.rs` into `src/store/` (`db.rs` -> `mod.rs`), update `main.rs` and imports from `crate::db` to `crate::store`, and set `diesel.toml` `[print_schema] file = "src/store/schema.rs"`. Verify `cargo test` passes
- [x] 2.2 Split `store/mod.rs` into `open.rs` (open/create, `DbOpenError`, `REQUIRED_TABLES`, the open/create tests), `settings.rs`, `clients.rs`, `bills.rs`, `templates.rs`, each with its own `impl Database` block. Add a module doc in `mod.rs` listing which file owns which entity. Verify `cargo test` runs the same 7 store tests and they pass
- [x] 2.3 Make `models`, `schema` and `DbPool` private to `store` (`pub(super)` where siblings need them). Export only `Database` and `DbOpenError`. Verify `cargo check` passes and `grep -rn 'store::\(models\|schema\)' src --include=*.rs | grep -v '^src/store/'` finds nothing

## 3. Shell module and single eframe::App

- [x] 3.1 `git mv` `shell.rs` -> `src/shell/mod.rs` and `config.rs` -> `src/shell/config.rs`. Update `main.rs` and the shell's imports. Verify `cargo test` passes (including the 5 config tests)
- [x] 3.2 Replace `impl eframe::App for BillManagerApp` in `ui.rs` with `impl BillManagerApp { pub fn show(&mut self, ui: &mut egui::Ui) }` and call it from `AppShell`. Verify `grep -rn 'impl eframe::App' src` finds only `src/shell/mod.rs`

## 4. Documentation

- [x] 4.1 Update `CLAUDE.md`: architecture section (domain/store/shell/app/ui/invoice/pdf layout and dependency direction, `schema.rs` path, `store` as the only Diesel user) and replace the "items stored as JSON" statements with the `bill_items` table. Verify `grep -n 'JSON\|src/db.rs\|src/shell.rs\|src/config.rs' CLAUDE.md` finds no stale references

## 5. Integration check

- [x] 5.1 Run `cargo clippy --all-targets` and `cargo test`. Verify no new warnings compared to `main` and all tests pass
- [x] 5.2 Run the app manually: it reopens the remembered database, File > New creates a database, File > Open switches, File > Close shows the start screen, a bill PDF can be generated and saved. Verify the behaviour matches `main`
