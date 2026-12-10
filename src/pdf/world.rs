//! Reusable Typst-to-PDF compiler.
//!
//! Create a [`TypstWorld`] once (fonts are scanned and the package cache is
//! located at construction time), then call [`TypstWorld::compile_pdf`] as
//! often as needed to turn Typst source bytes into PDF bytes.

use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

use chrono::{Datelike, Local, Utc};
use typst::diag::{FileError, FileResult, PackageError, PackageResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot, package::PackageSpec};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::{self, FontStore};
use typst_pdf::PdfOptions;

static LIBRARY: LazyLock<LazyHash<Library>> =
    LazyLock::new(|| LazyHash::new(Library::builder().build()));

/// Errors returned by [`TypstWorld::compile_pdf`].
#[derive(Debug)]
pub enum TypstError {
    /// The source bytes are not valid UTF-8.
    InvalidUtf8(std::str::Utf8Error),
    /// Typst compilation failed; one formatted message per error diagnostic.
    Compile(Vec<String>),
    /// PDF export failed; one formatted message per error diagnostic.
    Export(Vec<String>),
}

impl fmt::Display for TypstError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TypstError::InvalidUtf8(e) => write!(f, "Typst source is not valid UTF-8: {e}"),
            TypstError::Compile(msgs) => {
                write!(f, "Typst compilation failed:")?;
                for msg in msgs {
                    write!(f, "\n- {msg}")?;
                }
                Ok(())
            }
            TypstError::Export(msgs) => {
                write!(f, "PDF export failed:")?;
                for msg in msgs {
                    write!(f, "\n- {msg}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for TypstError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TypstError::InvalidUtf8(e) => Some(e),
            _ => None,
        }
    }
}

/// Formats error diagnostics (message plus hints); warnings are dropped.
fn format_diagnostics(diagnostics: &[SourceDiagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .filter(|d| d.severity == typst::diag::Severity::Error)
        .map(|d| {
            let mut msg = d.message.to_string();
            for hint in &d.hints {
                msg.push_str("\n  hint: ");
                msg.push_str(&hint.v);
            }
            msg
        })
        .collect()
}

/// Long-lived compiler state: fonts, package cache and root directory.
///
/// Holds no document; each [`compile_pdf`](Self::compile_pdf) call supplies
/// its own source, so one instance can be shared and reused.
pub struct TypstWorld {
    main_id: FileId,
    root: PathBuf,
    package_cache: PathBuf,
    fonts: FontStore,
}

impl TypstWorld {
    /// Creates a world rooted at `root` (local files such as images are read
    /// relative to it), using system plus embedded fonts and the user's Typst
    /// package cache.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let package_cache = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("typst")
            .join("packages");
        Self::with_options(root, package_cache, true)
    }

    /// Creates a world with an explicit package cache directory. When
    /// `include_system_fonts` is false only the embedded fonts are loaded.
    pub fn with_options(
        root: impl Into<PathBuf>,
        package_cache: impl Into<PathBuf>,
        include_system_fonts: bool,
    ) -> Self {
        let main_id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("main.typ").expect("valid virtual path"),
        )
        .intern();

        let mut fonts = FontStore::new();
        if include_system_fonts {
            fonts.extend(fonts::system());
        }
        fonts.extend(fonts::embedded());

        Self {
            main_id,
            root: root.into(),
            package_cache: package_cache.into(),
            fonts,
        }
    }

    /// Compiles Typst source bytes into PDF bytes.
    pub fn compile_pdf(&self, source: &[u8]) -> Result<Vec<u8>, TypstError> {
        let text = std::str::from_utf8(source).map_err(TypstError::InvalidUtf8)?;
        let world = CompileWorld {
            shared: self,
            source: Source::new(self.main_id, text.to_string()),
        };

        let document = typst::compile(&world)
            .output
            .map_err(|errors| TypstError::Compile(format_diagnostics(&errors)))?;

        typst_pdf::pdf(&document, &PdfOptions::default())
            .map_err(|errors| TypstError::Export(format_diagnostics(&errors)))
    }

    fn resolve_package(&self, spec: &PackageSpec) -> PackageResult<PathBuf> {
        let package_dir = self
            .package_cache
            .join(spec.namespace.as_str())
            .join(spec.name.as_str())
            .join(spec.version.to_string());

        if package_dir.exists() {
            return Ok(package_dir);
        }

        let url = format!(
            "https://packages.typst.org/{}/{}-{}.tar.gz",
            spec.namespace, spec.name, spec.version
        );

        Err(PackageError::Other(Some(
            format!(
                "Package '{}' not found in cache. Please download it manually:\n\
                 1. Download from: {}\n\
                 2. Extract to: {}\n\
                 Or run: typst compile (with the CLI) to auto-download packages",
                spec,
                url,
                package_dir.display()
            )
            .into(),
        )))
    }

    /// Resolves a file id to a path on disk (package cache or root dir).
    fn path_for(&self, id: FileId) -> FileResult<PathBuf> {
        let base = match id.root() {
            VirtualRoot::Package(spec) => self.resolve_package(spec).map_err(FileError::Package)?,
            _ => self.root.clone(),
        };
        Ok(base.join(id.vpath().get_without_slash()))
    }
}

/// Per-compilation view: the shared world plus this call's main source.
struct CompileWorld<'a> {
    shared: &'a TypstWorld,
    source: Source,
}

