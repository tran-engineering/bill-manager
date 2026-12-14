-- Bill items store their own type, unit price and unit, copied from the template
-- they were created from. The template link becomes optional and is cleared
-- when the template is deleted. See change bill-lifecycle-integrity.
CREATE TABLE bill_items_new (
    id INTEGER PRIMARY KEY NOT NULL,
    bill_id INTEGER NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    item_template_id INTEGER REFERENCES item_templates(id) ON DELETE SET NULL,
    item_type TEXT NOT NULL,
    unit_price REAL NOT NULL,
    unit TEXT NOT NULL,
    quantity REAL NOT NULL DEFAULT 1.0,
    note TEXT NOT NULL DEFAULT ''
);

-- Copy the current template values. Items whose template was already deleted
-- are kept as "(deleted template)" at 0.00 (t.id is NULL for them). Items of
-- bills that no longer exist cannot be reached and are dropped.
INSERT INTO bill_items_new (id, bill_id, item_template_id, item_type, unit_price, unit, quantity, note)
SELECT i.id,
       i.bill_id,
       t.id,
       COALESCE(t.item_type, '(deleted template)'),
       COALESCE(t.unit_price, 0.0),
       COALESCE(t.unit, ''),
       i.quantity,
       i.note
FROM bill_items i
LEFT JOIN item_templates t ON t.id = i.item_template_id
WHERE i.bill_id IN (SELECT id FROM bills);

DROP TABLE bill_items;
ALTER TABLE bill_items_new RENAME TO bill_items;
