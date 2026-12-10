# typst-pdf-rendering Specification

## Purpose

Turns Typst source, given as raw bytes, into PDF bytes through a reusable compiler instance that resolves fonts, Typst packages and local assets. Invoice generation and any other future document generation are built on it.

## Requirements

### Requirement: Compile Typst source bytes to PDF bytes
The system SHALL accept Typst source as a byte array and return the compiled document as a PDF byte array.

#### Scenario: Valid source produces a PDF
- **WHEN** a caller compiles the UTF-8 bytes of `= Hello` followed by a paragraph of text
- **THEN** the result is a byte array that starts with the `%PDF-` header and contains at least one page

#### Scenario: Empty source
- **WHEN** a caller compiles an empty byte array
- **THEN** the result is a valid PDF with one blank page

### Requirement: Reusable compiler instance
A compiler instance SHALL be created once and SHALL compile any number of independent sources. The result of one compilation MUST NOT affect another.

#### Scenario: Sequential compilations on one instance
- **GIVEN** one compiler instance
- **WHEN** a caller compiles source A, then source B, then source A again
- **THEN** each call succeeds, and both compilations of A produce a document with the same text content, which differs from B's

#### Scenario: Failure does not poison the instance
- **GIVEN** one compiler instance
- **WHEN** a caller compiles invalid source and then compiles valid source
- **THEN** the first call returns an error and the second returns a PDF

### Requirement: Font and package setup happens once per instance
Font discovery and package cache configuration SHALL happen when the compiler instance is created, not again on each compilation.

#### Scenario: Fonts are available without system fonts
- **WHEN** the instance is created on a machine with no system fonts installed
- **THEN** compilation still succeeds using the bundled fonts

### Requirement: Rejects source that is not UTF-8
The system SHALL return an invalid-encoding error, without attempting compilation, when the input bytes are not valid UTF-8.

#### Scenario: Invalid byte sequence
- **WHEN** a caller compiles the bytes `[0xFF, 0xFE, 0x00]`
- **THEN** the result is an invalid-encoding error

### Requirement: Reports compilation diagnostics
When Typst compilation fails, the system SHALL return an error that contains every error diagnostic's message in human-readable form, not a debug dump.

#### Scenario: Syntax or evaluation error
- **WHEN** a caller compiles `#let x = ` (incomplete expression) or `#undefined-function()`
- **THEN** the result is a compilation error whose text includes the Typst diagnostic message (for example "unknown variable")

### Requirement: Resolves local files relative to a root directory
The compiler instance SHALL be configured with a root directory. Non-package files that the source references (for example images) SHALL be read relative to that directory.

#### Scenario: Image next to the template
- **GIVEN** an instance rooted at a directory that contains `logo.svg`
- **WHEN** a caller compiles source containing `#image("logo.svg")`
- **THEN** compilation succeeds and the PDF embeds the image

#### Scenario: Missing local file
- **WHEN** a caller compiles source that references a file that does not exist under the root
- **THEN** the result is a compilation error naming the missing file

### Requirement: Resolves Typst packages from the local package cache
Imports of the form `@namespace/name:version` SHALL be resolved from the user's Typst package cache directory. A package that is not in the cache SHALL produce an error explaining where to download it and where to put it.

#### Scenario: Cached package
- **GIVEN** `@preview/payqr-swiss` at the version the invoice template uses is present in the package cache
- **WHEN** a caller compiles source that imports it
- **THEN** compilation succeeds

#### Scenario: Package not cached
- **WHEN** a caller compiles source that imports a package version that is not in the cache
- **THEN** the result is a compilation error that includes the package's download URL and the target cache path

### Requirement: Current date reflects the real clock
The date Typst sees as `datetime.today()` SHALL be the current local date at compile time.

#### Scenario: Template prints today's date
- **WHEN** a caller compiles `#datetime.today().display("[year]-[month]-[day]")`
- **THEN** the PDF text contains the current local date

### Requirement: Compilation has no file-system side effects
Compiling a document SHALL NOT create or modify files in the working directory.

#### Scenario: No debug file is written
- **WHEN** an invoice PDF is generated
- **THEN** no `typst-debug.typ` (or other file) is created in the working directory
