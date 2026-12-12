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
    * Renders a bordered `Table` titled `People`
    * Columns: `Given name`, `Surname`, `Gender`, `Date of birth`, `Date of death`
    * Missing fields are rendered as empty strings
    * When search is active or a search query is set, renders a `Search` input bar below the table and filters rows case-insensitively and diacritic-insensitively (via `deunicode`) by `given_name`, `surname`, or `full_name`
  * Detail view (`ViewMode::Details`):
    * Renders a bordered `Paragraph` titled `Person Details`
    * Displays all populated fields of the selected `Individual` (`ID`, `Geni`, `Full name`, `Prefix`, `Given name`, `Surname`, `Married name`, `Nickname`, `Gender`, `Birth date`, `Birth place`, `Death date`, `Death place`, `Burial date`, `Occupations`, `Residences`, `Emails`, `Family (child)`, `Family (spouse)`, `Note`)
    * `Family (child)` and `Family (spouse)` display each family member's role (`Father`, `Mother`, `Sibling`, `Spouse`, `Child`) and name on a separate indented line resolved from `Family` records (falling back to the family ID if unavailable)
    * `Descendants` lists all descendants across generations (`Gen 1: <Name>`, `Gen 2: <Name>`, ...) resolved recursively from `FAMS` / `CHIL` links, and each descendant can be selected and opened with `Enter`
* Navigation and exit (`handle_key`):
  * In list view:
    * `Down`: select next person
    * `Up`: select previous person
    * `PageDown`: move selection down by one page of visible rows
    * `PageUp`: move selection up by one page of visible rows
    * `Home`: select the first person
    * `End`: select the last person
    * `/`: activate name search mode on the people list
    * `Enter`: open the detail view for the selected person
    * `q`: quit the application
    * `Esc`: clear active search filter, or quit the application if no filter is set
  * In search input mode:
    * Typing characters appends to the search query and updates the filtered list
    * `Backspace`: remove the last character from the search query
    * `Enter`: confirm the filter and return to list navigation
    * `Esc`: clear the search query and exit search mode
  * In detail view:
    * `Down`: select next relative (or scroll down when no relatives are listed)
    * `Up`: select previous relative (or scroll up when no relatives are listed)
    * `Home`: select first relative and scroll to top
    * `End`: select last relative
    * `Enter`: open the profile of the selected relative (if present in the file) and push the current person onto the visit history
    * `p`: export the displayed information of the current person to a PDF file (`<id>.pdf` in `pdf_output_dir`, defaulting to `.`)
    * `<`: return to the previously viewed person from the visit history
    * `Esc`: return to the people list and clear visit history
    * `q`: quit the application

