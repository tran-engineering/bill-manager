# Tasks

## 1. Module restructure

- [x] 1.1 Move `src/pdf.rs` to `src/pdf/mod.rs` unchanged, then move the Typst `World` code into `src/pdf/world.rs` and the invoice templating (`create_typst_invoice`, `generate_bill_pdf`) into the top-level `src/invoice.rs`, so `pdf` only compiles Typst source, with `mod.rs` re-exporting the public items; verify with `cargo check`, which must pass with no behavior change yet

## 2. Reusable TypstWorld

- [x] 2.1 Add `TypstError` (`InvalidUtf8`, `Compile(Vec<String>)`, `Export(Vec<String>)`) to `world.rs` with `Display` and `std::error::Error` implementations; verify with a unit test asserting that `Display` output includes the diagnostic messages
- [x] 2.2 Change `TypstWorld` into shared state (fonts, package cache, root dir, main `FileId`) with no `Source` field, and add `new(root)` plus a test-oriented constructor that takes the package cache path and a system-fonts toggle; verify that `cargo check` passes and a test asserting `TypstWorld: Send + Sync` compiles
- [x] 2.3 Add a private `CompileWorld<'a>` that implements `World` by delegating to `&TypstWorld` and serving the per-call `Source` for `main`; move package resolution and local file reading behind it unchanged; verify with `cargo check`
- [x] 2.4 Implement `TypstWorld::compile_pdf(&self, source: &[u8]) -> Result<Vec<u8>, TypstError>` (UTF-8 check, then `typst::compile`, then `typst_pdf::pdf`, keeping only formatted error diagnostics); verify with unit tests for: valid source gives output starting with `%PDF-`, empty source gives a PDF, invalid UTF-8 gives `InvalidUtf8`, `#undefined-function()` gives `Compile` containing "unknown variable"
- [x] 2.5 Add reuse tests: one instance compiles A, B, A successfully, and a failing compilation followed by a valid one succeeds; verify with `cargo test pdf::world`
- [x] 2.6 Add root-directory tests using a temp dir: an existing `logo.svg` referenced with `#image(...)` compiles, and a missing file gives a `Compile` error naming the file; verify with `cargo test pdf::world`
- [x] 2.7 Add a package-not-cached test using an empty temp package cache, asserting that the error includes the `packages.typst.org` URL and the cache path; verify with `cargo test pdf::world`
- [x] 2.8 Replace the hardcoded `today()` with `chrono::Local` (honouring `offset`); verify with a test that compiles `#datetime.today().display(...)` and checks that the PDF text contains the current date (or, if extracting PDF text is impractical, a direct unit test of the date helper)

## 3. Invoice integration

- [x] 3.1 Change `generate_bill_pdf` to take `&TypstWorld`, remove the `typst-debug.typ` write, and map `TypstError` to `String`; verify that `cargo check` passes and `grep typst-debug src/` returns nothing
- [x] 3.2 Add a `typst: TypstWorld` field to `BillManagerApp`, build it in `BillManagerApp::new` with root `templates`, and pass `&self.typst` in `generate_pdf`; verify that `cargo build` passes
- [x] 3.3 Add an `#[ignore]` integration test that renders a sample bill through `generate_bill_pdf` with the real template (needs `@preview/payqr-swiss:0.4.0` cached); verify with `cargo test -- --ignored` on a machine that has the package
- [x] 3.4 Update the "PDF Generation" section of `CLAUDE.md` to describe `src/pdf/` (reusable `TypstWorld::compile_pdf`), `src/invoice.rs` (templating), and that the world lives in the app; verify by reading the section, which must match the new module paths

## 4. Integration check

- [x] 4.1 Run `cargo test` and `cargo clippy`, then launch the app with `cargo run` and generate a PDF for an existing bill twice; verify that both succeed, the exported PDF matches the previous layout, and no `typst-debug.typ` appears in the working directory
