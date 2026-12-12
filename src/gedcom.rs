use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

/// Parsed contents of a GEDCOM file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GedcomData {
    /// All individual (`INDI`) records in file order.
    pub individuals: Vec<Individual>,
    /// All family (`FAM`) records in file order.
    pub families: Vec<Family>,
    /// All submitter (`SUBM`) records in file order.
    pub submitters: Vec<Submitter>,
}

/// A single individual (`INDI`) record.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Individual {
    /// Cross-reference identifier (for example, `@I1000000000000000001@`).
    pub id: String,
    /// Full name string from the primary `1 NAME` tag.
    pub full_name: Option<String>,
    /// Name prefix from `2 NPFX`.
    pub prefix: Option<String>,
    /// Given name from `2 GIVN` or parsed from `1 NAME`.
    pub given_name: Option<String>,
    /// Surname from `2 SURN` or parsed from `1 NAME`.
    pub surname: Option<String>,
    /// Married name from `2 _MARNM`.
    pub married_name: Option<String>,
    /// Nickname from `2 NICK`.
    pub nickname: Option<String>,
    /// Gender code from `1 SEX` (for example, `M` or `F`).
    pub gender: Option<String>,
    /// Birth date string from `1 BIRT` / `2 DATE`.
    pub birth_date: Option<String>,
    /// Birth place from `1 BIRT` (`2 PLAC` or `2 ADDR`).
    pub birth_place: Option<String>,
    /// Death date string from `1 DEAT` / `2 DATE`.
    pub death_date: Option<String>,
    /// Death place from `1 DEAT` (`2 PLAC` or `2 ADDR`).
    pub death_place: Option<String>,
    /// Burial date string from `1 BURI` / `2 DATE`.
    pub burial_date: Option<String>,
    /// Occupations from `1 OCCU`.
    pub occupations: Vec<String>,
    /// Residences from `1 RESI` (`2 PLAC` or `2 ADDR`).
    pub residences: Vec<String>,
    /// Email addresses from `1 ADDR` / `2 EMAIL`.
    pub emails: Vec<String>,
    /// Notes from `1 NOTE` (including `2 CONT` / `2 CONC`).
    pub notes: Vec<String>,
    /// Family IDs where this individual is a child (`1 FAMC`).
    pub famc: Vec<String>,
    /// Family IDs where this individual is a spouse (`1 FAMS`).
    pub fams: Vec<String>,
    /// Record file number from `1 RFN` (for example, `geni:6000000012075133207`).
    pub rfn: Option<String>,
}

impl Individual {
    fn geni_name_slug(&self) -> Option<String> {
        let raw = match (&self.given_name, &self.surname) {
            (Some(given), Some(surname)) => format!("{given} {surname}"),
            (Some(given), None) => given.clone(),
            (None, Some(surname)) => surname.clone(),
            (None, None) => self.full_name.as_ref()?.replace('/', ""),
        };
        let hyphenated = raw.split_whitespace().collect::<Vec<_>>().join("-");
        (!hyphenated.is_empty()).then(|| percent_encode_segment(&hyphenated))
    }

    /// Returns the Geni profile URL if `rfn` has a `geni:<id>` value.
    pub fn geni_url(&self) -> Option<String> {
        let id = self
            .rfn
            .as_deref()
            .and_then(|value| value.strip_prefix("geni:"))
            .filter(|id| !id.is_empty())?;
        match self.geni_name_slug() {
            Some(slug) => Some(format!("https://www.geni.com/people/{slug}/{id}")),
            None => Some(format!("https://www.geni.com/people/{id}")),
        }
    }
}

fn percent_encode_segment(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(*byte as char);
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// A single family (`FAM`) record.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Family {
    /// Cross-reference identifier (for example, `@F1000000000000000001@`).
    pub id: String,
    /// Husband individual ID (`1 HUSB`).
    pub husband: Option<String>,
    /// Wife individual ID (`1 WIFE`).
    pub wife: Option<String>,
    /// Child individual IDs (`1 CHIL`).
    pub children: Vec<String>,
    /// Marriage date string from `1 MARR` / `2 DATE`.
    pub marriage_date: Option<String>,
    /// Divorce date string from `1 DIV` / `2 DATE`.
    pub divorce_date: Option<String>,
}

/// A single submitter (`SUBM`) record.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Submitter {
    /// Cross-reference identifier (for example, `@S1000000000000000001@`).
    pub id: String,
    /// Submitter name (`1 NAME`).
    pub name: Option<String>,
}

enum ActiveRecord {
    None,
    Individual(Box<Individual>),
    Family(Family),
    Submitter(Submitter),
}

struct ParserState {
    data: GedcomData,
    active: ActiveRecord,
    level1_tag: Option<String>,
    reading_primary_name: bool,
    has_plac: bool,
}

