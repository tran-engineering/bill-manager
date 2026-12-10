use eframe::egui;

use crate::domain::validate_iban;

use super::WorkspaceView;

/// Edits the settings buffer and stores it on every change, as before. If
/// storing fails, the typed text stays in the field and an error toast is shown
/// (identical errors are merged, so typing does not stack toasts).
pub(super) fn show_tab(view: &mut WorkspaceView, ui: &mut egui::Ui) {
    ui.heading("Settings");
    ui.separator();

    ui.add_space(10.0);

    let mut changed = false;
    let form = &mut view.settings;

    ui.group(|ui| {
        ui.strong("Your Business Information");
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Company Name:");
            changed |= ui.text_edit_singleline(&mut form.address.name).changed();
        });

        ui.horizontal(|ui| {
            ui.label("Street:");
            let mut street = form.address.street.clone().unwrap_or_default();
            changed |= ui.text_edit_singleline(&mut street).changed();
            form.address.street = Some(street);
        });

        ui.horizontal(|ui| {
            ui.label("Building Number:");
            let mut building = form.address.building_number.clone().unwrap_or_default();
            changed |= ui.text_edit_singleline(&mut building).changed();
            form.address.building_number = Some(building);
        });

        ui.horizontal(|ui| {
            ui.label("Postal Code:");
            changed |= ui.text_edit_singleline(&mut form.address.postal_code).changed();
        });

        ui.horizontal(|ui| {
            ui.label("City:");
            changed |= ui.text_edit_singleline(&mut form.address.city).changed();
        });

        ui.horizontal(|ui| {
            ui.label("Country:");
            changed |= ui.text_edit_singleline(&mut form.address.country).changed();
        });

        ui.horizontal(|ui| {
            ui.label("Default IBAN:");
            changed |= ui.text_edit_singleline(&mut form.iban).changed();

            // Show validation status
            if !form.iban.is_empty() {
                if validate_iban(&form.iban) {
                    ui.colored_label(egui::Color32::from_rgb(60, 150, 60), "✓ Valid");
                } else {
                    ui.colored_label(egui::Color32::from_rgb(180, 60, 60), "✗ Invalid IBAN");
                }
            }
        });
    });

    if changed {
        let result = view.ws.save_settings(&view.settings.address, &view.settings.iban);
        view.report(result);
    }
}
