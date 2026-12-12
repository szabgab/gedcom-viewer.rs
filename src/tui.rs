use std::collections::{HashSet, VecDeque};
use std::io;
use std::path::PathBuf;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use deunicode::deunicode;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, Paragraph, Row, Table, TableState, Wrap};
use ratatui::{Frame, Terminal, backend::Backend};

use crate::gedcom::{Family, GedcomData, Individual};
use crate::pdf;

/// Active screen in the TUI.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// Table listing all people.
    #[default]
    List,
    /// Detail view for the selected person.
    Details,
}

/// Application state for the genealogy TUI.
#[derive(Debug)]
pub struct App {
    /// List of individuals displayed in the table.
    pub individuals: Vec<Individual>,
    /// List of families used to resolve family member names.
    pub families: Vec<Family>,
    /// Selection and scroll state for the table widget.
    pub table_state: TableState,
    /// Number of visible data rows used for `PageUp` and `PageDown`.
    pub page_size: usize,
    /// Current active view mode.
    pub view_mode: ViewMode,
    /// Vertical scroll offset for the detail view.
    pub detail_scroll: u16,
    /// Selected relative index in the detail view.
    pub selected_relative: Option<usize>,
    /// Index of the individual currently shown in detail view.
    pub detail_person_idx: Option<usize>,
    /// Stack of previously visited individual indices in the detail view.
    pub detail_history: Vec<usize>,
    /// Whether search input mode is active on the people list.
    pub search_active: bool,
    /// Current search query filtering the people list by name.
    pub search_query: String,
    /// Directory where generated person PDF files are saved.
    pub pdf_output_dir: PathBuf,
    /// Optional status message shown in the detail view.
    pub status_message: Option<String>,
    /// Whether the key-binding help screen is currently shown.
    pub show_help: bool,
    /// Optional family list filter `(person_name, member_indices)` shown in list view.
    pub family_filter: Option<(String, Vec<usize>)>,
    /// Individual index to return to when pressing `Esc` from a family list.
    pub family_return_idx: Option<usize>,
    /// Set to `true` when the user requests to quit.
    pub should_quit: bool,
}

impl App {
    /// Creates a new [`App`] initialized with the given individuals.
    pub fn new(individuals: Vec<Individual>) -> Self {
        let mut table_state = TableState::default();
        if !individuals.is_empty() {
            table_state.select(Some(0));
        }
        Self {
            individuals,
            families: Vec::new(),
            table_state,
            page_size: 10,
            view_mode: ViewMode::List,
            detail_scroll: 0,
            selected_relative: None,
            detail_person_idx: None,
            detail_history: Vec::new(),
            search_active: false,
            search_query: String::new(),
            pdf_output_dir: PathBuf::from("."),
            status_message: None,
            show_help: false,
            family_filter: None,
            family_return_idx: None,
            should_quit: false,
        }
    }

    /// Creates a new [`App`] initialized from parsed [`GedcomData`].
    pub fn from_gedcom(data: GedcomData) -> Self {
        let mut app = Self::new(data.individuals);
        app.families = data.families;
        app
    }

    /// Indices into `individuals` matching the current `family_filter` and `search_query`.
    pub fn filtered_indices(&self) -> Vec<usize> {
        let base: Vec<usize> = match &self.family_filter {
            Some((_, indices)) => indices.clone(),
            None => (0..self.individuals.len()).collect(),
        };
        if self.search_query.is_empty() {
            return base;
        }
        let query = normalize_for_search(&self.search_query);
        base.into_iter()
            .filter(|&idx| person_matches_query(&self.individuals[idx], &query))
            .collect()
    }

    /// Returns the currently selected individual, if any.
    pub fn selected_individual(&self) -> Option<&Individual> {
        let idx = match self.view_mode {
            ViewMode::Details => self.detail_person_idx?,
            ViewMode::List => {
                let row = self.table_state.selected()?;
                *self.filtered_indices().get(row)?
            }
        };
        self.individuals.get(idx)
    }

    /// Moves the selection to the next individual, clamping at the end.
    pub fn select_next(&mut self) {
        self.move_selection_by(1, true);
    }

    /// Moves the selection to the previous individual, clamping at the start.
    pub fn select_previous(&mut self) {
        self.move_selection_by(1, false);
    }

    /// Moves the selection down by one page, clamping at the end.
    pub fn select_page_down(&mut self) {
        self.move_selection_by(self.page_size.max(1), true);
    }

