use serde::{Deserialize, Serialize};

use super::BillItem;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemTemplate {
    pub id: u64,
    pub item_type: String,
    pub unit_price: f64,
    pub unit: String,
}

impl ItemTemplate {
    pub fn to_bill_item(&self) -> BillItem {
        BillItem {
            item_template_id: Some(self.id),
            item_type: self.item_type.clone(),
            quantity: 1.0,
            unit_price: self.unit_price,
            unit: self.unit.clone(),
            note: String::new(),
        }
    }
}

impl Default for ItemTemplate {
    fn default() -> Self {
        Self {
            id: 0,
            item_type: String::new(),
            unit_price: 0.0,
            unit: String::new(),
        }
    }
}
