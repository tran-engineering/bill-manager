use diesel::prelude::*;
use std::error::Error;

use crate::domain::Address;

use super::models::Setting;
use super::schema::settings;
use super::Database;

impl Database {
    pub fn save_setting(&self, key: &str, value: &str) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::replace_into(settings::table)
            .values(&Setting {
                key: key.to_string(),
                value: value.to_string(),
            })
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let result = settings::table
            .filter(settings::key.eq(key))
            .select(settings::value)
            .first::<String>(&mut conn)
            .optional()?;

        Ok(result)
    }

    pub fn save_creditor_address(&self, address: &Address) -> Result<(), Box<dyn Error>> {
        let json = serde_json::to_string(address)?;
        self.save_setting("creditor_address", &json)
    }

    pub fn get_creditor_address(&self) -> Result<Option<Address>, Box<dyn Error>> {
        if let Some(json) = self.get_setting("creditor_address")? {
            let address: Address = serde_json::from_str(&json)?;
            Ok(Some(address))
        } else {
            Ok(None)
        }
    }

    pub fn save_default_iban(&self, iban: &str) -> Result<(), Box<dyn Error>> {
        self.save_setting("default_iban", iban)
    }

    pub fn get_default_iban(&self) -> Result<Option<String>, Box<dyn Error>> {
        self.get_setting("default_iban")
    }
}
