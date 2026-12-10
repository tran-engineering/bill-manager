use eframe::egui;

use crate::domain::Client;

use super::{Form, WorkspaceView};

pub(super) fn show_tab(view: &mut WorkspaceView, ui: &mut egui::Ui) {
    ui.heading("Clients");
    ui.separator();

    if ui.button("➕ Add Client").clicked() {
        view.client_form = Some(Form::new(Client::default()));
    }

    ui.add_space(10.0);

    let mut to_delete: Option<u64> = None;
    let mut to_edit: Option<Client> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for client in view.ws.clients() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong(&client.name);
                        ui.label(format!("{}, {}", client.address.city, client.address.country));
                        ui.label(&client.email);
                        ui.label(&client.phone);
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("🗑 Delete").clicked() {
                            to_delete = Some(client.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            to_edit = Some(client.clone());
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });

    if let Some(id) = to_delete {
        let result = view.ws.delete_client(id);
        view.report(result);
    }
    if let Some(client) = to_edit {
        view.client_form = Some(Form::new(client));
    }
}

/// An optional address part as a text field (empty text is stored as `Some("")`).
fn optional_text(ui: &mut egui::Ui, value: &mut Option<String>) {
    let mut text = value.clone().unwrap_or_default();
    ui.text_edit_singleline(&mut text);
    *value = Some(text);
}

pub(super) fn show_form(view: &mut WorkspaceView, ctx: &egui::Context) {
    let Some(form) = &mut view.client_form else { return };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;

    egui::Window::new("Client Details")
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            let client = &mut form.value;
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut client.name);
            });

            ui.horizontal(|ui| {
                ui.label("Email:");
                ui.text_edit_singleline(&mut client.email);
            });

            ui.horizontal(|ui| {
                ui.label("Phone:");
                ui.text_edit_singleline(&mut client.phone);
            });

            ui.separator();
            ui.strong("Contact Address");

            ui.horizontal(|ui| {
                ui.label("Street:");
                optional_text(ui, &mut client.address.street);
            });

            ui.horizontal(|ui| {
                ui.label("Building Number:");
                optional_text(ui, &mut client.address.building_number);
            });

            ui.horizontal(|ui| {
                ui.label("Postal Code:");
                ui.text_edit_singleline(&mut client.address.postal_code);
            });

            ui.horizontal(|ui| {
                ui.label("City:");
                ui.text_edit_singleline(&mut client.address.city);
            });

            ui.horizontal(|ui| {
                ui.label("Country:");
                ui.text_edit_singleline(&mut client.address.country);
            });

            ui.separator();
            ui.strong("Billing Address");

            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut client.billing_address.name);
            });

            ui.horizontal(|ui| {
                ui.label("Street:");
                optional_text(ui, &mut client.billing_address.street);
            });

            ui.horizontal(|ui| {
                ui.label("Building Number:");
                optional_text(ui, &mut client.billing_address.building_number);
            });

            ui.horizontal(|ui| {
                ui.label("Postal Code:");
                ui.text_edit_singleline(&mut client.billing_address.postal_code);
            });

            ui.horizontal(|ui| {
                ui.label("City:");
                ui.text_edit_singleline(&mut client.billing_address.city);
            });

            ui.horizontal(|ui| {
                ui.label("Country:");
                ui.text_edit_singleline(&mut client.billing_address.country);
            });

            ui.separator();

            ui.horizontal(|ui| {
                if ui.button("💾 Save").clicked() {
                    save = true;
                }
                if ui.button("❌ Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if save {
        let client = form.value.clone();
        let result = if client.id == 0 {
            view.ws.add_client(client).map(|_| ())
        } else {
            view.ws.update_client(client)
        };
        match result {
            // Only a stored client closes the form; on failure the input stays.
            Ok(()) => view.client_form = None,
            Err(e) => view.toasts.push_error(e),
        }
    } else if cancel || !open {
        view.client_form = None;
    }
}
