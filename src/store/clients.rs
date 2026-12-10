use diesel::prelude::*;
use std::error::Error;

use crate::domain::{Address, Client};

use super::models::{ClientDb, NewClient};
use super::schema::clients;
use super::Database;

impl Database {
    pub fn save_client(&self, client: &Client) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        if client.id == 0 {
            // Insert new client
            let new_client = NewClient {
                name: client.name.clone(),
                email: client.email.clone(),
                phone: client.phone.clone(),
                address_name: client.address.name.clone(),
                address_street: client.address.street.clone(),
                address_building_number: client.address.building_number.clone(),
                address_postal_code: client.address.postal_code.clone(),
                address_city: client.address.city.clone(),
                address_country: client.address.country.clone(),
                billing_address_name: Some(client.billing_address.name.clone()),
                billing_address_street: client.billing_address.street.clone(),
                billing_address_building_number: client.billing_address.building_number.clone(),
                billing_address_postal_code: Some(client.billing_address.postal_code.clone()),
                billing_address_city: Some(client.billing_address.city.clone()),
                billing_address_country: Some(client.billing_address.country.clone()),
            };

            let id = diesel::insert_into(clients::table)
                .values(&new_client)
                .returning(clients::id)
                .get_result::<i32>(&mut conn)?;

            Ok(id as u64)
        } else {
            // Update existing client
            let client_db = ClientDb {
                id: client.id as i32,
                name: client.name.clone(),
                email: client.email.clone(),
                phone: client.phone.clone(),
                address_name: client.address.name.clone(),
                address_street: client.address.street.clone(),
                address_building_number: client.address.building_number.clone(),
                address_postal_code: client.address.postal_code.clone(),
                address_city: client.address.city.clone(),
                address_country: client.address.country.clone(),
                billing_address_name: Some(client.billing_address.name.clone()),
                billing_address_street: client.billing_address.street.clone(),
                billing_address_building_number: client.billing_address.building_number.clone(),
                billing_address_postal_code: Some(client.billing_address.postal_code.clone()),
                billing_address_city: Some(client.billing_address.city.clone()),
                billing_address_country: Some(client.billing_address.country.clone()),
            };

            diesel::update(clients::table.filter(clients::id.eq(client.id as i32)))
                .set(&client_db)
                .execute(&mut conn)?;

            Ok(client.id)
        }
    }

    pub fn get_all_clients(&self) -> Result<Vec<Client>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let clients_db: Vec<ClientDb> = clients::table
            .order(clients::name.asc())
            .load::<ClientDb>(&mut conn)?;

        let clients = clients_db.into_iter().map(|c| {
            let billing_address = if c.billing_address_name.is_some()
                && c.billing_address_postal_code.is_some()
                && c.billing_address_city.is_some()
                && c.billing_address_country.is_some() {
                Address {
                    name: c.billing_address_name.unwrap(),
                    street: c.billing_address_street.clone(),
                    building_number: c.billing_address_building_number.clone(),
                    postal_code: c.billing_address_postal_code.unwrap(),
                    city: c.billing_address_city.unwrap(),
                    country: c.billing_address_country.unwrap(),
                }
            } else {
                // Use regular address as billing address for backward compatibility
                Address {
                    name: c.address_name.clone(),
                    street: c.address_street.clone(),
                    building_number: c.address_building_number.clone(),
                    postal_code: c.address_postal_code.clone(),
                    city: c.address_city.clone(),
                    country: c.address_country.clone(),
                }
            };

            Client {
                id: c.id as u64,
                name: c.name,
                email: c.email,
                phone: c.phone,
                address: Address {
                    name: c.address_name,
                    street: c.address_street,
                    building_number: c.address_building_number,
                    postal_code: c.address_postal_code,
                    city: c.address_city,
                    country: c.address_country,
                },
                billing_address,
            }
        }).collect();

        Ok(clients)
    }

    pub fn delete_client(&self, id: u64) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::delete(clients::table.filter(clients::id.eq(id as i32)))
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_next_client_id(&self) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let max_id: Option<Option<i32>> = clients::table
            .select(diesel::dsl::max(clients::id))
            .first(&mut conn)
            .optional()?;

        Ok((max_id.flatten().unwrap_or(0) + 1) as u64)
    }
}