impl ParserState {
    fn new() -> Self {
        Self {
            data: GedcomData::default(),
            active: ActiveRecord::None,
            level1_tag: None,
            reading_primary_name: false,
            has_plac: false,
        }
    }

    fn flush_active(&mut self) {
        let current = std::mem::replace(&mut self.active, ActiveRecord::None);
        match current {
            ActiveRecord::None => {}
            ActiveRecord::Individual(indi) => self.data.individuals.push(*indi),
            ActiveRecord::Family(fam) => self.data.families.push(fam),
            ActiveRecord::Submitter(subm) => self.data.submitters.push(subm),
        }
        self.level1_tag = None;
        self.reading_primary_name = false;
        self.has_plac = false;
    }

    fn handle_level0(&mut self, tag_or_id: &str, value: &str) {
        self.flush_active();
        if tag_or_id.starts_with('@') && tag_or_id.ends_with('@') {
            match value {
                "INDI" => {
                    self.active = ActiveRecord::Individual(Box::new(Individual {
                        id: tag_or_id.to_string(),
                        ..Individual::default()
                    }));
                }
                "FAM" => {
                    self.active = ActiveRecord::Family(Family {
                        id: tag_or_id.to_string(),
                        ..Family::default()
                    });
                }
                "SUBM" => {
                    self.active = ActiveRecord::Submitter(Submitter {
                        id: tag_or_id.to_string(),
                        ..Submitter::default()
                    });
                }
                _ => {}
            }
        }
    }

    fn handle_line(&mut self, level: u32, tag: &str, value: &str) {
        if level == 0 {
            self.handle_level0(tag, value);
            return;
        }
        if level == 1 {
            self.level1_tag = Some(tag.to_string());
            self.reading_primary_name = false;
            self.has_plac = false;
        }
        match &mut self.active {
            ActiveRecord::Individual(indi) => {
                handle_individual_line(
                    indi,
                    level,
                    tag,
                    value,
                    self.level1_tag.as_deref(),
                    &mut self.reading_primary_name,
                    &mut self.has_plac,
                );
            }
            ActiveRecord::Family(fam) => {
                handle_family_line(fam, level, tag, value, self.level1_tag.as_deref());
            }
            ActiveRecord::Submitter(subm) => {
                if level == 1 && tag == "NAME" && !value.is_empty() {
                    subm.name = Some(value.to_string());
                }
            }
            ActiveRecord::None => {}
        }
    }
}

fn handle_individual_line(
    indi: &mut Individual,
    level: u32,
    tag: &str,
    value: &str,
    level1_tag: Option<&str>,
    reading_primary_name: &mut bool,
    has_plac: &mut bool,
) {
    if level == 1 {
        handle_individual_l1(indi, tag, value, reading_primary_name);
        return;
    }

    if level == 2 {
        handle_individual_l2(
            indi,
            tag,
            value,
            level1_tag,
            *reading_primary_name,
            has_plac,
        );
        return;
    }

    if level == 3 && !*has_plac && !value.is_empty() && matches!(tag, "CITY" | "STAE" | "CTRY") {
        match level1_tag {
            Some("BIRT") => append_place_part(&mut indi.birth_place, value),
            Some("DEAT") => append_place_part(&mut indi.death_place, value),
            Some("RESI") => append_residence_part(&mut indi.residences, value),
            _ => {}
        }
    }
}

fn handle_individual_l1(
    indi: &mut Individual,
    tag: &str,
    value: &str,
    reading_primary_name: &mut bool,
) {
    match tag {
        "NAME" if indi.full_name.is_none() => {
            *reading_primary_name = true;
            indi.full_name = Some(value.to_string());
            let (parsed_given, parsed_surname) = split_gedcom_name(value);
            indi.given_name = parsed_given;
            indi.surname = parsed_surname;
        }
        "SEX" if !value.is_empty() => indi.gender = Some(value.to_string()),
        "OCCU" if !value.is_empty() => indi.occupations.push(value.to_string()),
        "NOTE" if !value.is_empty() => indi.notes.push(value.to_string()),
        "FAMC" if !value.is_empty() => indi.famc.push(value.to_string()),
        "FAMS" if !value.is_empty() => indi.fams.push(value.to_string()),
        "RFN" if !value.is_empty() => indi.rfn = Some(value.to_string()),
        _ => {}
    }
}

