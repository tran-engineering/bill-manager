use serde::{Deserialize, Serialize};

use super::Address;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: u64,
    pub name: String,
    pub address: Address,
    pub billing_address: Address,
    pub email: String,
    pub phone: String,
}

impl Default for Client {
    fn default() -> Self {
        let default_address = Address::new(
            String::new(),
            Some(String::new()),
            Some(String::new()),
            String::new(),
            String::new(),
            "CH".to_string(),
        );
        Self {
            id: 0,
            name: String::new(),
            address: default_address.clone(),
            billing_address: default_address,
            email: String::new(),
            phone: String::new(),
        }
    }
}
