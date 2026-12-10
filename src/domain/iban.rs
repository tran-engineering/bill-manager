use iban::Iban;

pub fn validate_iban(iban_str: &str) -> bool {
    // Remove spaces and convert to uppercase for validation
    let cleaned = iban_str.replace(" ", "").to_uppercase();

    // Check if empty
    if cleaned.is_empty() {
        return false;
    }

    // Try to parse as IBAN
    cleaned.parse::<Iban>().is_ok()
}
