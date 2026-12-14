-- Back to items that only reference a template. Copied values are lost, and
-- items without a template link cannot be represented and are dropped.
CREATE TABLE bill_items_old (
    id INTEGER PRIMARY KEY NOT NULL,
    bill_id INTEGER NOT NULL,
    item_template_id INTEGER NOT NULL,
    quantity REAL NOT NULL DEFAULT 1.0,
    note TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (bill_id) REFERENCES bills(id) ON DELETE CASCADE,
    FOREIGN KEY (item_template_id) REFERENCES item_templates(id)
);

INSERT INTO bill_items_old (id, bill_id, item_template_id, quantity, note)
SELECT id, bill_id, item_template_id, quantity, note
FROM bill_items
WHERE item_template_id IS NOT NULL;

DROP TABLE bill_items;
ALTER TABLE bill_items_old RENAME TO bill_items;