    /// Moves the selection up by one page, clamping at the start.
    pub fn select_page_up(&mut self) {
        self.move_selection_by(self.page_size.max(1), false);
    }

    /// Moves the selection to the first individual.
    pub fn select_first(&mut self) {
        if !self.filtered_indices().is_empty() {
            self.table_state.select(Some(0));
        }
    }

    /// Moves the selection to the last individual.
    pub fn select_last(&mut self) {
        let len = self.filtered_indices().len();
        if len > 0 {
            self.table_state.select(Some(len - 1));
        }
    }

    fn move_selection_by(&mut self, step: usize, forward: bool) {
        let len = self.filtered_indices().len();
        if len == 0 {
            return;
        }
        let max_index = len - 1;
        let next = self.table_state.selected().map_or(0, |i| {
            if forward {
                i.saturating_add(step).min(max_index)
            } else {
                i.saturating_sub(step)
            }
        });
        self.table_state.select(Some(next));
    }

    fn reset_selection_for_filter(&mut self) {
        let len = self.filtered_indices().len();
        self.table_state.select((len > 0).then_some(0));
    }

    fn clear_search(&mut self) {
        self.search_active = false;
        self.search_query.clear();
        self.reset_selection_for_filter();
    }

    /// Processes a key press event.
    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.show_help {
            self.handle_help_key(key);
            return;
        }
        if self.view_mode == ViewMode::Details {
            self.handle_detail_key(key);
            return;
        }
        if self.search_active {
            self.handle_search_key(key);
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('h') => self.show_help = true,
            KeyCode::Esc => {
                if !self.search_query.is_empty() {
                    self.clear_search();
                } else if let Some(return_idx) = self.family_return_idx.take() {
                    self.family_filter = None;
                    self.detail_person_idx = Some(return_idx);
                    self.open_details();
                } else {
                    self.should_quit = true;
                }
            }
            KeyCode::Char('/') => self.search_active = true,
            KeyCode::Enter => {
                if let Some(row) = self.table_state.selected()
                    && let Some(&actual_idx) = self.filtered_indices().get(row)
                {
                    self.detail_person_idx = Some(actual_idx);
                    self.open_details();
                }
            }
            KeyCode::Down => self.select_next(),
            KeyCode::Up => self.select_previous(),
            KeyCode::PageDown => self.select_page_down(),
            KeyCode::PageUp => self.select_page_up(),
            KeyCode::Home => self.select_first(),
            KeyCode::End => self.select_last(),
            _ => {}
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.clear_search(),
            KeyCode::Enter => self.search_active = false,
            KeyCode::Backspace => {
                self.search_query.pop();
                self.reset_selection_for_filter();
            }
            KeyCode::Char(c) => {
                self.search_query.push(c);
                self.reset_selection_for_filter();
            }
            _ => {}
        }
    }

    fn open_details(&mut self) {
        self.view_mode = ViewMode::Details;
        self.detail_scroll = 0;
        self.status_message = None;
        let count = self.detail_relatives().len();
        self.selected_relative = (count > 0).then_some(0);
    }

    fn detail_relatives(&self) -> Vec<DetailTarget> {
        self.selected_individual().map_or_else(Vec::new, |person| {
            let (mut family, spouse) = person_relatives(person, &self.individuals, &self.families);
            family.extend(spouse);
            let descendants = collect_descendants(person, &self.individuals, &self.families);
            let mut targets = Vec::new();
            if !family.is_empty() {
                targets.push(DetailTarget::FamilyHeader);
                targets.extend(family.into_iter().map(|e| DetailTarget::Person(e.id)));
            }
            if !descendants.is_empty() {
                targets.push(DetailTarget::DescendantsHeader);
                targets.extend(descendants.into_iter().map(|e| DetailTarget::Person(e.id)));
            }
            targets
        })
    }

    fn handle_detail_key(&mut self, key: KeyEvent) {
        let relatives = self.detail_relatives();
        match key.code {
            KeyCode::Esc => {
                self.view_mode = ViewMode::List;
                self.detail_scroll = 0;
                self.selected_relative = None;
                self.detail_person_idx = None;
                self.detail_history.clear();
                self.status_message = None;
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('h') => self.show_help = true,
            KeyCode::Char('<') => self.go_back_in_history(),
            KeyCode::Char('p') => self.export_current_person_pdf(),
            KeyCode::Down => self.move_detail_down(relatives.len()),
            KeyCode::Up => self.move_detail_up(relatives.len()),
            KeyCode::Home => {
                self.detail_scroll = 0;
                if !relatives.is_empty() {
                    self.selected_relative = Some(0);
                }
            }
            KeyCode::End if !relatives.is_empty() => {
                self.selected_relative = Some(relatives.len() - 1);
            }
            KeyCode::Enter => self.open_selected_relative(&relatives),
            _ => {}
        }
    }

    fn move_detail_down(&mut self, relative_count: usize) {
        if let Some(idx) = self.selected_relative
            && relative_count > 0
        {
            self.selected_relative = Some((idx + 1).min(relative_count - 1));
        } else {
            self.detail_scroll = self.detail_scroll.saturating_add(1);
        }
    }

    fn move_detail_up(&mut self, relative_count: usize) {
        if let Some(idx) = self.selected_relative
            && relative_count > 0
        {
            self.selected_relative = Some(idx.saturating_sub(1));
        } else {
            self.detail_scroll = self.detail_scroll.saturating_sub(1);
        }
    }

    fn open_selected_relative(&mut self, targets: &[DetailTarget]) {
        let Some(target) = self.selected_relative.and_then(|idx| targets.get(idx)) else {
            return;
        };
        match target {
            DetailTarget::FamilyHeader => self.open_filtered_list(false),
            DetailTarget::DescendantsHeader => self.open_filtered_list(true),
            DetailTarget::Person(id) => {
                if let Some(target_idx) = self.individuals.iter().position(|p| &p.id == id) {
                    if let Some(current_idx) = self.detail_person_idx {
                        self.detail_history.push(current_idx);
                    }
                    self.detail_person_idx = Some(target_idx);
                    self.open_details();
                }
            }
        }
    }

    fn open_filtered_list(&mut self, descendants_only: bool) {
        if let Some(person) = self.selected_individual() {
            let entries = if descendants_only {
                collect_descendants(person, &self.individuals, &self.families)
            } else {
                let (mut family, spouse) =
                    person_relatives(person, &self.individuals, &self.families);
                family.extend(spouse);
                family
            };
            let mut indices = Vec::new();
            for entry in &entries {
                if let Some(idx) = self.individuals.iter().position(|p| p.id == entry.id)
                    && !indices.contains(&idx)
                {
                    indices.push(idx);
                }
            }
            let name = display_person_name(person);
            let title = if descendants_only {
                format!("The descendants of {name}")
            } else {
                format!("The family of {name}")
            };
            self.family_return_idx = self.detail_person_idx;
            self.family_filter = Some((title, indices));
            self.view_mode = ViewMode::List;
            self.detail_scroll = 0;
            self.selected_relative = None;
            self.status_message = None;
            self.search_active = false;
            self.search_query.clear();
            self.reset_selection_for_filter();
        }
    }

    fn go_back_in_history(&mut self) {
        if let Some(prev_idx) = self.detail_history.pop() {
            self.detail_person_idx = Some(prev_idx);
            self.open_details();
        }
    }

    fn export_current_person_pdf(&mut self) {
        let Some(person) = self.selected_individual() else {
            return;
        };
        let filename = person_pdf_filename(person);
        let path = self.pdf_output_dir.join(filename);
        let rows = build_detail_rows(person, &self.individuals, &self.families);
        let text_lines: Vec<String> = rows.iter().map(DetailRow::to_plain_text).collect();
        match pdf::write_lines_pdf(&path, &text_lines) {
            Ok(()) => self.status_message = Some(format!("Saved PDF: {}", path.display())),
            Err(e) => self.status_message = Some(format!("PDF error: {e}")),
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Enter => self.show_help = false,
            _ => {}
        }
    }
}

