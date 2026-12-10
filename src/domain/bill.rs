use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItem {
    pub item_template_id: u64,
    pub item_type: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub unit: String,
    pub note: String,
}

impl BillItem {
    pub fn total(&self) -> f64 {
        self.quantity * self.unit_price
    }
}

impl Default for BillItem {
    fn default() -> Self {
        Self {
            item_template_id: 0,
            item_type: String::new(),
            quantity: 1.0,
            unit_price: 0.0,
            unit: String::new(),
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bill {
    pub id: u64,
    pub client_id: u64,
    pub date: DateTime<Local>,
    pub due_date: DateTime<Local>,
    pub items: Vec<BillItem>,
    pub reference: String,
    pub iban: String,
    pub notes: String,
    pub status: BillStatus,
    #[serde(skip)]
    pub pdf_data: Option<Vec<u8>>,
    pub pdf_created_at: Option<DateTime<Local>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BillStatus {
    Draft,
    Sent,
    Paid,
    Overdue,
}

impl std::fmt::Display for BillStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BillStatus::Draft => write!(f, "Draft"),
            BillStatus::Sent => write!(f, "Sent"),
            BillStatus::Paid => write!(f, "Paid"),
            BillStatus::Overdue => write!(f, "Overdue"),
        }
    }
}

impl Bill {
    pub fn total(&self) -> f64 {
        self.items.iter().map(|item| item.total()).sum()
    }
}

impl Default for Bill {
    fn default() -> Self {
        let now = Local::now();
        let due_date = now + chrono::Duration::days(30);

        Self {
            id: 0,
            client_id: 0,
            date: now,
            due_date,
            items: vec![BillItem::default()],
            reference: String::new(),
            iban: String::new(),
            notes: String::new(),
            status: BillStatus::Draft,
            pdf_data: None,
            pdf_created_at: None,
        }
    }
}