fn handle_individual_l2(
    indi: &mut Individual,
    tag: &str,
    value: &str,
    level1_tag: Option<&str>,
    reading_primary_name: bool,
    has_plac: &mut bool,
) {
    match (level1_tag, tag) {
        (Some("NAME"), "NPFX") if reading_primary_name && !value.is_empty() => {
            indi.prefix = Some(value.to_string());
        }
        (Some("NAME"), "GIVN") if reading_primary_name && !value.is_empty() => {
            indi.given_name = Some(value.to_string());
        }
        (Some("NAME"), "SURN") if reading_primary_name && !value.is_empty() => {
            indi.surname = Some(value.to_string());
        }
        (Some("NAME"), "_MARNM") if reading_primary_name && !value.is_empty() => {
            indi.married_name = Some(value.to_string());
        }
        (Some("NAME"), "NICK") if reading_primary_name && !value.is_empty() => {
            indi.nickname = Some(value.to_string());
        }
        (Some("BIRT"), "DATE") if !value.is_empty() => {
            indi.birth_date = Some(value.to_string());
        }
        (Some("BIRT"), "PLAC") if !value.is_empty() => {
            *has_plac = true;
            indi.birth_place = Some(value.to_string());
        }
        (Some("DEAT"), "DATE") if !value.is_empty() => {
            indi.death_date = Some(value.to_string());
        }
        (Some("DEAT"), "PLAC") if !value.is_empty() => {
            *has_plac = true;
            indi.death_place = Some(value.to_string());
        }
        (Some("BURI"), "DATE") if !value.is_empty() => {
            indi.burial_date = Some(value.to_string());
        }
        (Some("RESI"), "PLAC") if !value.is_empty() => {
            *has_plac = true;
            indi.residences.push(value.to_string());
        }
        (Some("ADDR"), "EMAIL") if !value.is_empty() => {
            indi.emails.push(value.to_string());
        }
        (Some("NOTE"), "CONT") => append_note_part(&mut indi.notes, "\n", value),
        (Some("NOTE"), "CONC") => append_note_part(&mut indi.notes, "", value),
        _ => {}
    }
}

fn append_place_part(target: &mut Option<String>, part: &str) {
    match target {
        Some(existing) => {
            existing.push_str(", ");
            existing.push_str(part);
        }
        None => *target = Some(part.to_string()),
    }
}

fn append_residence_part(residences: &mut Vec<String>, part: &str) {
    match residences.last_mut() {
        Some(existing) => {
            existing.push_str(", ");
            existing.push_str(part);
        }
        None => residences.push(part.to_string()),
    }
}

fn append_note_part(notes: &mut [String], separator: &str, part: &str) {
    if let Some(last) = notes.last_mut() {
        last.push_str(separator);
        last.push_str(part);
    }
}

fn handle_family_line(
    fam: &mut Family,
    level: u32,
    tag: &str,
    value: &str,
    level1_tag: Option<&str>,
) {
    if level == 1 {
        match tag {
            "HUSB" if !value.is_empty() => fam.husband = Some(value.to_string()),
            "WIFE" if !value.is_empty() => fam.wife = Some(value.to_string()),
            "CHIL" if !value.is_empty() => fam.children.push(value.to_string()),
            _ => {}
        }
        return;
    }

    if level == 2 && tag == "DATE" && !value.is_empty() {
        match level1_tag {
            Some("MARR") => fam.marriage_date = Some(value.to_string()),
            Some("DIV") => fam.divorce_date = Some(value.to_string()),
            _ => {}
        }
    }
}

fn split_gedcom_name(raw: &str) -> (Option<String>, Option<String>) {
    if let Some((before_slash, after_first_slash)) = raw.split_once('/') {
        let given = before_slash.trim();
        let surname = after_first_slash
            .split_once('/')
            .map_or(after_first_slash, |(s, _)| s)
            .trim();
        let given_opt = (!given.is_empty()).then(|| given.to_string());
        let surname_opt = (!surname.is_empty()).then(|| surname.to_string());
        (given_opt, surname_opt)
    } else {
        let trimmed = raw.trim();
        let given_opt = (!trimmed.is_empty()).then(|| trimmed.to_string());
        (given_opt, None)
    }
}

fn parse_gedcom_line(line: &str) -> Option<(u32, &str, &str)> {
    let trimmed = line.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return None;
    }
    let (level_str, rest) = trimmed.split_once(' ')?;
    let level = level_str.parse::<u32>().ok()?;
    let rest = rest.trim_start();
    let (tag, value) = match rest.split_once(' ') {
        Some((t, v)) => (t, v),
        None => (rest, ""),
    };
    Some((level, tag, value))
}

/// Parses GEDCOM text into a [`GedcomData`] structure.
pub fn parse_gedcom(input: &str) -> GedcomData {
    let mut state = ParserState::new();
    for line in input.lines() {
        if let Some((level, tag, value)) = parse_gedcom_line(line) {
            state.handle_line(level, tag, value);
        }
    }
    state.flush_active();
    state.data
}

/// Reads a GEDCOM file from disk and parses it into [`GedcomData`].
pub fn read_gedcom_file(path: impl AsRef<Path>) -> io::Result<GedcomData> {
    let content = fs::read_to_string(path)?;
    Ok(parse_gedcom(&content))
}