/// Parses the GEDCOM file path from command-line arguments.
pub fn parse_cli_path<I, S>(args: I) -> Result<PathBuf, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut iter = args.into_iter().map(Into::into);
    let _program = iter.next();
    let path = iter
        .next()
        .ok_or_else(|| "Usage: gedcom-viewer <path-to-gedcom-file>".to_string())?;
    if iter.next().is_some() {
        return Err("Usage: gedcom-viewer <path-to-gedcom-file>".to_string());
    }
    Ok(PathBuf::from(path))
}

/// Renders the active TUI view to the given Ratatui frame.
pub fn render(frame: &mut Frame, app: &mut App) {
    if app.show_help {
        render_help(frame, app.view_mode);
        return;
    }
    match app.view_mode {
        ViewMode::List => render_list(frame, app),
        ViewMode::Details => render_details(frame, app),
    }
}

const LIST_KEYS_HELP: &str = include_str!("../spec/tui-list-keys.md");
const PERSON_KEYS_HELP: &str = include_str!("../spec/tui-person-keys.md");

fn help_content(view_mode: ViewMode) -> (&'static str, &'static str) {
    match view_mode {
        ViewMode::List => ("Help - People List", LIST_KEYS_HELP),
        ViewMode::Details => ("Help - Person Details", PERSON_KEYS_HELP),
    }
}

