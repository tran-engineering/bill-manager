# Bill Manager

A desktop application for managing invoices with Swiss QR bill generation, built with Rust, egui, and Diesel ORM.

## Features

- **Invoice Management**: Create, edit, and track invoices with draft, sent, paid, and overdue statuses
- **Client Database**: Store and manage customer information with billing addresses
- **Swiss QR Bills**: Invoice PDFs include a Swiss QR bill payment part
- **PDF Export**: Invoice PDFs rendered from a customizable Typst template
- **Item Templates**: Reusable line items with unit and unit price
- **IBAN Validation**: Built-in validation for Swiss and international IBANs
- **SCOR References**: ISO 11649 compliant creditor reference generation

## Requirements

- Rust 1.85 or later (the crate uses the 2024 edition)
- The [`payqr-swiss`](https://typst.app/universe/package/payqr-swiss) Typst package in your local package cache (see [Typst Packages](#typst-packages))

SQLite is bundled; no separate installation is needed.

## Installation

```bash
git clone https://github.com/tran-engineering/bill-manager.git
cd bill-manager
cargo build --release
```

The compiled binary is located at `target/release/bill-manager`.

### Typst Packages

Packages are not downloaded automatically. If `payqr-swiss` is missing, generating a PDF fails with an error showing the download URL and target directory. Either install it with the Typst CLI (`typst compile` on any document that imports it), or download it manually:

```bash
mkdir -p ~/.cache/typst/packages/preview/payqr-swiss/0.6.0
curl -L https://packages.typst.org/preview/payqr-swiss-0.6.0.tar.gz \
  | tar -xz -C ~/.cache/typst/packages/preview/payqr-swiss/0.6.0
```

Check `templates/qr_bill.tpl` for the version currently in use.

## Usage

Run the application from the repository root:

```bash
cargo run --release
# or
./target/release/bill-manager
```

The application looks up `bills.db` and `templates/` relative to the **current working directory**, so always start it from the directory that contains `templates/` (see [Data Storage](#data-storage)).

### First Time Setup

1. Open the **Settings** tab
2. Enter your creditor address (name, street, building number, postal code, city, country)
3. Enter your default IBAN
4. Optionally replace `templates/logo.svg` with your own logo

### Creating an Invoice

1. Add your customers in the **Clients** tab and common services/products in the **Item Templates** tab
2. In the **Bills** tab, click **➕ Create Bill**
3. Select a client, set the due date, and add line items from your templates
4. Generate a SCOR reference with **🔄 Generate** (optional)
5. Click **📄 Generate PDF**, then **💾 Save PDF** to export it
6. Update the status (Draft → Sent → Paid/Overdue) as the invoice progresses

## Data Storage

| What | Location |
|------|----------|
| Database | `bills.db` in the current working directory |
| Templates | `templates/` in the current working directory (`qr_bill.tpl`, `logo.svg`) |
| Typst packages | `<cache dir>/typst/packages/`, e.g. `~/.cache/typst/packages/` on Linux, `~/Library/Caches/typst/packages/` on macOS, `%LOCALAPPDATA%\typst\packages\` on Windows |

The database is a single SQLite file holding all clients, bills, item templates, settings, and generated PDFs. It is created automatically on first launch, and database migrations are embedded in the binary and applied on startup.

Because the path is relative, starting the application from a different directory creates a new, empty `bills.db` there. To back up your data, copy `bills.db` while the application is closed.

## Development

```bash
cargo build     # development build
cargo test      # run tests
cargo check     # check for errors without building
```

To create a new database migration, install the Diesel CLI:

```bash
cargo install diesel_cli --no-default-features --features sqlite
diesel migration generate migration_name
```

New migrations are embedded on the next build and run automatically. See [CLAUDE.md](CLAUDE.md) for architecture notes.

## Technologies

- **[egui](https://github.com/emilk/egui)**: Immediate mode GUI framework
- **[Diesel](https://diesel.rs/)**: ORM and query builder for SQLite
- **[Typst](https://typst.app/)**: Document formatting for PDF generation
- **[payqr-swiss](https://typst.app/universe/package/payqr-swiss)**: Swiss QR bill rendering (Typst package)
- **[iso_11649](https://crates.io/crates/iso_11649)**: SCOR reference number generation
- **[iban](https://crates.io/crates/iban)**: IBAN validation

## License

Licensed under the [MIT License](LICENSE).
