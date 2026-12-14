# bill-data-integrity Specification

## Purpose

Keeps a bill's stored content independent of later changes to item templates and clients, and keeps references between clients, bills, items and templates consistent, including in databases created by earlier versions.

## Requirements

### Requirement: Bill items keep their own values
Each bill item SHALL store its item type, unit price and unit. Choosing an item template in the bill form SHALL copy these values into the item. A bill's items and total SHALL be computed from the stored item values only.

#### Scenario: Template price changes
- **GIVEN** a bill with an item created from template "Beratung" at 150.00
- **WHEN** the user changes the template's unit price to 160.00
- **THEN** the bill's item still shows 150.00 and the bill's total is unchanged

#### Scenario: Re-select the template in a draft
- **GIVEN** a Draft bill with an item from template "Beratung" at 150.00, and the template now at 160.00
- **WHEN** the user selects "Beratung" again for that item and saves
- **THEN** the item shows 160.00

### Requirement: Deleting a template does not change bills
Item templates SHALL always be deletable. Deleting a template SHALL NOT remove or change any bill item; items created from it SHALL keep their values and no longer refer to a template.

#### Scenario: Delete a template in use
- **GIVEN** a bill with an item created from template "Beratung"
- **WHEN** the user deletes the template "Beratung"
- **THEN** the bill still contains the item with its type, unit price and unit
- **AND** the bill's total is unchanged

### Requirement: Items without a chosen template are not stored
When a bill is saved, items for which no template was ever chosen (empty item type) SHALL NOT be stored. Items that came from a template that was deleted later SHALL be stored unchanged.

#### Scenario: Blank item
- **GIVEN** the bill form has one item from a template and one empty item
- **WHEN** the user saves the bill
- **THEN** only the item from the template is stored

### Requirement: Clients with bills cannot be deleted
The system SHALL NOT delete a client that has at least one bill, in any status. The failure SHALL be reported with a message naming the client and the number of its bills. A client without bills SHALL be deletable.

#### Scenario: Delete a client with bills
- **GIVEN** client "Muster AG" has 3 bills
- **WHEN** the user deletes "Muster AG"
- **THEN** the client is not deleted
- **AND** an error says that "Muster AG" still has 3 bills

#### Scenario: Delete a client without bills
- **GIVEN** a client without bills
- **WHEN** the user deletes the client
- **THEN** the client is removed

### Requirement: References between records are enforced
The database SHALL enforce that every bill refers to an existing client, every bill item to an existing bill, and every item's template link either to an existing template or to none. A write that would break this SHALL fail without changing the database.

#### Scenario: Write with a missing client
- **WHEN** a bill is saved that refers to a client id that does not exist
- **THEN** the save fails and the database is unchanged

### Requirement: Existing databases are upgraded without data loss
Opening a database created by an earlier version SHALL upgrade it so that every existing bill item stores the item type, unit price and unit of the template it referred to at the time of the upgrade, with its quantity and note unchanged. Items whose template no longer exists SHALL be kept with item type "(deleted template)", unit price 0.00 and an empty unit. Bills, their references, statuses and stored PDFs SHALL be unchanged by the upgrade.

#### Scenario: Upgrade copies template values
- **GIVEN** a database from an earlier version with a bill item referring to template "Beratung" at 150.00 per "h"
- **WHEN** the database is opened
- **THEN** the item stores type "Beratung", unit price 150.00 and unit "h"
- **AND** changing the template afterwards does not change the item

#### Scenario: Upgrade keeps items of deleted templates
- **GIVEN** a database from an earlier version with a bill item whose template was deleted
- **WHEN** the database is opened
- **THEN** the bill shows the item as "(deleted template)" at 0.00 with its quantity and note

#### Scenario: Existing bills keep their status and reference
- **GIVEN** a database from an earlier version with a Paid bill
- **WHEN** the database is opened
- **THEN** the bill is still Paid with the same reference and stored PDF