fn format_help_line(raw: &str) -> Line<'static> {
    let cleaned = raw.trim().trim_start_matches("* ").replace('`', "");
    let (key, desc) = cleaned.split_once(": ").unwrap_or((cleaned.as_str(), ""));
    Line::from(vec![
        Span::styled(
            format!("{key:<18} "),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(desc.to_string()),
    ])
}

fn render_help(frame: &mut Frame, view_mode: ViewMode) {
    let (title, content) = help_content(view_mode);
    let mut lines: Vec<Line<'static>> = content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(format_help_line)
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::raw("Press h, Esc, or Enter to close help."));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, frame.area());
}

fn normalize_for_search(text: &str) -> String {
    deunicode(text).to_lowercase()
}

fn person_matches_query(person: &Individual, query: &str) -> bool {
    [
        person.given_name.as_deref(),
        person.surname.as_deref(),
        person.full_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|field| normalize_for_search(field).contains(query))
}

fn render_list(frame: &mut Frame, app: &mut App) {
    let show_search = app.search_active || !app.search_query.is_empty();
    let (table_area, search_area) = if show_search {
        let chunks =
            Layout::vertical([Constraint::Min(1), Constraint::Length(3)]).split(frame.area());
        (chunks[0], Some(chunks[1]))
    } else {
        (frame.area(), None)
    };

    app.page_size = table_area.height.saturating_sub(3).max(1) as usize;
    let header = Row::new([
        "Given name",
        "Surname",
        "Gender",
        "Date of birth",
        "Date of death",
    ])
    .style(Style::default().add_modifier(Modifier::BOLD));

    let indices = app.filtered_indices();
    let rows = indices.iter().map(|&idx| {
        let person = &app.individuals[idx];
        Row::new([
            Cell::from(person.given_name.as_deref().unwrap_or("")),
            Cell::from(person.surname.as_deref().unwrap_or("")),
            Cell::from(person.gender.as_deref().unwrap_or("")),
            Cell::from(person.birth_date.as_deref().unwrap_or("")),
            Cell::from(person.death_date.as_deref().unwrap_or("")),
        ])
    });

    let widths = [
        Constraint::Percentage(22),
        Constraint::Percentage(22),
        Constraint::Percentage(10),
        Constraint::Percentage(23),
        Constraint::Percentage(23),
    ];

    let title = match &app.family_filter {
        Some((title, _)) => title.clone(),
        None => "People".to_string(),
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::bordered().title(title))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_stateful_widget(table, table_area, &mut app.table_state);

    if let Some(area) = search_area {
        let cursor = if app.search_active { "_" } else { "" };
        let search_text = format!("/{}{}", app.search_query, cursor);
        let search_bar = Paragraph::new(search_text).block(Block::bordered().title("Search"));
        frame.render_widget(search_bar, area);
    }
}

enum DetailTarget {
    FamilyHeader,
    DescendantsHeader,
    Person(String),
}

struct RelativeEntry {
    id: String,
    name: String,
}

fn display_person_name(person: &Individual) -> String {
    match (&person.given_name, &person.surname) {
        (Some(given), Some(surname)) => format!("{given} {surname}"),
        (Some(given), None) => given.clone(),
        (None, Some(surname)) => surname.clone(),
        (None, None) => person
            .full_name
            .clone()
            .unwrap_or_else(|| person.id.clone()),
    }
}

fn display_member_summary(individuals: &[Individual], id: &str) -> String {
    let Some(person) = individuals.iter().find(|indi| indi.id == id) else {
        return id.to_string();
    };
    let name = display_person_name(person);
    let mut details = Vec::new();
    if let Some(gender) = &person.gender {
        details.push(gender.clone());
    }
    if let Some(birth) = &person.birth_date {
        details.push(format!("b. {birth}"));
    }
    if let Some(death) = &person.death_date {
        details.push(format!("d. {death}"));
    }
    if details.is_empty() {
        name
    } else {
        format!("{name} ({})", details.join(", "))
    }
}

