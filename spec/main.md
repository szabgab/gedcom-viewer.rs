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
  * `prefix`: from `2 NPFX`
  * `given_name`: from `2 GIVN` or parsed from `1 NAME`
  * `surname`: from `2 SURN` or parsed from `1 NAME`
  * `married_name`: from `2 _MARNM`
  * `nickname`: from `2 NICK`
  * `gender`: from `1 SEX`
  * `birth_date`: from `1 BIRT` / `2 DATE`
  * `birth_place`: from `1 BIRT` (`2 PLAC` or `2 ADDR`)
  * `death_date`: from `1 DEAT` / `2 DATE`
  * `death_place`: from `1 DEAT` (`2 PLAC` or `2 ADDR`)
  * `burial_date`: from `1 BURI` / `2 DATE`
  * `occupations`: from `1 OCCU`
  * `residences`: from `1 RESI` (`2 PLAC` or `2 ADDR`)
  * `emails`: from `1 ADDR` / `2 EMAIL`
  * `notes`: from `1 NOTE` (including `2 CONT` and `2 CONC`)
  * `famc`: family IDs from `1 FAMC`
  * `fams`: family IDs from `1 FAMS`
  * `rfn`: record file number from `1 RFN`
  * `geni_url()`: returns `https://www.geni.com/people/<percent-encoded-hyphenated-name>/<id>` (or `https://www.geni.com/people/<id>` if unnamed) when `rfn` starts with `geni:`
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
  * List view (`ViewMode::List`):
    * Renders a bordered `Table` titled `People` (or `The family of <NAME>` / `The descendants of <NAME>` when opened from a person's `Family` or `Descendants` header)
    * Columns: `Given name`, `Surname`, `Gender`, `Date of birth`, `Date of death`
    * Missing fields are rendered as empty strings
    * When search is active or a search query is set, renders a `Search` input bar below the table and filters rows case-insensitively and diacritic-insensitively (via `deunicode`) by `given_name`, `surname`, or `full_name`
    * Pressing `Esc` in a family list (when no search query is set) returns to that person's detail view
  * Detail view (`ViewMode::Details`):
    * Renders a bordered `Paragraph` titled `Person Details`
    * Displays all populated fields of the selected `Individual` (`ID`, `Geni`, `Full name`, `Prefix`, `Given name`, `Surname`, `Married name`, `Nickname`, `Gender`, `Birth date`, `Birth place`, `Death date`, `Death place`, `Burial date`, `Occupations`, `Residences`, `Emails`, `Family`, `Note`)
    * `Family` merges `FAMC` and `FAMS` members into a single list displaying each family member's role (`Father`, `Mother`, `Sibling`, `Spouse`, `Child`), name, and list-page details (gender, birth date, death date when present) on a separate indented line resolved from `Family` records (falling back to the family ID if unavailable)
    * Selecting the `Family` header and pressing `Enter` opens the list view filtered to that person's family members with the title `The family of <NAME>`
    * `Descendants` lists all descendants across generations (`Gen 1: <Name>`, `Gen 2: <Name>`, ...) resolved recursively from `FAMS` / `CHIL` links, and each descendant can be selected and opened with `Enter`
    * Selecting the `Descendants` header and pressing `Enter` opens the list view filtered to that person's descendants with the title `The descendants of <NAME>`
* Navigation and exit (`handle_key`):
  * In list view: see [tui-list-keys.md](tui-list-keys.md) (embedded into the binary for the `h` help screen)
  * In search input mode:
    * Typing characters appends to the search query and updates the filtered list
    * `Backspace`: remove the last character from the search query
    * `Enter`: confirm the filter and return to list navigation
    * `Esc`: clear the search query and exit search mode
  * In detail view: see [tui-person-keys.md](tui-person-keys.md) (embedded into the binary for the `h` help screen)
  * In help screen (`show_help`):
    * `h`, `Esc`, or `Enter`: close the help screen
    * `q`: quit the application

