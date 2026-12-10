# database-file-selection Specification

## Purpose

Lets the user choose which SQLite database file the bill manager works on, create new database files, switch between them while the app runs, and have the last used file reopened on the next start.

## Requirements

### Requirement: Reopen the last used database on startup
On startup, the system SHALL open the database file that was last opened successfully, if one is remembered and it is a valid bill manager database.

#### Scenario: Remembered file is valid
- **GIVEN** the remembered database path points to a valid bill manager database
- **WHEN** the application starts
- **THEN** that database is opened and its clients, bills and item templates are shown without any file prompt

#### Scenario: Remembered file no longer exists
- **GIVEN** the remembered database path points to a file that does not exist
- **WHEN** the application starts
- **THEN** the start screen is shown with a message naming the missing file
- **AND** no file is created at that path

#### Scenario: Remembered file is not a bill manager database
- **GIVEN** the remembered database path points to a file that is not a valid bill manager database
- **WHEN** the application starts
- **THEN** the start screen is shown with a message explaining why the file could not be opened
- **AND** the application does not crash

### Requirement: No implicit database when nothing is remembered
If no database path is remembered, the system SHALL show the start screen on startup. It SHALL NOT open or create any database file on its own, including `bills.db` in the working directory.

#### Scenario: Nothing remembered
- **GIVEN** no database path is remembered
- **WHEN** the application starts
- **THEN** the start screen is shown
- **AND** no database file is created

#### Scenario: bills.db in the working directory is ignored
- **GIVEN** no database path is remembered
- **AND** a valid bill manager database named `bills.db` exists in the working directory
- **WHEN** the application starts
- **THEN** the start screen is shown and `bills.db` is not opened

### Requirement: Start screen when no database is open
When no database is open, the system SHALL show a start screen offering to open an existing database or create a new one. The bill, client, item template and settings views SHALL NOT be available until a database is open.

#### Scenario: Open from the start screen
- **WHEN** the user picks a valid bill manager database through the start screen's Open action
- **THEN** that database is opened and the main views are shown

#### Scenario: Cancel the file dialog
- **WHEN** the user cancels the file dialog opened from the start screen
- **THEN** the start screen stays visible and no database is opened

### Requirement: Open an existing database
The Open action SHALL accept only an existing SQLite file that contains the bill manager tables. Pending schema migrations SHALL then be applied. A file that does not qualify SHALL be rejected with an error message, and the file SHALL NOT be modified.

#### Scenario: Open an older bill manager database
- **GIVEN** a bill manager database created by an earlier version with pending migrations
- **WHEN** the user opens it
- **THEN** the pending migrations are applied and the database is opened

#### Scenario: Open an unrelated SQLite database
- **GIVEN** a SQLite file that does not contain the bill manager tables
- **WHEN** the user opens it
- **THEN** an error message says the file is not a bill manager database
- **AND** the file's contents are unchanged

#### Scenario: Open a file that is not SQLite
- **GIVEN** a file that is not a SQLite database
- **WHEN** the user opens it
- **THEN** an error message says the file could not be opened as a database
- **AND** the file is unchanged

### Requirement: Create a new database
The New action SHALL create an empty bill manager database, with all migrations applied, at a path the user chooses, and then open it. It SHALL refuse a path where a file already exists, leaving that file unchanged.

#### Scenario: Create a new database
- **WHEN** the user chooses a path where no file exists through the New action
- **THEN** a database file is created there, it is opened, and it has no clients, bills or item templates

#### Scenario: Target path already exists
- **GIVEN** a file already exists at the chosen path
- **WHEN** the user chooses that path through the New action
- **THEN** an error message says the file already exists and suggests using Open
- **AND** the existing file is unchanged

### Requirement: Switch database while running
While a database is open, the main window SHALL offer File menu actions New and Open with the same behavior as on the start screen. A successful switch SHALL show only the new database's data and discard any unsaved form edits. A failed switch SHALL keep the current database open and show the error.

#### Scenario: Switch to another database
- **GIVEN** database A is open
- **WHEN** the user opens database B through File > Open
- **THEN** only database B's clients, bills, item templates and settings are shown
- **AND** any open edit form is closed

#### Scenario: Switch fails
- **GIVEN** database A is open
- **WHEN** the user picks an invalid file through File > Open
- **THEN** database A stays open and an error message is shown

#### Scenario: Cancel switching
- **GIVEN** database A is open
- **WHEN** the user cancels the file dialog from File > New or File > Open
- **THEN** database A stays open and nothing changes

### Requirement: Close the open database
While a database is open, the File menu SHALL offer a Close action. Close SHALL close the database, discard unsaved form edits, show the start screen, and forget the remembered database. Close SHALL NOT be available when no database is open.

#### Scenario: Close returns to the start screen
- **GIVEN** database A is open
- **WHEN** the user chooses File > Close
- **THEN** the start screen is shown and none of database A's data is visible

#### Scenario: Next start after Close
- **GIVEN** the user closed database A with File > Close
- **WHEN** the application is quit and started again without opening another database
- **THEN** the start screen is shown and database A is not opened

#### Scenario: Close unavailable without a database
- **GIVEN** no database is open
- **THEN** the File menu's Close action is disabled

### Requirement: Remember the last opened database
After a database is opened or created successfully, the system SHALL store its absolute path in a per-user configuration file outside any database. Only successful opens and File > Close SHALL change the remembered path.

#### Scenario: Remembered across restarts
- **GIVEN** the user opened database B
- **WHEN** the application is closed and started again
- **THEN** database B is opened

#### Scenario: Failed open does not change the remembered path
- **GIVEN** database A is remembered
- **WHEN** the user tries to open an invalid file
- **THEN** database A is still the remembered path

#### Scenario: Configuration file unreadable
- **GIVEN** the configuration file is missing or cannot be parsed
- **WHEN** the application starts
- **THEN** the application behaves as if no database path is remembered and does not crash

### Requirement: Show the open database in the window title
The window title SHALL show the file name of the open database. When no database is open, it SHALL show only the application name.

#### Scenario: Title reflects the open file
- **GIVEN** the database `2026.db` is open
- **THEN** the window title contains `2026.db`