fn family_member_entries(
    fam_id: &str,
    person_id: &str,
    is_child_family: bool,
    individuals: &[Individual],
    families: &[Family],
) -> Vec<RelativeEntry> {
    let Some(fam) = families.iter().find(|f| f.id == fam_id) else {
        return vec![RelativeEntry {
            id: fam_id.to_string(),
            name: fam_id.to_string(),
        }];
    };
    let (husb_role, wife_role, child_role) = if is_child_family {
        ("Father", "Mother", "Sibling")
    } else {
        ("Spouse", "Spouse", "Child")
    };
    let mut members = Vec::new();
    if let Some(husb) = &fam.husband
        && husb != person_id
    {
        members.push(RelativeEntry {
            id: husb.clone(),
            name: format!("{husb_role}: {}", display_member_summary(individuals, husb)),
        });
    }
    if let Some(wife) = &fam.wife
        && wife != person_id
    {
        members.push(RelativeEntry {
            id: wife.clone(),
            name: format!("{wife_role}: {}", display_member_summary(individuals, wife)),
        });
    }
    for child in &fam.children {
        if child != person_id {
            members.push(RelativeEntry {
                id: child.clone(),
                name: format!(
                    "{child_role}: {}",
                    display_member_summary(individuals, child)
                ),
            });
        }
    }
    if members.is_empty() {
        vec![RelativeEntry {
            id: fam_id.to_string(),
            name: fam_id.to_string(),
        }]
    } else {
        members
    }
}

fn person_relatives(
    person: &Individual,
    individuals: &[Individual],
    families: &[Family],
) -> (Vec<RelativeEntry>, Vec<RelativeEntry>) {
    let child_families = person
        .famc
        .iter()
        .flat_map(|id| family_member_entries(id, &person.id, true, individuals, families))
        .collect();
    let spouse_families = person
        .fams
        .iter()
        .flat_map(|id| family_member_entries(id, &person.id, false, individuals, families))
        .collect();
    (child_families, spouse_families)
}

fn collect_descendants(
    person: &Individual,
    individuals: &[Individual],
    families: &[Family],
) -> Vec<RelativeEntry> {
    let mut visited: HashSet<&str> = HashSet::from([person.id.as_str()]);
    let mut queue: VecDeque<(&Individual, usize)> = VecDeque::from([(person, 0)]);
    let mut descendants = Vec::new();

    while let Some((curr, depth)) = queue.pop_front() {
        for fam_id in &curr.fams {
            let Some(fam) = families.iter().find(|f| &f.id == fam_id) else {
                continue;
            };
            for child_id in &fam.children {
                if !visited.insert(child_id.as_str()) {
                    continue;
                }
                descendants.push(RelativeEntry {
                    id: child_id.clone(),
                    name: format!(
                        "Gen {}: {}",
                        depth + 1,
                        display_member_summary(individuals, child_id)
                    ),
                });
                if let Some(child) = individuals.iter().find(|indi| &indi.id == child_id) {
                    queue.push_back((child, depth + 1));
                }
            }
        }
    }

    descendants
}

enum DetailRow {
    Field {
        label: &'static str,
        value: String,
    },
    SectionHeader {
        header: &'static str,
        select_index: Option<usize>,
    },
    Relative {
        name: String,
        index: usize,
    },
}

impl DetailRow {
    fn to_plain_text(&self) -> String {
        match self {
            Self::Field { label, value } => format!("{label}: {value}"),
            Self::SectionHeader { header, .. } => format!("{header}:"),
            Self::Relative { name, .. } => format!("  {name}"),
        }
    }
}

fn push_optional_row(rows: &mut Vec<DetailRow>, label: &'static str, value: Option<String>) {
    if let Some(value) = value {
        rows.push(DetailRow::Field { label, value });
    }
}

fn push_list_row(rows: &mut Vec<DetailRow>, label: &'static str, values: &[String]) {
    if !values.is_empty() {
        rows.push(DetailRow::Field {
            label,
            value: values.join(", "),
        });
    }
}

