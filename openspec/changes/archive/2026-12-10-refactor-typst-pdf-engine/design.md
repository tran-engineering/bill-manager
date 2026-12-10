# Design

## Context

Today, `src/pdf.rs` defines a private `TypstWorld` that owns a single `Source`. `World::main()` must return one fixed `FileId`, and `World::source()` returns that stored source, so the world was built around one document. `TypstWorld::new` also calls `fonts::system()`, which scans every installed font. Because `generate_bill_pdf` creates a new world on every call, it pays that scan each time.

`typst::compile` takes `&dyn World`, and `World` requires `Send + Sync`. The invoice template (`templates/qr_bill.tpl`) imports `@preview/payqr-swiss:0.4.0`, uses the font `Roboto` (a system font, with the embedded fonts as fallback), and loads `logo.svg` relative to `templates/`. It does not call `datetime.today()`, so the `today()` fix does not change current invoice output.

## Goals / Non-Goals

**Goals:**
- A `TypstWorld` that is built once and reused for many compilations, with the API `&[u8] -> Result<Vec<u8>, TypstError>`.
- No dependency from the compiler module on bill or client types, so it can be tested on its own.
- Caller-visible behavior of invoice generation stays the same, apart from removing the debug file.

**Non-Goals:**
- Downloading packages automatically (typst-kit's downloader would add network and TLS dependencies).
- Caching compiled output, or using Typst's incremental `comemo` cache between documents beyond what Typst does by default.
- Changing the invoice template or the placeholder substitution.
- Compiling on a background thread. The UI still calls it synchronously.

## Decisions

### 1. Split into a shared world and a per-compile view

`TypstWorld` (public) holds the long-lived state: the `FontStore`, the package cache path, the root directory, and the fixed `main` `FileId`. It does **not** implement `World` itself. `compile_pdf(&self, source: &[u8])` builds a private `CompileWorld<'a> { shared: &'a TypstWorld, source: Source }` that implements `World`. It forwards `book`, `font`, `file` and package resolution to `shared`, and serves `source` for `main`.

*Alternatives considered:*
- Store the source as `Mutex<Source>` inside one `World`. That needs `&self` mutation, serializes concurrent callers, and lets state from one compilation leak into the next if a reset is missed.
- Keep rebuilding the world on every call and only cache fonts in a `static`. This fixes the performance problem but not the API the user asked for, and global state is harder to test.

The per-compile view is cheap to build (one `Source::new`), so `&self` stays immutable and the type is `Sync`.

### 2. Module layout: `src/pdf/` compiles, `src/invoice.rs` templates

- `src/pdf/mod.rs`: re-exports `TypstWorld` and `TypstError`. The module only compiles Typst source to PDF.
- `src/pdf/world.rs`: `TypstWorld`, `CompileWorld`, package resolution and `TypstError`. Has no imports from `crate::app` or other domain types.
- `src/invoice.rs` (top-level, outside `pdf`): `create_typst_invoice` (unchanged logic) and `generate_bill_pdf(world: &TypstWorld, bill, client, creditor) -> Result<Vec<u8>, String>`. It depends on `pdf`; `pdf` never depends on it.

The module is not named `typst`, because `crate::typst` would conflict with the `typst` crate in paths.

### 3. Constructor signature

`TypstWorld::new(root: impl Into<PathBuf>) -> Self` loads system fonts plus embedded fonts and resolves the package cache from `dirs::cache_dir()/typst/packages`, as today. For tests, `TypstWorld::with_options(root, package_cache, include_system_fonts: bool)` (or a small builder) lets a test point at a temporary package directory and skip the system font scan. Construction cannot fail. A missing root or cache directory only shows up as a file error at compile time.

### 4. Error type

```rust
pub enum TypstError {
    InvalidUtf8(std::str::Utf8Error),
    Compile(Vec<String>),   // formatted error diagnostics (message + hints)
    Export(Vec<String>),    // typst_pdf diagnostics
}
```

It implements `Display` and `std::error::Error`. Diagnostics are formatted from `SourceDiagnostic::message` plus any `hints`; warnings are dropped. `generate_bill_pdf` converts it with `.map_err(|e| format!("PDF generation failed: {e}"))`, following the project rule that UI-facing errors are `String`. No `thiserror` dependency; implementing `Display` by hand is short.

### 5. `today()`

Use `chrono::Local::now()`, apply the `offset` parameter when it is given (UTC plus offset hours), and build the value with `Datetime::from_ymd`. `chrono` is already a dependency.

### 6. Ownership in the app

`BillManagerApp` gets `typst: TypstWorld`, built in `BillManagerApp::new` with root `templates`. Startup now does the font scan once. `generate_pdf` passes `&self.typst`. `BillManagerApp` has no derives, so `TypstWorld` does not need `Clone` or `Default`.

## Risks / Trade-offs

- [The font scan moves to app startup and makes launch slower] → It happened on every PDF before. It now runs once. If startup is noticeably slow, the world can be built lazily with `OnceCell` on first PDF.
- [Fonts and packages loaded once go stale while the app runs (for example a package added to the cache later)] → Packages are read from disk on each access, so only fonts are frozen. Restarting picks up new fonts. This is acceptable for a desktop app.
- [Tests that compile the real invoice need `@preview/payqr-swiss` in the cache] → Unit tests for the world use only built-in features and a temporary root. A real-invoice test is marked `#[ignore]` unless the package is present.
- [Removing the debug file removes a troubleshooting aid] → If it is still wanted, it can be brought back behind an env var (`BILL_MANAGER_TYPST_DEBUG`), outside this change.

## Migration Plan

This is an internal refactor with no schema or data migration. Rolling back means reverting the commit.