impl World for CompileWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.shared.fonts.book()
    }

    fn main(&self) -> FileId {
        self.shared.main_id
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.shared.main_id {
            return Ok(self.source.clone());
        }
        let path = self.shared.path_for(id)?;
        let text = fs::read_to_string(&path).map_err(|_| FileError::NotFound(path))?;
        Ok(Source::new(id, text))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let path = self.shared.path_for(id)?;
        let data = fs::read(&path).map_err(|_| FileError::NotFound(path))?;
        Ok(Bytes::new(data))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.shared.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        today(offset)
    }
}

/// Current date: local time without an offset, otherwise UTC shifted by
/// `offset` (Typst passes the offset in hours).
fn today(offset: Option<Duration>) -> Option<Datetime> {
    let date = match offset {
        None => Local::now().date_naive(),
        Some(offset) => {
            let shift = chrono::Duration::seconds(offset.seconds() as i64);
            (Utc::now() + shift).date_naive()
        }
    };
    Datetime::from_ymd(date.year(), date.month() as u8, date.day() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Fresh, empty directory under the system temp dir.
    fn temp_dir() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bill-manager-typst-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// World with only embedded fonts and an empty package cache.
    fn test_world(root: PathBuf) -> TypstWorld {
        TypstWorld::with_options(root, temp_dir(), false)
    }

    fn compile_err(world: &TypstWorld, src: &str) -> Vec<String> {
        match world.compile_pdf(src.as_bytes()) {
            Err(TypstError::Compile(msgs)) => msgs,
            other => panic!("expected compile error, got {:?}", other.map(|v| v.len())),
        }
    }

    #[test]
    fn world_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<TypstWorld>();
    }

    #[test]
    fn error_display_includes_messages() {
        let err = TypstError::Compile(vec!["unknown variable: foo".into(), "second".into()]);
        let text = err.to_string();
        assert!(text.contains("unknown variable: foo"));
        assert!(text.contains("second"));

        let err = TypstError::Export(vec!["export broke".into()]);
        assert!(err.to_string().contains("export broke"));
    }

    #[test]
    fn valid_source_produces_pdf() {
        let world = test_world(temp_dir());
        let pdf = world.compile_pdf(b"= Hello\n\nSome paragraph text.").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn empty_source_produces_pdf() {
        let world = test_world(temp_dir());
        let pdf = world.compile_pdf(b"").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn invalid_utf8_is_rejected() {
        let world = test_world(temp_dir());
        let result = world.compile_pdf(&[0xFF, 0xFE, 0x00]);
        assert!(matches!(result, Err(TypstError::InvalidUtf8(_))));
    }

    #[test]
    fn compile_errors_are_reported() {
        let world = test_world(temp_dir());
        let msgs = compile_err(&world, "#undefined-function()");
        assert!(msgs.iter().any(|m| m.contains("unknown variable")), "{msgs:?}");

        let msgs = compile_err(&world, "#let x = ");
        assert!(!msgs.is_empty());
    }

    #[test]
    fn instance_is_reusable() {
        let world = test_world(temp_dir());
        let a1 = world.compile_pdf(b"Document A").unwrap();
        let b = world.compile_pdf(b"Document B is different").unwrap();
        let a2 = world.compile_pdf(b"Document A").unwrap();
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
    }

    #[test]
    fn failure_does_not_poison_instance() {
        let world = test_world(temp_dir());
        assert!(world.compile_pdf(b"#undefined-function()").is_err());
        assert!(world.compile_pdf(b"Fine").unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn local_files_resolve_relative_to_root() {
        let root = temp_dir();
        fs::write(
            root.join("logo.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#,
        )
        .unwrap();
        let world = test_world(root);
        let pdf = world.compile_pdf(br#"#image("logo.svg")"#).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn missing_local_file_is_named_in_error() {
        let world = test_world(temp_dir());
        let msgs = compile_err(&world, r#"#image("missing.svg")"#);
        assert!(msgs.iter().any(|m| m.contains("missing.svg")), "{msgs:?}");
    }

    #[test]
    fn uncached_package_error_explains_download() {
        let cache = temp_dir();
        let world = TypstWorld::with_options(temp_dir(), &cache, false);
        let msgs = compile_err(&world, r#"#import "@preview/does-not-exist:0.1.0": *"#);
        let text = msgs.join("\n");
        assert!(
            text.contains("https://packages.typst.org/preview/does-not-exist-0.1.0.tar.gz"),
            "{text}"
        );
        assert!(text.contains(&cache.display().to_string()), "{text}");
        // Resolution must not leave an empty package dir behind.
        assert!(!cache.join("preview").exists());
    }

    #[test]
    fn today_is_current_local_date() {
        let world = test_world(temp_dir());
        let expected = Local::now().format("%Y-%m-%d").to_string();
        let src = format!(
            r#"#assert.eq(datetime.today().display("[year]-[month]-[day]"), "{expected}")"#
        );
        world.compile_pdf(src.as_bytes()).unwrap();
    }

    #[test]
    fn today_honours_offset() {
        let date = (Utc::now() + chrono::Duration::hours(14)).date_naive();
        let expected =
            Datetime::from_ymd(date.year(), date.month() as u8, date.day() as u8).unwrap();
        assert_eq!(today(Some(Duration::from(time::Duration::hours(14)))), Some(expected));
    }
}