fn push_relatives_rows(
    rows: &mut Vec<DetailRow>,
    header: &'static str,
    entries: &[RelativeEntry],
    header_select_index: Option<usize>,
    base_index: usize,
) {
    if !entries.is_empty() {
        rows.push(DetailRow::SectionHeader {
            header,
            select_index: header_select_index,
        });
        for (offset, entry) in entries.iter().enumerate() {
            rows.push(DetailRow::Relative {
                name: entry.name.clone(),
                index: base_index + offset,
            });
        }
    }
}

fn person_pdf_filename(person: &Individual) -> String {
    let clean_id: String = person
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let base = if clean_id.is_empty() {
        "person".to_string()
    } else {
        clean_id
    };
    format!("{base}.pdf")
}

fn build_detail_rows(
    person: &Individual,
    individuals: &[Individual],
    families: &[Family],
) -> Vec<DetailRow> {
    let mut rows = Vec::new();
    let (mut family_members, spouse_families) = person_relatives(person, individuals, families);
    family_members.extend(spouse_families);
    let descendants = collect_descendants(person, individuals, families);
    push_optional_row(&mut rows, "ID", Some(person.id.clone()));
    push_optional_row(&mut rows, "Geni", person.geni_url());
    push_optional_row(&mut rows, "Full name", person.full_name.clone());
    push_optional_row(&mut rows, "Prefix", person.prefix.clone());
    push_optional_row(&mut rows, "Given name", person.given_name.clone());
    push_optional_row(&mut rows, "Surname", person.surname.clone());
    push_optional_row(&mut rows, "Married name", person.married_name.clone());
    push_optional_row(&mut rows, "Nickname", person.nickname.clone());
    push_optional_row(&mut rows, "Gender", person.gender.clone());
    push_optional_row(&mut rows, "Birth date", person.birth_date.clone());
    push_optional_row(&mut rows, "Birth place", person.birth_place.clone());
    push_optional_row(&mut rows, "Death date", person.death_date.clone());
    push_optional_row(&mut rows, "Death place", person.death_place.clone());
    push_optional_row(&mut rows, "Burial date", person.burial_date.clone());
    push_list_row(&mut rows, "Occupations", &person.occupations);
    push_list_row(&mut rows, "Residences", &person.residences);
    push_list_row(&mut rows, "Emails", &person.emails);
    push_relatives_rows(&mut rows, "Family", &family_members, Some(0), 1);
    let descendants_header_idx = if family_members.is_empty() {
        0
    } else {
        1 + family_members.len()
    };
    push_relatives_rows(
        &mut rows,
        "Descendants",
        &descendants,
        Some(descendants_header_idx),
        descendants_header_idx + 1,
    );
    for note in &person.notes {
        push_optional_row(&mut rows, "Note", Some(note.clone()));
    }
    rows
}

fn render_details(frame: &mut Frame, app: &App) {
    let mut lines = Vec::new();
    if let Some(person) = app.selected_individual() {
        let rows = build_detail_rows(person, &app.individuals, &app.families);
        for row in rows {
            match row {
                DetailRow::Field { label, value } => {
                    lines.push(Line::from(vec![
                        Span::styled(
                            format!("{label}: "),
                            Style::default().add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(value),
                    ]));
                }
                DetailRow::SectionHeader {
                    header,
                    select_index,
                } => {
                    let mut style = Style::default().add_modifier(Modifier::BOLD);
                    if select_index.is_some() && app.selected_relative == select_index {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    lines.push(Line::from(Span::styled(format!("{header}:"), style)));
                }
                DetailRow::Relative { name, index } => {
                    let style = if app.selected_relative == Some(index) {
                        Style::default().add_modifier(Modifier::REVERSED)
                    } else {
                        Style::default()
                    };
                    lines.push(Line::from(Span::styled(format!("  {name}"), style)));
                }
            }
        }
    }

    let title = match &app.status_message {
        Some(status) => format!("Person Details - {status}"),
        None => "Person Details".to_string(),
    };

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false })
        .scroll((app.detail_scroll, 0));

    frame.render_widget(paragraph, frame.area());
}

/// Runs the TUI draw and event loop until `app.should_quit` becomes `true`.
pub fn run_event_loop<B, F>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut next_event: F,
) -> io::Result<()>
where
    B: Backend,
    F: FnMut() -> io::Result<Event>,
{
    while !app.should_quit {
        terminal
            .draw(|frame| render(frame, app))
            .map_err(|e| io::Error::other(e.to_string()))?;
        if let Event::Key(key) = next_event()?
            && key.kind == KeyEventKind::Press
        {
            app.handle_key(key);
        }
    }
    Ok(())
}
