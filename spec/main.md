This is TUI application written in Rust using Ratatui that provides a way to display genealogy information.

The application is expected to receive the path to a file in gedcom format.
It reads the file and displays a list of the people in it:

Given name / Surname / Gender / Date of birth / Date of death.

## GEDCOM Data Model and Reader

* `GedcomData` holds parsed records from a GEDCOM file:
  * `individuals`: list of `Individual` records
  * `families`: list of `Family` records
  * `submitters`: list of `Submitter` records
* `Individual` represents an `INDI` record:
  * `id`: cross-reference identifier
  * `full_name`: primary `1 NAME` value
  * `given_name`: from `2 GIVN` or parsed from `1 NAME`
  * `surname`: from `2 SURN` or parsed from `1 NAME`
  * `gender`: from `1 SEX`
  * `birth_date`: from `1 BIRT` / `2 DATE`
  * `death_date`: from `1 DEAT` / `2 DATE`
  * `famc`: family IDs from `1 FAMC`
  * `fams`: family IDs from `1 FAMS`
* `Family` represents a `FAM` record:
  * `id`: cross-reference identifier
  * `husband`: from `1 HUSB`
  * `wife`: from `1 WIFE`
  * `children`: from `1 CHIL`
  * `marriage_date`: from `1 MARR` / `2 DATE`
  * `divorce_date`: from `1 DIV` / `2 DATE`
* `Submitter` represents a `SUBM` record:
  * `id`: cross-reference identifier
  * `name`: from `1 NAME`
* Reader functions in `gedcom`:
  * `parse_gedcom(input: &str) -> GedcomData` parses GEDCOM text
  * `read_gedcom_file(path: impl AsRef<Path>) -> io::Result<GedcomData>` reads and parses a GEDCOM file from disk

## TUI and CLI (`tui`, `main`)

* CLI entrypoint:
  * Expects a single argument: `<path-to-gedcom-file>`
  * Exits with an error message on missing/extra arguments or unreadable files
* TUI display (`render`):
  * Renders a bordered `Table` titled `People`
  * Columns: `Given name`, `Surname`, `Gender`, `Date of birth`, `Date of death`
  * Missing fields are rendered as empty strings
* Navigation and exit (`handle_key`):
  * `Down`: select next person
  * `Up`: select previous person
  * `PageDown`: move selection down by one page of visible rows
  * `PageUp`: move selection up by one page of visible rows
  * `Home`: select the first person
  * `End`: select the last person
  * `q` or `Esc`: quit the application

