use std::collections::HashMap;
use std::fs;

use crate::app::{Bill, Client};
use crate::types::Address;

use text_placeholder::Template;

use crate::pdf::TypstWorld;

pub fn generate_bill_pdf(
    world: &TypstWorld,
    bill: &Bill,
    client: &Client,
    creditor: &Address,
) -> Result<Vec<u8>, String> {
    let typst_content = create_typst_invoice(bill, client, creditor);

    world
        .compile_pdf(typst_content.as_bytes())
        .map_err(|e| format!("PDF generation failed: {e}"))
}

/// Escapes free text for use inside a Typst string literal (`"..."`), so
/// characters with markup meaning (`#`, `*`, `[`, ...) are shown as typed.
fn typst_string_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Template variables `<prefix>-name`, `-street`, `-building`,
/// `-postal-code`, `-city` and `-country`, escaped for Typst string literals.
fn address_vars(prefix: &str, name: &str, address: &Address) -> Vec<(String, String)> {
    [
        ("name", name),
        ("street", address.street.as_deref().unwrap_or("")),
        ("building", address.building_number.as_deref().unwrap_or("")),
        ("postal-code", address.postal_code.as_str()),
        ("city", address.city.as_str()),
        ("country", address.country.as_str()),
    ]
    .into_iter()
    .map(|(field, value)| (format!("{prefix}-{field}"), typst_string_literal(value)))
    .collect()
}

fn create_typst_invoice(bill: &Bill, client: &Client, creditor: &Address) -> String {
    let template_str = fs::read_to_string("templates/qr_bill.tpl").unwrap();

    let tpl = Template::new(&template_str);

    let amount_str = bill.total().to_string();
    let table_rows = (bill.items.len() + 1).to_string();

    let mut table_contents = bill.items.iter().fold(String::new(), |mut all, item| {
        if !all.is_empty() {
            all.push_str(", ");
        }
        all.push_str(&format!(
            "[{}], [{}], [{}], [{:.2}], [{:.2}]",
            item.note,
            item.item_type,
            if item.unit.is_empty() {
                format!("{:.2}", item.quantity)
            } else {
                format!("{:.2} ({})", item.quantity, item.unit)
            },
            item.unit_price,
            item.total()
        ));
        all
    });

    table_contents.push_str(&format!(
        ", table.cell(colspan: 4)[*Zu unseren Gunsten*], [{:.2}]",
        bill.total()
    ));

    let notes = typst_string_literal(&bill.notes);

    let additional_info = &format!("Zahlbar bis {}", bill.due_date.format("%d.%m.%Y"));

    // Address parts are placed inside Typst string literals in the template,
    // so they are escaped like the notes.
    let mut addresses: Vec<(String, String)> = Vec::new();
    addresses.extend(address_vars("creditor", &creditor.name, creditor));
    addresses.extend(address_vars("client", &client.name, &client.address));
    addresses.extend(address_vars(
        "debtor",
        &client.billing_address.name,
        &client.billing_address,
    ));

    let mut vars: HashMap<&str, &str> = HashMap::from([
        ("account", bill.iban.as_str()),
        ("amount", amount_str.as_str()),
        ("currency", "CHF"),
        ("reference-type", "SCOR"),
        ("reference", bill.reference.as_str()),
        ("additional-info", additional_info.as_str()),
        ("table-contents", table_contents.as_str()),
        ("table-rows", table_rows.as_str()),
        ("notes", notes.as_str()),
    ]);
    vars.extend(addresses.iter().map(|(k, v)| (k.as_str(), v.as_str())));

    tpl.fill_with_hashmap(&vars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::BillItem;

    fn address(name: &str) -> Address {
        Address::new(
            name.to_string(),
            Some("Bahnhofstrasse".to_string()),
            Some("1".to_string()),
            "8001".to_string(),
            "Zürich".to_string(),
            "CH".to_string(),
        )
    }

    #[test]
    fn typst_string_literal_escapes_specials() {
        assert_eq!(typst_string_literal("plain #*[]$"), "plain #*[]$");
        assert_eq!(typst_string_literal(r#"a "b" \ c"#), r#"a \"b\" \\ c"#);
        assert_eq!(typst_string_literal("l1\r\nl2\tx"), "l1\\nl2\\tx");
    }

    #[test]
    fn address_vars_are_prefixed_and_escaped() {
        let vars = address_vars("debtor", r#"Muster "Test" AG"#, &address("ignored"));
        assert!(vars.contains(&("debtor-name".into(), r#"Muster \"Test\" AG"#.into())));
        assert!(vars.contains(&("debtor-country".into(), "CH".into())));
        assert_eq!(vars.len(), 6);
    }

    /// Renders a sample bill with the real template. Needs
    /// `@preview/payqr-swiss:0.6.0` in the local Typst package cache.
    #[test]
    #[ignore = "requires @preview/payqr-swiss in the Typst package cache"]
    fn renders_sample_bill_with_real_template() {
        let world = TypstWorld::new("templates");
        let bill = Bill {
            id: 1,
            client_id: 1,
            items: vec![BillItem {
                item_type: "Beratung".to_string(),
                quantity: 2.0,
                unit_price: 150.0,
                unit: "h".to_string(),
                note: "Workshop".to_string(),
                ..BillItem::default()
            }],
            reference: Bill::generate_scor_reference(1, 1, 2026),
            iban: "CH93 0076 2011 6238 5295 7".to_string(),
            notes: "Projekt #42: *dringend* [Q1]\r\nPfad C:\\temp \"quoted\" $5 @ref <x>".to_string(),
            ..Bill::default()
        };
        let client = Client {
            id: 1,
            name: "Muster AG".to_string(),
            address: address("Muster AG"),
            billing_address: address(r#"Muster "Buchhaltung" AG"#),
            ..Client::default()
        };
        let mut creditor = address("Example GmbH");
        creditor.country = "DE".to_string();

        // Twice on the same world: the instance must be reusable.
        for _ in 0..2 {
            let pdf = generate_bill_pdf(&world, &bill, &client, &creditor).unwrap();
            assert!(pdf.starts_with(b"%PDF-"));
        }
        assert!(!std::path::Path::new("typst-debug.typ").exists());
    }
}
