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

The application looks up `templates/` relative to the **current working directory**, so always start it from the directory that contains `templates/` (see [Data Storage](#data-storage)).

### Choosing a Database

All data lives in one SQLite database file, and you choose which one the app works on:

- On the first start, the app shows a start screen. Choose **Create new database...** to start fresh, or **Open existing database...** to use a file you already have.
- The app remembers the last database it opened and reopens it automatically on the next start. If that file has been moved or deleted, it shows the start screen again and explains why.
- Use **File → New...** or **File → Open...** at any time to switch to another database, for example one per business or per year. The window title shows which file is open. **File → Close** returns to the start screen, and the closed file is not reopened on the next start.
- **Open...** only accepts bill manager databases. Other files are rejected and left unchanged. **New...** never overwrites an existing file.

**Back up your database before upgrading:** opening a database with a new version upgrades it in place, and older versions cannot read it correctly afterwards. Copy the database file before you open it with this version for the first time.

**Upgrading from an earlier version:** the app no longer opens `bills.db` from the working directory by itself. On the first start after upgrading, choose **Open existing database...** and select your existing `bills.db`. From then on it is remembered.

### First Time Setup

1. Create or open a database (see above)
2. Open the **Settings** tab
3. Enter your creditor address (name, street, building number, postal code, city, country)
4. Enter your default IBAN
5. Optionally replace `templates/logo.svg` with your own logo

### Creating an Invoice

1. Add your customers in the **Clients** tab and common services/products in the **Item Templates** tab
2. In the **Bills** tab, click **➕ Create Bill**
3. Select a client, set the due date, and add line items from your templates
4. Save the bill. It is stored as **Draft** and gets its SCOR reference automatically
5. While it is a Draft you can edit it and preview it with **📄 Generate PDF**
6. Set the status to **Sent** to issue it: the final PDF is generated and the bill is locked. Use **💾 Save PDF** to export it
7. Afterwards switch between Sent, Paid and Overdue, or set it to **Cancelled** (final). Locked bills cannot be edited or deleted; use **📋 Duplicate** to start a new bill from any existing one

## Data Storage

| What | Location |
|------|----------|
| Database | Any file you choose (see [Choosing a Database](#choosing-a-database)) |
| Last opened database | `<config dir>/bill-manager/config.json`, e.g. `~/.config/bill-manager/config.json` on Linux, `~/Library/Application Support/bill-manager/config.json` on macOS, `%APPDATA%\bill-manager\config.json` on Windows |
| Templates | `templates/` in the current working directory (`qr_bill.tpl`, `logo.svg`) |
| Typst packages | `<cache dir>/typst/packages/`, e.g. `~/.cache/typst/packages/` on Linux, `~/Library/Caches/typst/packages/` on macOS, `%LOCALAPPDATA%\typst\packages\` on Windows |

A database is a single SQLite file holding all clients, bills, item templates, settings, and generated PDFs. It is only created when you choose **New...**. Database migrations are embedded in the binary and applied whenever a database is opened, so files from older versions are upgraded automatically.

To back up your data, copy the database file while the application is closed.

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
