use eframe::egui;
use chrono::Datelike;

use crate::app::{BillManagerApp, Tab};
use crate::domain::{Bill, BillItem, BillStatus, Client, ItemTemplate, validate_iban};

impl BillManagerApp {
    /// Draws the open database's tabs and dialogs. Called by `AppShell`, the
    /// only `eframe::App`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();

        egui::Panel::top("top_panel").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Bill Manager");
                ui.separator();
                ui.selectable_value(&mut self.selected_tab, Tab::Bills, "Bills");
                ui.selectable_value(&mut self.selected_tab, Tab::Clients, "Clients");
                ui.selectable_value(&mut self.selected_tab, Tab::ItemTemplates, "Item Templates");
                ui.selectable_value(&mut self.selected_tab, Tab::Settings, "Settings");
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            match self.selected_tab {
                Tab::Clients => show_clients_tab(self, ui),
                Tab::Bills => show_bills_tab(self, ui),
                Tab::ItemTemplates => show_item_templates_tab(self, ui),
                Tab::Settings => show_settings_tab(self, ui),
            }
        });

        // Modal dialogs
        if self.show_client_form {
            show_client_form_window(self, ctx);
        }

        if self.show_bill_form {
            show_bill_form_window(self, ctx);
        }

        if self.show_template_form {
            show_template_form_window(self, ctx);
        }
    }
}

