use chrono::Datelike;
use eframe::egui;

use crate::domain::{validate_iban, Bill, BillItem, BillStatus};

use super::notify::success;
use super::{Form, WorkspaceView};

pub(super) fn show_tab(view: &mut WorkspaceView, ui: &mut egui::Ui) {
    ui.heading("Bills");
    ui.separator();

    if ui.button("➕ Create Bill").clicked() {
        let mut new_bill = Bill::default();
        new_bill.iban = view.ws.default_iban().to_string();
        // Generate SCOR reference with next bill ID (temporary, will be updated on save)
        let year = chrono::Local::now().year();
        new_bill.reference = Bill::generate_scor_reference(view.ws.next_bill_id(), 0, year);
        view.bill_form = Some(Form::new(new_bill));
    }

    ui.add_space(10.0);

    let mut to_delete: Option<u64> = None;
    let mut to_edit: Option<Bill> = None;
    let mut to_generate_pdf: Option<u64> = None;
    let mut to_save_pdf: Option<u64> = None;
    let mut status_changes: Vec<(u64, BillStatus)> = Vec::new();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for bill in view.ws.bills() {
            let client_name = view
                .ws
                .client(bill.client_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Unknown Client");

            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(format!("Bill #{}", bill.id));
                            ui.label("-");
                            ui.label(client_name);
                        });
                        ui.label(format!("Date: {}", bill.date.format("%Y-%m-%d")));
                        ui.label(format!("Due: {}", bill.due_date.format("%Y-%m-%d")));
                        ui.label(format!("Total: CHF {:.2}", bill.total()));

                        // Status dropdown
                        ui.horizontal(|ui| {
                            ui.label("Status:");
                            let mut current_status = bill.status;
                            egui::ComboBox::from_id_salt(format!("status_{}", bill.id))
                                .selected_text(format!("{}", current_status))
                                .show_ui(ui, |ui| {
                                    for status in [
                                        BillStatus::Draft,
                                        BillStatus::Sent,
                                        BillStatus::Paid,
                                        BillStatus::Overdue,
                                    ] {
                                        if ui
                                            .selectable_value(&mut current_status, status, status.to_string())
                                            .clicked()
                                        {
                                            status_changes.push((bill.id, status));
                                        }
                                    }
                                });
                        });

                        // PDF creation date
                        if let Some(pdf_created_at) = &bill.pdf_created_at {
                            ui.label(format!("PDF: {}", pdf_created_at.format("%Y-%m-%d %H:%M")));
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("🗑 Delete").clicked() {
                            to_delete = Some(bill.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            to_edit = Some(bill.clone());
                        }

                        if bill.pdf_data.is_some() {
                            // Save PDF button (green)
                            let save_button = egui::Button::new("💾 Save PDF")
                                .fill(egui::Color32::from_rgb(60, 150, 60));
                            if ui.add(save_button).clicked() {
                                to_save_pdf = Some(bill.id);
                            }

                            // Regenerate PDF button (red)
                            let regen_button = egui::Button::new("🔄 Regenerate")
                                .fill(egui::Color32::from_rgb(180, 60, 60));
                            if ui.add(regen_button).clicked() {
                                to_generate_pdf = Some(bill.id);
                            }
                        } else if ui.button("📄 Generate PDF").clicked() {
                            to_generate_pdf = Some(bill.id);
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });

    if let Some(id) = to_delete {
        let result = view.ws.delete_bill(id);
        view.report(result);
    }
    if let Some(bill) = to_edit {
        view.bill_form = Some(Form::new(bill));
    }
    if let Some(id) = to_generate_pdf {
        match view.ws.generate_pdf(id) {
            Ok(()) => success(
                view.notifier.as_ref(),
                &mut view.toasts,
                "PDF generated",
                &format!("Bill #{id}"),
            ),
            Err(e) => view.toasts.push_error(e),
        }
    }
    if let Some(id) = to_save_pdf {
        save_pdf(view, id);
    }
    for (id, status) in status_changes {
        let result = view.ws.set_bill_status(id, status);
        view.report(result);
    }
}

/// Asks where to save the bill's PDF and writes it. Cancelling does nothing.
fn save_pdf(view: &mut WorkspaceView, id: u64) {
    let (pdf, file_name) = match view.ws.pdf_export(id) {
        Ok(export) => export,
        Err(e) => return view.toasts.push_error(e),
    };

    let Some(path) = rfd::FileDialog::new()
        .add_filter("PDF", &["pdf"])
        .set_file_name(&file_name)
        .save_file()
    else {
        return;
    };

    match std::fs::write(&path, pdf) {
        Ok(()) => {
            success(
                view.notifier.as_ref(),
                &mut view.toasts,
                "PDF saved",
                &path.display().to_string(),
            );
            // Open the PDF with xdg-open
            let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
        }
        Err(e) => view
            .toasts
            .push_error(format!("Could not save PDF to {}: {e}", path.display())),
    }
}

pub(super) fn show_form(view: &mut WorkspaceView, ctx: &egui::Context) {
    let ws = &view.ws;
    let Some(form) = &mut view.bill_form else { return };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;

    egui::Window::new("Bill Details")
        .open(&mut open)
        .resizable(true)
        .default_width(600.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Validation message of this form
                if let Some(message) = &form.validation {
                    ui.colored_label(egui::Color32::RED, message);
                    ui.separator();
                }

                let bill = &mut form.value;
                let client_name = ws
                    .client(bill.client_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Select Client".to_string());

                let mut client_selected = false;
                ui.horizontal(|ui| {
                    ui.label("Client:");
                    egui::ComboBox::from_id_salt("client_select")
                        .selected_text(&client_name)
                        .show_ui(ui, |ui| {
                            for client in ws.clients() {
                                if ui
                                    .selectable_value(&mut bill.client_id, client.id, &client.name)
                                    .clicked()
                                {
                                    client_selected = true;
                                }
                            }
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Bill Date:");
                    let date_str = bill.date.format("%Y-%m-%d").to_string();
                    ui.label(&date_str);
                });

                ui.horizontal(|ui| {
                    ui.label("Due Date:");
                    let mut due_date_str = bill.due_date.format("%Y-%m-%d").to_string();
                    if ui.text_edit_singleline(&mut due_date_str).changed() {
                        // Try to parse the date
                        if let Ok(naive_date) = chrono::NaiveDate::parse_from_str(&due_date_str, "%Y-%m-%d") {
                            bill.due_date = naive_date.and_hms_opt(0, 0, 0)
                                .unwrap()
                                .and_local_timezone(chrono::Local)
                                .unwrap();
                        }
                    }
                    if ui.button("+7d").clicked() {
                        bill.due_date = bill.due_date + chrono::Duration::days(7);
                    }
                    if ui.button("+30d").clicked() {
                        bill.due_date = bill.due_date + chrono::Duration::days(30);
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Reference:");
                    ui.text_edit_singleline(&mut bill.reference);
                    if ui.button("🔄 Generate").clicked() {
                        let year = chrono::Local::now().year();
                        let bill_id = if bill.id == 0 { ws.next_bill_id() } else { bill.id };
                        bill.reference = Bill::generate_scor_reference(bill_id, bill.client_id, year);
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("IBAN:");
                    ui.text_edit_singleline(&mut bill.iban);

                    // Show validation status
                    if !bill.iban.is_empty() {
                        if validate_iban(&bill.iban) {
                            ui.colored_label(egui::Color32::from_rgb(60, 150, 60), "✓ Valid");
                        } else {
                            ui.colored_label(egui::Color32::from_rgb(180, 60, 60), "✗ Invalid IBAN");
                        }
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Status:");
                    egui::ComboBox::from_id_salt("status_select")
                        .selected_text(format!("{}", bill.status))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut bill.status, BillStatus::Draft, "Draft");
                            ui.selectable_value(&mut bill.status, BillStatus::Sent, "Sent");
                            ui.selectable_value(&mut bill.status, BillStatus::Paid, "Paid");
                            ui.selectable_value(&mut bill.status, BillStatus::Overdue, "Overdue");
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Notes:");
                    ui.text_edit_multiline(&mut bill.notes);
                });

                ui.separator();
                ui.strong("Items");

                let mut item_to_remove: Option<usize> = None;
                let items_count = bill.items.len();

                for (idx, item) in bill.items.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Template:");
                            let current_label = if item.item_template_id == 0 {
                                "— select —".to_string()
                            } else {
                                item.item_type.clone()
                            };
                            egui::ComboBox::from_id_salt(format!("item_template_{}", idx))
                                .selected_text(current_label)
                                .show_ui(ui, |ui| {
                                    for template in ws.item_templates() {
                                        if ui.selectable_label(item.item_template_id == template.id, &template.item_type).clicked() {
                                            item.item_template_id = template.id;
                                            item.item_type = template.item_type.clone();
                                            item.unit_price = template.unit_price;
                                            item.unit = template.unit.clone();
                                        }
                                    }
                                });
                        });

                        ui.horizontal(|ui| {
                            ui.label("Quantity:");
                            ui.add(egui::DragValue::new(&mut item.quantity).speed(0.1));

                            if !item.unit.is_empty() {
                                ui.label(&item.unit);
                            }

                            ui.label(format!("@ CHF {:.2}", item.unit_price));
                            ui.label(format!("= CHF {:.2}", item.total()));

                            if items_count > 1 && ui.button("🗑").clicked() {
                                item_to_remove = Some(idx);
                            }
                        });

                        // Note field
                        ui.horizontal(|ui| {
                            ui.label("Note:");
                            ui.text_edit_singleline(&mut item.note);
                        });
                    });
                }

                if let Some(idx) = item_to_remove {
                    bill.items.remove(idx);
                }

                ui.horizontal(|ui| {
                    if ui.button("➕ Add Item").clicked() {
                        bill.items.push(BillItem::default());
                    }

                    if !ws.item_templates().is_empty() {
                        egui::ComboBox::from_id_salt("add_from_template")
                            .selected_text("📋 Add from Template")
                            .show_ui(ui, |ui| {
                                for template in ws.item_templates() {
                                    if ui.button(&template.item_type).clicked() {
                                        bill.items.push(template.to_bill_item());
                                    }
                                }
                            });
                    }
                });

                ui.separator();
                ui.strong(format!("Total: CHF {:.2}", bill.total()));

                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button("💾 Save").clicked() {
                        save = true;
                    }
                    if ui.button("❌ Cancel").clicked() {
                        cancel = true;
                    }
                });

                if client_selected {
                    form.validation = None;
                }
            });
        });

    if save {
        let bill = &form.value;
        if bill.client_id == 0 || ws.client(bill.client_id).is_none() {
            form.validation = Some("Please select a client before saving the bill.".to_string());
        } else if !bill.iban.is_empty() && !validate_iban(&bill.iban) {
            form.validation =
                Some("Invalid IBAN format. Please correct the IBAN before saving.".to_string());
        } else {
            let bill = bill.clone();
            let result = if bill.id == 0 {
                view.ws.add_bill(bill).map(|_| ())
            } else {
                view.ws.update_bill(bill)
            };
            match result {
                // Only a stored bill closes the form; on failure the input stays.
                Ok(()) => view.bill_form = None,
                Err(e) => view.toasts.push_error(e),
            }
        }
    } else if cancel || !open {
        // The form, and with it its validation message, is discarded.
        view.bill_form = None;
    }
}
