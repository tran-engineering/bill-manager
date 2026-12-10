use eframe::egui;

use crate::domain::ItemTemplate;

use super::{Form, WorkspaceView};

pub(super) fn show_tab(view: &mut WorkspaceView, ui: &mut egui::Ui) {
    ui.heading("Item Templates");
    ui.separator();

    if ui.button("➕ Add Template").clicked() {
        view.template_form = Some(Form::new(ItemTemplate::default()));
    }

    ui.add_space(10.0);

    let mut to_delete: Option<u64> = None;
    let mut to_edit: Option<ItemTemplate> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for template in view.ws.item_templates() {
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
                            to_delete = Some(template.id);
                        }
                        if ui.button("✏ Edit").clicked() {
                            to_edit = Some(template.clone());
                        }
                    });
                });
            });
            ui.add_space(5.0);
        }
    });

    if let Some(id) = to_delete {
        let result = view.ws.delete_item_template(id);
        view.report(result);
    }
    if let Some(template) = to_edit {
        view.template_form = Some(Form::new(template));
    }
}

pub(super) fn show_form(view: &mut WorkspaceView, ctx: &egui::Context) {
    let Some(form) = &mut view.template_form else { return };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;

    egui::Window::new("Item Template")
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            let template = &mut form.value;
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
                    save = true;
                }
                if ui.button("❌ Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if save {
        let template = form.value.clone();
        let result = if template.id == 0 {
            view.ws.add_item_template(template).map(|_| ())
        } else {
            view.ws.update_item_template(template)
        };
        match result {
            Ok(()) => view.template_form = None,
            Err(e) => view.toasts.push_error(e),
        }
    } else if cancel || !open {
        view.template_form = None;
    }
}