fn show_clients_tab(app: &mut BillManagerApp, ui: &mut egui::Ui) {
    ui.heading("Clients");
    ui.separator();

    if ui.button("➕ Add Client").clicked() {
        app.editing_client = Some(Client::default());
        app.show_client_form = true;
    }

    ui.add_space(10.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for client in app.clients.clone().iter() {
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
                            app.delete_client(client.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            app.editing_client = Some(client.clone());
                            app.show_client_form = true;
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });
}

fn show_bills_tab(app: &mut BillManagerApp, ui: &mut egui::Ui) {
    ui.heading("Bills");
    ui.separator();

    if ui.button("➕ Create Bill").clicked() {
        let mut new_bill = Bill::default();
        new_bill.iban = app.default_iban.clone();
        // Generate SCOR reference with next bill ID (temporary, will be updated on save)
        let year = chrono::Local::now().year();
        new_bill.reference = Bill::generate_scor_reference(app.next_bill_id, 0, year);
        app.editing_bill = Some(new_bill);
        app.show_bill_form = true;
    }

    ui.add_space(10.0);

    let mut bill_to_delete: Option<u64> = None;
    let mut bill_to_edit: Option<Bill> = None;
    let mut bill_to_generate_pdf: Option<u64> = None;
    let mut bill_to_save_pdf: Option<u64> = None;
    let mut status_changes: Vec<(u64, BillStatus)> = Vec::new();

    // Fetch bills from database
    let bills = app.get_bills().unwrap_or_default();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for bill in bills.iter() {
            let client_name = app.get_client(bill.client_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unknown Client".to_string());

            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(format!("Bill #{}", bill.id));
                            ui.label("-");
                            ui.label(&client_name);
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
                                    if ui.selectable_value(&mut current_status, BillStatus::Draft, "Draft").clicked() {
                                        status_changes.push((bill.id, BillStatus::Draft));
                                    }
                                    if ui.selectable_value(&mut current_status, BillStatus::Sent, "Sent").clicked() {
                                        status_changes.push((bill.id, BillStatus::Sent));
                                    }
                                    if ui.selectable_value(&mut current_status, BillStatus::Paid, "Paid").clicked() {
                                        status_changes.push((bill.id, BillStatus::Paid));
                                    }
                                    if ui.selectable_value(&mut current_status, BillStatus::Overdue, "Overdue").clicked() {
                                        status_changes.push((bill.id, BillStatus::Overdue));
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
                            bill_to_delete = Some(bill.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            bill_to_edit = Some(bill.clone());
                        }

                        // PDF buttons
                        let pdf_exists = bill.pdf_data.is_some();

                        if pdf_exists {
                            // Save PDF button (green)
                            let save_button = egui::Button::new("💾 Save PDF")
                                .fill(egui::Color32::from_rgb(60, 150, 60));
                            if ui.add(save_button).clicked() {
                                bill_to_save_pdf = Some(bill.id);
                            }

                            // Regenerate PDF button (red)
                            let regen_button = egui::Button::new("🔄 Regenerate")
                                .fill(egui::Color32::from_rgb(180, 60, 60));
                            if ui.add(regen_button).clicked() {
                                bill_to_generate_pdf = Some(bill.id);
                            }
                        } else {
                            // Generate PDF button (default)
                            if ui.button("📄 Generate PDF").clicked() {
                                bill_to_generate_pdf = Some(bill.id);
                            }
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });

    if let Some(id) = bill_to_delete {
        app.delete_bill(id);
    }
    if let Some(bill) = bill_to_edit {
        app.editing_bill = Some(bill);
        app.show_bill_form = true;
    }
    if let Some(bill_id) = bill_to_generate_pdf {
        match app.generate_pdf(bill_id) {
            Ok(_) => {
                println!("PDF generated successfully");
            }
            Err(e) => {
                app.bill_error = Some(format!("Failed to generate PDF: {}", e));
                println!("Failed to generate PDF: {}", e)
            }
        }
    }
    if let Some(bill_id) = bill_to_save_pdf {
        match app.save_pdf_to_file(bill_id) {
            Ok(Some(path)) => {
                println!("PDF saved successfully to: {}", path.display());
                // Open the PDF with xdg-open
                std::process::Command::new("xdg-open")
                    .arg(&path)
                    .spawn()
                    .ok();
            }
            Ok(None) => {
                println!("PDF save cancelled");
            }
            Err(e) => {
                app.bill_error = Some(format!("Failed to save PDF: {}", e));
            }
        }
    }

    // Apply status changes
    for (bill_id, new_status) in status_changes {
        app.update_bill_status(bill_id, new_status);
    }
}

fn show_settings_tab(app: &mut BillManagerApp, ui: &mut egui::Ui) {
    ui.heading("Settings");
    ui.separator();

    ui.add_space(10.0);

    let mut settings_changed = false;

    ui.group(|ui| {
        ui.strong("Your Business Information");
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Company Name:");
            if ui.text_edit_singleline(&mut app.creditor_address.name).changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Street:");
            let mut street = app.creditor_address.street.clone().unwrap_or_default();
            let response = ui.text_edit_singleline(&mut street);
            app.creditor_address.street = Some(street);
            if response.changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Building Number:");
            let mut building = app.creditor_address.building_number.clone().unwrap_or_default();
            let response = ui.text_edit_singleline(&mut building);
            app.creditor_address.building_number = Some(building);
            if response.changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Postal Code:");
            if ui.text_edit_singleline(&mut app.creditor_address.postal_code).changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("City:");
            if ui.text_edit_singleline(&mut app.creditor_address.city).changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Country:");
            if ui.text_edit_singleline(&mut app.creditor_address.country).changed() {
                settings_changed = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Default IBAN:");
            if ui.text_edit_singleline(&mut app.default_iban).changed() {
                settings_changed = true;
            }

            // Show validation status
            if !app.default_iban.is_empty() {
                if validate_iban(&app.default_iban) {
                    ui.colored_label(egui::Color32::from_rgb(60, 150, 60), "✓ Valid");
                } else {
                    ui.colored_label(egui::Color32::from_rgb(180, 60, 60), "✗ Invalid IBAN");
                }
            }
        });
    });

    if settings_changed {
        app.save_settings();
    }
}

fn show_client_form_window(app: &mut BillManagerApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Client Details")
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            if let Some(client) = &mut app.editing_client {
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
                    let mut street = client.address.street.clone().unwrap_or_default();
                    ui.text_edit_singleline(&mut street);
                    client.address.street = Some(street);
                });

                ui.horizontal(|ui| {
                    ui.label("Building Number:");
                    let mut building = client.address.building_number.clone().unwrap_or_default();
                    ui.text_edit_singleline(&mut building);
                    client.address.building_number = Some(building);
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
                    let mut street = client.billing_address.street.clone().unwrap_or_default();
                    ui.text_edit_singleline(&mut street);
                    client.billing_address.street = Some(street);
                });

                ui.horizontal(|ui| {
                    ui.label("Building Number:");
                    let mut building = client.billing_address.building_number.clone().unwrap_or_default();
                    ui.text_edit_singleline(&mut building);
                    client.billing_address.building_number = Some(building);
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
                        let client = app.editing_client.take().unwrap();
                        if client.id == 0 {
                            app.add_client(client);
                        } else {
                            app.update_client(client);
                        }
                        app.show_client_form = false;
                    }

                    if ui.button("❌ Cancel").clicked() {
                        app.editing_client = None;
                        app.show_client_form = false;
                    }
                });
            }
        });

    if !open {
        app.editing_client = None;
        app.show_client_form = false;
    }
}

