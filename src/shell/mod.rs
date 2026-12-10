//! Top-level application shell: owns the open database session, the File menu,
//! the start screen shown when no database is open, and the remembered path.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

use crate::store::{Database, DbOpenError};
use crate::pdf::TypstWorld;
use crate::workspace::view::WorkspaceView;
use crate::workspace::Workspace;

mod config;

use config::AppConfig;

const APP_NAME: &str = "Bill Manager";

/// A database that is currently open, together with the view drawing it.
struct Session {
    view: WorkspaceView,
    path: PathBuf,
}

/// File action requested during rendering, executed after the frame is drawn.
#[derive(Clone, Copy)]
enum FileAction {
    New,
    Open,
    Close,
}

pub struct AppShell {
    /// `None` shows the start screen.
    session: Option<Session>,
    /// Built once (font scan) and shared with every session.
    typst: Arc<TypstWorld>,
    config: AppConfig,
    /// `None` if the platform has no config dir; nothing is remembered then.
    config_path: Option<PathBuf>,
    /// Folder of the most recently opened database; file dialogs start here,
    /// even after File > Close has forgotten the database itself.
    last_dir: Option<PathBuf>,
    /// Last open/create error, shown until dismissed or a database opens.
    error: Option<String>,
    /// Last title sent to the viewport.
    title: String,
}

impl AppShell {
    pub fn new() -> Self {
        let config_path = AppConfig::default_path();
        let config = config_path
            .as_deref()
            .map(AppConfig::load_from)
            .unwrap_or_default();

        let mut shell = Self {
            session: None,
            typst: Arc::new(TypstWorld::new("templates")),
            config,
            config_path,
            last_dir: None,
            error: None,
            title: APP_NAME.to_string(),
        };

        // Reopen the remembered database. Nothing else is opened implicitly.
        if let Some(path) = shell.config.last_database.clone() {
            shell.last_dir = path.parent().map(Path::to_path_buf);
            match Database::open_existing(&path) {
                Ok(db) => shell.activate(db, path),
                Err(e) => shell.error = Some(e.to_string()),
            }
        }

        shell
    }

    /// Loads `db` and, only if that succeeds, replaces the current session with
    /// it and remembers its path. On failure the current session stays open and
    /// the error is shown.
    fn activate(&mut self, db: Database, path: PathBuf) {
        let workspace = match Workspace::load(db, Arc::clone(&self.typst)) {
            Ok(workspace) => workspace,
            Err(e) => {
                self.error = Some(format!("{}: {e}", path.display()));
                return;
            }
        };
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        self.session = Some(Session {
            view: WorkspaceView::new(workspace),
            path: path.clone(),
        });
        self.error = None;
        self.last_dir = path.parent().map(Path::to_path_buf);
        self.remember(Some(path));
    }

    /// Closes the open database and returns to the start screen. The database is
    /// forgotten, so the next start shows the start screen too.
    fn close(&mut self) {
        self.session = None;
        self.error = None;
        self.remember(None);
    }

    fn remember(&mut self, path: Option<PathBuf>) {
        self.config.last_database = path;
        if let Some(config_path) = &self.config_path
            && let Err(e) = self.config.save_to(config_path)
        {
            eprintln!("Warning: could not save config {}: {}", config_path.display(), e);
        }
    }

    /// Folder the file dialogs start in: that of the most recently opened database.
    fn dialog_dir(&self) -> Option<&Path> {
        self.last_dir.as_deref().filter(|dir| dir.is_dir())
    }

    fn file_dialog(&self) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new()
            .add_filter("Bill database", &["db", "sqlite", "sqlite3"])
            .add_filter("All files", &["*"]);
        match self.dialog_dir() {
            Some(dir) => dialog.set_directory(dir),
            None => dialog,
        }
    }

    /// Runs the dialog for `action` and opens or creates the chosen database.
    /// Cancelling or failing leaves the current session (if any) untouched.
    fn run(&mut self, action: FileAction) {
        let picked = match action {
            FileAction::New => self.file_dialog().set_file_name("bills.db").save_file(),
            FileAction::Open => self.file_dialog().pick_file(),
            FileAction::Close => return self.close(),
        };
        let Some(path) = picked else { return };

        let result: Result<Database, DbOpenError> = match action {
            FileAction::New => Database::create_new(&path),
            FileAction::Open => Database::open_existing(&path),
            FileAction::Close => unreachable!("handled above"),
        };
        match result {
            Ok(db) => self.activate(db, path),
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match &self.session {
            Some(s) => {
                let name = s.path.file_name().unwrap_or(s.path.as_os_str());
                format!("{} - {}", APP_NAME, name.to_string_lossy())
            }
            None => APP_NAME.to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

fn show_error(ui: &mut egui::Ui, error: &str) {
    ui.colored_label(ui.visuals().error_fg_color, error);
}

impl eframe::App for AppShell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut action: Option<FileAction> = None;
        let mut dismiss_error = false;

        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New...").clicked() {
                        action = Some(FileAction::New);
                    }
                    if ui.button("Open...").clicked() {
                        action = Some(FileAction::Open);
                    }
                    ui.separator();
                    if ui.add_enabled(self.session.is_some(), egui::Button::new("Close")).clicked() {
                        action = Some(FileAction::Close);
                    }
                });

                // With a session open the error lives here; the start screen shows its own.
                if self.session.is_some()
                    && let Some(error) = &self.error
                {
                    ui.separator();
                    show_error(ui, error);
                    if ui.small_button("x").on_hover_text("Dismiss").clicked() {
                        dismiss_error = true;
                    }
                }
            });
        });

        match &mut self.session {
            Some(session) => session.view.show(ui),
            None => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() / 4.0);
                        ui.heading(APP_NAME);
                        ui.add_space(8.0);
                        ui.label("No database is open.");
                        ui.add_space(16.0);
                        if ui.button("Open existing database...").clicked() {
                            action = Some(FileAction::Open);
                        }
                        ui.add_space(4.0);
                        if ui.button("Create new database...").clicked() {
                            action = Some(FileAction::New);
                        }
                        if let Some(error) = &self.error {
                            ui.add_space(16.0);
                            show_error(ui, error);
                        }
                    });
                });
            }
        }

        if dismiss_error {
            self.error = None;
        }
        if let Some(action) = action {
            self.run(action);
        }
        self.update_title(&ctx);
    }
}
