//! Draws a `Workspace`: tabs, forms and feedback for actions.
//!
//! Reads only from the workspace cache. Actions are collected while drawing and
//! applied afterwards; every failure becomes an error toast, form validation
//! stays inside the form, and PDF successes are sent as OS notifications.

use eframe::egui;

use crate::domain::{Address, Bill, Client, ItemTemplate};

use super::Workspace;
use notify::{Notifier, OsNotifier};
use toast::Toasts;

mod bills;
mod clients;
pub mod notify;
mod settings;
mod templates;
pub mod toast;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Bills,
    Clients,
    ItemTemplates,
    Settings,
}

/// An open form: the values being edited and the form's own validation message.
struct Form<T> {
    value: T,
    validation: Option<String>,
}

impl<T> Form<T> {
    fn new(value: T) -> Self {
        Self { value, validation: None }
    }
}

/// Editable copy of the settings; the workspace holds the stored values.
struct SettingsForm {
    address: Address,
    iban: String,
}

pub struct WorkspaceView {
    ws: Workspace,
    tab: Tab,
    /// `Some` while the form window is open.
    client_form: Option<Form<Client>>,
    bill_form: Option<Form<Bill>>,
    template_form: Option<Form<ItemTemplate>>,
    settings: SettingsForm,
    toasts: Toasts,
    notifier: Box<dyn Notifier>,
}

impl WorkspaceView {
    pub fn new(ws: Workspace) -> Self {
        let settings = SettingsForm {
            address: ws.creditor_address().clone(),
            iban: ws.default_iban().to_string(),
        };
        Self {
            ws,
            tab: Tab::default(),
            client_form: None,
            bill_form: None,
            template_form: None,
            settings,
            toasts: Toasts::default(),
            notifier: Box::new(OsNotifier),
        }
    }

    /// Shows a failed action as an error toast.
    fn report(&mut self, result: Result<(), String>) {
        if let Err(e) = result {
            self.toasts.push_error(e);
        }
    }

    /// Draws the tabs, open forms and toasts. Called by `AppShell` each frame.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();

        egui::Panel::top("top_panel").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Bill Manager");
                ui.separator();
                ui.selectable_value(&mut self.tab, Tab::Bills, "Bills");
                ui.selectable_value(&mut self.tab, Tab::Clients, "Clients");
                ui.selectable_value(&mut self.tab, Tab::ItemTemplates, "Item Templates");
                ui.selectable_value(&mut self.tab, Tab::Settings, "Settings");
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Clients => clients::show_tab(self, ui),
            Tab::Bills => bills::show_tab(self, ui),
            Tab::ItemTemplates => templates::show_tab(self, ui),
            Tab::Settings => settings::show_tab(self, ui),
        });

        clients::show_form(self, &ctx);
        bills::show_form(self, &ctx);
        templates::show_form(self, &ctx);

        self.toasts.show(&ctx);
    }
}