fn show_bill_form_window(app: &mut BillManagerApp, ctx: &egui::Context) {
    let mut open = true;
    let mut save_bill = false;
    let mut cancel_bill = false;

    // Get data before borrowing mutably
    let client_name = if let Some(bill) = &app.editing_bill {
        app.get_client(bill.client_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Select Client".to_string())
    } else {
        "Select Client".to_string()
    };
    let clients = app.clients.clone();
    let item_templates = app.item_templates.clone();

    egui::Window::new("Bill Details")
        .open(&mut open)
        .resizable(true)
        .default_width(600.0)
        .show(ctx, |ui| {
            if let Some(bill) = &mut app.editing_bill {

                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Display error message if present
                    if let Some(error) = &app.bill_error {
                        ui.colored_label(egui::Color32::RED, error);
                        ui.separator();
                    }

                    ui.horizontal(|ui| {
                        ui.label("Client:");
                        egui::ComboBox::from_id_salt("client_select")
                            .selected_text(&client_name)
                            .show_ui(ui, |ui| {
                                for client in &clients {
                                    if ui.selectable_value(
                                        &mut bill.client_id,
                                        client.id,
                                        &client.name,
                                    ).clicked() {
                                        // Clear error when client is selected
                                        app.bill_error = None;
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
                            let bill_id = if bill.id == 0 { app.next_bill_id } else { bill.id };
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
                                ui.selectable_value(
                                    &mut bill.status,
                                    BillStatus::Overdue,
                                    "Overdue",
                                );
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
                                        for template in &item_templates {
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

                        if !item_templates.is_empty() {
                            egui::ComboBox::from_id_salt("add_from_template")
                                .selected_text("📋 Add from Template")
                                .show_ui(ui, |ui| {
                                    for template in &item_templates {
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
                            save_bill = true;
                        }

                        if ui.button("❌ Cancel").clicked() {
                            cancel_bill = true;
                        }
                    });
                });
            }
        });

    if save_bill {
        let bill = app.editing_bill.as_ref().unwrap();

        // Validate that a client is selected
        if bill.client_id == 0 || app.get_client(bill.client_id).is_none() {
            // Show error message - keep the bill form open
            app.bill_error = Some("Please select a client before saving the bill.".to_string());
        } else if !bill.iban.is_empty() && !validate_iban(&bill.iban) {
            // Validate IBAN if provided
            app.bill_error = Some("Invalid IBAN format. Please correct the IBAN before saving.".to_string());
        } else {
            // Valid client selected and IBAN is valid, proceed with save
            app.bill_error = None;
            let bill = app.editing_bill.take().unwrap();
            if bill.id == 0 {
                app.add_bill(bill);
            } else {
                app.update_bill(bill);
            }
            app.show_bill_form = false;
        }
    }

    if cancel_bill || !open {
        app.editing_bill = None;
        app.show_bill_form = false;
        app.bill_error = None;
    }
}

fn show_item_templates_tab(app: &mut BillManagerApp, ui: &mut egui::Ui) {
    ui.heading("Item Templates");
    ui.separator();

    if ui.button("➕ Add Template").clicked() {
        app.editing_template = Some(ItemTemplate::default());
        app.show_template_form = true;
    }

    ui.add_space(10.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for template in app.item_templates.clone().iter() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.strong(&template.item_type);
                        if !template.unit.is_empty() {
                            ui.label(format!("CHF {:.2} / {}", template.unit_price, template.unit));
                        } else {
                            ui.label(format!("CHF {:.2}", template.unit_price));
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("🗑 Delete").clicked() {
                            app.delete_item_template(template.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            app.editing_template = Some(template.clone());
                            app.show_template_form = true;
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });
}

fn show_template_form_window(app: &mut BillManagerApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Item Template")
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            if let Some(template) = &mut app.editing_template {
                ui.horizontal(|ui| {
                    ui.label("Type:");
                    ui.text_edit_singleline(&mut template.item_type);
                });

                ui.horizontal(|ui| {
                    ui.label("Unit:");
                    ui.text_edit_singleline(&mut template.unit);
                });

                ui.horizontal(|ui| {
                    ui.label("Unit Price:");
                    ui.add(egui::DragValue::new(&mut template.unit_price).speed(0.1).prefix("CHF "));
                });

                ui.separator();

                ui.horizontal(|ui| {
                    if ui.button("💾 Save").clicked() {
                        let template = app.editing_template.take().unwrap();
                        if template.id == 0 {
                            app.add_item_template(template);
                        } else {
                            app.update_item_template(template);
                        }
                        app.show_template_form = false;
                    }

                    if ui.button("❌ Cancel").clicked() {
                        app.editing_template = None;
                        app.show_template_form = false;
                    }
                });
            }
        });

    if !open {
        app.editing_template = None;
        app.show_template_form = false;
    }
}
