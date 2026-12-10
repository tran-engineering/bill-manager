# action-feedback Specification

## Purpose

Defines how the application reports the outcome of user actions on the open database, so failures are never silent or fatal and successes that are not visible in the window are announced.

## Requirements

### Requirement: Failed actions do not end the application
When an action on the open database fails (saving, updating, deleting, changing a bill's status, generating or exporting a PDF, saving settings), the application SHALL keep running and SHALL report the failure as an error toast in the main window.

#### Scenario: Database write fails
- **GIVEN** a database is open and writing to it fails (for example because its folder has become read-only)
- **WHEN** the user deletes a client
- **THEN** the application keeps running
- **AND** an error toast describes that the client could not be deleted

#### Scenario: Status change fails
- **GIVEN** a database is open and writing to it fails
- **WHEN** the user changes a bill's status
- **THEN** an error toast is shown instead of the failure being ignored

### Requirement: Shown data matches the database after a failed action
When an action fails, the data shown in the window SHALL remain as it was before the action, so the window never shows a change that was not stored.

#### Scenario: Delete fails
- **GIVEN** a client list that contains client "Muster AG"
- **WHEN** deleting "Muster AG" fails
- **THEN** "Muster AG" is still shown in the client list

#### Scenario: Status change fails
- **GIVEN** a bill with status Draft
- **WHEN** changing its status to Sent fails
- **THEN** the bill is still shown with status Draft

### Requirement: Error toasts stay until dismissed
An error toast SHALL stay visible until the user dismisses it. It SHALL NOT disappear on its own.

#### Scenario: Error toast remains
- **GIVEN** an error toast is shown
- **WHEN** the user keeps working without dismissing it
- **THEN** the toast remains visible

#### Scenario: Dismiss
- **WHEN** the user dismisses an error toast
- **THEN** it is no longer shown

### Requirement: Repeated identical errors are merged
When an error occurs whose message is identical to an error toast that is still shown, the system SHALL NOT add a second toast. It SHALL instead show on the existing toast how many times the error occurred.

#### Scenario: Settings save fails while typing
- **GIVEN** saving settings fails
- **WHEN** the user types six characters into a settings field
- **THEN** exactly one error toast is shown for that failure
- **AND** it indicates that the error occurred six times

#### Scenario: Different messages
- **WHEN** two failures with different messages occur
- **THEN** two error toasts are shown

### Requirement: Failed form saves keep the user's input
When saving a client, bill or item template form fails, the form SHALL stay open with the values the user entered, and the failure SHALL be reported as an error toast.

#### Scenario: Bill save fails
- **GIVEN** the user has filled in the bill form
- **WHEN** saving the bill fails
- **THEN** the bill form stays open with all entered values
- **AND** an error toast describes the failure

### Requirement: Validation messages stay in the form
Input problems that the user can fix in the form (for example no client selected or an invalid IBAN) SHALL be shown inside the form and SHALL NOT be shown as toasts. A form's validation message SHALL NOT appear in other views.

#### Scenario: No client selected
- **WHEN** the user saves a bill without selecting a client
- **THEN** the bill form stays open and shows a message asking to select a client
- **AND** no toast is shown

#### Scenario: Message does not leak
- **GIVEN** the bill form shows a validation message
- **WHEN** the user cancels the form
- **THEN** the message is not shown in the bill list or when the form is opened again

### Requirement: PDF results are announced as OS notifications
When a bill's PDF is generated successfully, and when a PDF is saved to a file successfully, the system SHALL send an operating-system notification describing the result. The notification for a saved file SHALL include the file path.

#### Scenario: PDF generated
- **WHEN** the user generates a bill's PDF and generation succeeds
- **THEN** an OS notification reports that the PDF was generated

#### Scenario: PDF saved
- **WHEN** the user saves a bill's PDF to a file and writing succeeds
- **THEN** an OS notification reports the path the PDF was saved to

#### Scenario: Save dialog cancelled
- **WHEN** the user cancels the save dialog
- **THEN** no notification and no toast is shown

### Requirement: In-app fallback when notifications are unavailable
If an OS notification cannot be sent (for example no notification service is running), the system SHALL show the same message as an in-app toast instead. Such success toasts SHALL disappear on their own after a few seconds, also when the window receives no input.

#### Scenario: No notification service
- **GIVEN** no OS notification service is available
- **WHEN** a PDF is generated successfully
- **THEN** an in-app toast reports that the PDF was generated
- **AND** the toast disappears after a few seconds without user input
