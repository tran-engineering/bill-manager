# bill-lifecycle Specification

## Purpose

Defines the states a bill goes through, from an editable draft to an issued invoice that can no longer change, and the actions allowed in each state, so invoices sent to customers stay exactly as they were sent.

## Requirements

### Requirement: Bill statuses
A bill SHALL have one of the statuses Draft, Sent, Paid, Overdue or Cancelled. A new bill SHALL start as Draft. Sent, Paid, Overdue and Cancelled bills are called locked.

#### Scenario: New bill
- **WHEN** the user saves a new bill
- **THEN** the bill is stored with status Draft

### Requirement: Draft bills are editable
While a bill is Draft, the user SHALL be able to edit all of its fields except its reference, including adding, changing and removing items, and to generate its PDF any number of times.

#### Scenario: Add an item to a draft
- **GIVEN** a Draft bill with one item
- **WHEN** the user adds a second item and saves
- **THEN** the bill is stored with both items and is still Draft

### Requirement: Sending generates the PDF and locks the bill
When the user changes a Draft bill to Sent, the system SHALL generate the bill's PDF from the current data, store it and set the status to Sent in one step. If generating or storing the PDF fails, the bill SHALL stay Draft with its previous PDF, and the failure SHALL be reported.

#### Scenario: Send a draft
- **WHEN** the user changes a Draft bill to Sent
- **THEN** a newly generated PDF is stored for the bill
- **AND** the bill's status is Sent

#### Scenario: PDF generation fails while sending
- **GIVEN** the bill's PDF cannot be generated (for example the QR bill package is missing)
- **WHEN** the user changes the bill to Sent
- **THEN** the bill stays Draft
- **AND** an error is reported

### Requirement: Locked bills cannot change
For a locked bill, the system SHALL NOT allow editing any of its fields or items, regenerating its PDF, or deleting it. Saving its existing PDF to a file SHALL remain possible.

#### Scenario: Edit a sent bill
- **GIVEN** a Sent bill
- **WHEN** the user looks at the bill in the bill list
- **THEN** no action to edit, regenerate or delete it is available
- **AND** saving its PDF to a file is available

#### Scenario: Changed client data does not reach a locked bill
- **GIVEN** a Sent bill whose PDF shows the client's address
- **WHEN** the user changes that client's address
- **THEN** the Sent bill's stored PDF is unchanged

### Requirement: Allowed status changes
The system SHALL allow only these status changes: Draft to Sent (as described in "Sending generates the PDF and locks the bill"); any change between Sent, Paid and Overdue; and Sent, Paid or Overdue to Cancelled. Cancelled SHALL be final, and no status SHALL change back to Draft. The status SHALL NOT be editable in the bill form.

#### Scenario: Mark as paid
- **GIVEN** a Sent bill
- **WHEN** the user changes its status to Paid
- **THEN** the bill is Paid and still locked

#### Scenario: No way back to draft
- **GIVEN** a Sent bill
- **WHEN** the user opens the status choices of the bill
- **THEN** Draft is not offered

#### Scenario: Cancelled is final
- **GIVEN** a Cancelled bill
- **WHEN** the user opens the status choices of the bill
- **THEN** no other status is offered

#### Scenario: Draft cannot skip to paid
- **GIVEN** a Draft bill
- **WHEN** the user opens the status choices of the bill
- **THEN** only Sent is offered

### Requirement: Cancelled bills are kept
Cancelling a bill SHALL keep the bill and its stored PDF. A Cancelled bill SHALL stay visible in the bill list, marked as cancelled.

#### Scenario: Cancel a sent bill
- **GIVEN** a Sent bill with a stored PDF
- **WHEN** the user changes its status to Cancelled
- **THEN** the bill is shown as Cancelled
- **AND** its PDF can still be saved to a file

### Requirement: Duplicate a bill
For a bill in any status, the user SHALL be able to duplicate it. Duplicating SHALL open a new Draft bill in the bill form, pre-filled with the original's client, items (type, unit price, unit, quantity, note), IBAN and notes, with today's date and a due date that keeps the original's number of days between date and due date. Nothing SHALL be stored until the user saves it, and the saved duplicate SHALL get its own new reference.

#### Scenario: Duplicate and save
- **GIVEN** a Sent bill dated 2026-11-01, due 2026-12-01, with two items
- **WHEN** the user duplicates it on 2026-12-11 and saves the form
- **THEN** a new Draft bill exists with the same client, items, IBAN and notes
- **AND** its date is 2026-12-11 and its due date is 2027-01-10
- **AND** its reference differs from the original's

#### Scenario: Duplicate and cancel
- **WHEN** the user duplicates a bill and cancels the form
- **THEN** no new bill is stored

### Requirement: References are assigned automatically
When a new bill is first saved, the system SHALL assign its creditor reference (ISO 11649) from the bill's stored id, its client and the bill date's year, as part of the same save. The reference SHALL NOT be editable by the user. References of existing bills SHALL be kept as they are.

#### Scenario: New bill gets its reference on save
- **WHEN** the user saves a new bill
- **THEN** the stored bill has a reference derived from its own id
- **AND** two bills saved one after the other have different references

#### Scenario: Reference is read-only
- **WHEN** the user edits a Draft bill
- **THEN** the reference is shown but cannot be changed

### Requirement: Only draft bills can be deleted
The user SHALL be able to delete Draft bills, together with their items. Locked bills SHALL NOT be deletable; they are cancelled instead.

#### Scenario: Delete a draft
- **WHEN** the user deletes a Draft bill
- **THEN** the bill and its items are removed

#### Scenario: Delete a paid bill
- **GIVEN** a Paid bill
- **THEN** no delete action is offered for it
