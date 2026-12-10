# Proposal

## Why

`src/pdf.rs` mixes three concerns: invoice templating, a private `TypstWorld` that is bound to one source document, and PDF export. Because the world owns its source, a new world is built for every PDF, which rescans every system font each time. The module also writes a `typst-debug.typ` file to the working directory as a side effect and hardcodes `today()` to 2024-01-01. We want a reusable compiler: create it once, then turn any Typst source (bytes) into PDF bytes.

## What Changes

- Add a standalone Typst-to-PDF module (`src/pdf/world.rs`) with a public `TypstWorld` type:
  - `TypstWorld::new(root_dir)` loads fonts and sets up the package cache once.
  - `TypstWorld::compile_pdf(&self, source: &[u8]) -> Result<Vec<u8>, TypstError>` compiles Typst source bytes to PDF bytes. It can be called any number of times on one instance.
- The source document is no longer stored in the world. Each call wraps the shared world in a short-lived per-compile view that holds the main source.
- Compile errors come back as a typed `TypstError` (invalid UTF-8, compile diagnostics with messages, PDF export failure) instead of a `{:?}`-formatted `String`.
- Move invoice templating (`create_typst_invoice`, `generate_bill_pdf`) out of the PDF module into `src/invoice.rs`. The `pdf` module only compiles Typst source and knows nothing about bills. `generate_bill_pdf` takes a `&TypstWorld` and delegates compilation to it.
- `BillManagerApp` holds one `TypstWorld`, created at startup, and reuses it for every PDF.
- Remove the unconditional `typst-debug.typ` write.
- `today()` returns the actual local date instead of the hardcoded 2024-01-01.

## Capabilities

### New Capabilities
- `typst-pdf-rendering`: compiling Typst source bytes to PDF bytes with a reusable world (fonts, packages, local file resolution, error reporting).

### Modified Capabilities
<!-- None: no existing specs in openspec/specs/. -->

## Impact

- **Code**: `src/pdf.rs` becomes the `src/pdf/` module (`mod.rs`, `world.rs`), and invoice templating moves to `src/invoice.rs`. `src/app.rs` gets a new field on `BillManagerApp`, its construction changes, and `generate_pdf` changes.
- **Behavior**: Invoice PDFs keep the same content, except that the document date now reflects the real current date where the template uses `datetime.today()`. The working directory no longer gets a `typst-debug.typ` file.
- **Dependencies**: No new crates. This uses the existing `typst`, `typst-pdf`, `typst-kit`, `chrono` and `dirs`.
- **Out of scope**: Downloading packages automatically. A missing package still produces the existing manual-download error.
