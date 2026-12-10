use iso_11649::RfCreditorReference;

use super::Bill;

impl Bill {
    pub fn generate_scor_reference(bill_id: u64, client_id: u64, year: i32) -> String {
        
        // Format: YYYY-CCC-BBBB (year-client-bill) without separators for calculation
        // We'll add separators for display
        let base = format!("{:04}Y{:03}K{:04}", year, (client_id+420) % 1000, (bill_id+4200) % 10000);
        let rf = RfCreditorReference::new(base.as_str());
        

        // Calculate ISO 11649 check digits for SCOR
        rf.to_string()
    }
}
