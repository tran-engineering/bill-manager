use diesel::prelude::*;
use std::error::Error;

use crate::domain::ItemTemplate;

use super::models::{ItemTemplateDb, NewItemTemplate};
use super::schema::item_templates;
use super::Database;

impl Database {
    pub fn save_item_template(&self, template: &ItemTemplate) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        if template.id == 0 {
            // Insert new template
            let new_template = NewItemTemplate {
                item_type: template.item_type.clone(),
                unit_price: template.unit_price,
                unit: template.unit.clone(),
            };

            let id = diesel::insert_into(item_templates::table)
                .values(&new_template)
                .returning(item_templates::id)
                .get_result::<i32>(&mut conn)?;

            Ok(id as u64)
        } else {
            // Update existing template
            let template_db = ItemTemplateDb {
                id: template.id as i32,
                item_type: template.item_type.clone(),
                unit_price: template.unit_price,
                unit: template.unit.clone(),
            };

            diesel::update(item_templates::table.filter(item_templates::id.eq(template.id as i32)))
                .set(&template_db)
                .execute(&mut conn)?;

            Ok(template.id)
        }
    }

    pub fn get_all_item_templates(&self) -> Result<Vec<ItemTemplate>, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let templates_db: Vec<ItemTemplateDb> = item_templates::table
            .order(item_templates::item_type.asc())
            .load::<ItemTemplateDb>(&mut conn)?;

        let templates = templates_db.into_iter().map(|t| {
            ItemTemplate {
                id: t.id as u64,
                item_type: t.item_type,
                unit_price: t.unit_price,
                unit: t.unit,
            }
        }).collect();

        Ok(templates)
    }

    pub fn delete_item_template(&self, id: u64) -> Result<(), Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        diesel::delete(item_templates::table.filter(item_templates::id.eq(id as i32)))
            .execute(&mut conn)?;

        Ok(())
    }

    pub fn get_next_template_id(&self) -> Result<u64, Box<dyn Error>> {
        let mut conn = self.get_conn()?;

        let max_id: Option<Option<i32>> = item_templates::table
            .select(diesel::dsl::max(item_templates::id))
            .first(&mut conn)
            .optional()?;

        Ok((max_id.flatten().unwrap_or(0) + 1) as u64)
    }
}
