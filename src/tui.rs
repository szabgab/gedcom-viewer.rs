use std::io;
use std::path::PathBuf;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Cell, Row, Table, TableState};
use ratatui::{Frame, Terminal, backend::Backend};

use crate::gedcom::Individual;

/// Application state for the genealogy TUI.
#[derive(Debug)]
pub struct App {
    /// List of individuals displayed in the table.
    pub individuals: Vec<Individual>,
    /// Selection and scroll state for the table widget.
    pub table_state: TableState,
    /// Number of visible data rows used for `PageUp` and `PageDown`.
    pub page_size: usize,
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
            table_state,
            page_size: 10,
            should_quit: false,
        }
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
        if !self.individuals.is_empty() {
            self.table_state.select(Some(0));
        }
    }

    /// Moves the selection to the last individual.
    pub fn select_last(&mut self) {
        if !self.individuals.is_empty() {
            self.table_state.select(Some(self.individuals.len() - 1));
        }
    }

    fn move_selection_by(&mut self, step: usize, forward: bool) {
        if self.individuals.is_empty() {
            return;
        }
        let max_index = self.individuals.len() - 1;
        let next = self.table_state.selected().map_or(0, |i| {
            if forward {
                i.saturating_add(step).min(max_index)
            } else {
                i.saturating_sub(step)
            }
        });
        self.table_state.select(Some(next));
    }

    /// Processes a key press event.
    pub fn handle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Down => self.select_next(),
            KeyCode::Up => self.select_previous(),
            KeyCode::PageDown => self.select_page_down(),
            KeyCode::PageUp => self.select_page_up(),
            KeyCode::Home => self.select_first(),
            KeyCode::End => self.select_last(),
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

/// Renders the people table to the given Ratatui frame.
pub fn render(frame: &mut Frame, app: &mut App) {
    app.page_size = frame.area().height.saturating_sub(3).max(1) as usize;
    let header = Row::new([
        "Given name",
        "Surname",
        "Gender",
        "Date of birth",
        "Date of death",
    ])
    .style(Style::default().add_modifier(Modifier::BOLD));

    let rows = app.individuals.iter().map(|person| {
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

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::bordered().title("People"))
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_stateful_widget(table, frame.area(), &mut app.table_state);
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
