use std::io;
use std::process::ExitCode;

use gedcom_viewer::gedcom::{Individual, read_gedcom_file};
use gedcom_viewer::tui::{App, parse_cli_path, run_event_loop};

fn run_with_args<I, S, F>(args: I, run_tui: F) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
    F: FnOnce(Vec<Individual>) -> io::Result<()>,
{
    let path = parse_cli_path(args)?;
    let data = match read_gedcom_file(&path) {
        Ok(data) => data,
        Err(e) => return Err(format!("Failed to read '{}': {e}", path.display())),
    };
    run_tui(data.individuals).map_err(|e| format!("TUI error: {e}"))
}

#[cfg(not(tarpaulin_include))]
fn run_terminal(individuals: Vec<Individual>) -> io::Result<()> {
    let mut terminal = ratatui::init();
    let mut app = App::new(individuals);
    let result = run_event_loop(&mut terminal, &mut app, crossterm::event::read);
    ratatui::restore();
    result
}

#[cfg(not(tarpaulin_include))]
fn main() -> ExitCode {
    if let Err(err) = run_with_args(std::env::args(), run_terminal) {
        eprintln!("{err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn run_with_args_loads_synthetic_gedcom_and_invokes_tui() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
        let args = ["gedcom-viewer", path.to_str().unwrap()];
        let mut count = 0;

        let res = run_with_args(args, |individuals| {
            count = individuals.len();
            Ok(())
        });

        assert_eq!(res, Ok(()));
        assert_eq!(count, 12);
    }

    #[test]
    fn run_with_args_reports_missing_argument() {
        let res = run_with_args(["gedcom-viewer"], |_| Ok(()));
        assert!(res.is_err());
    }

    #[test]
    fn run_with_args_reports_unreadable_file() {
        let res = run_with_args(["gedcom-viewer", "tests/data/missing.ged"], |_| Ok(()));
        assert!(res.unwrap_err().contains("Failed to read"));
    }

    #[test]
    fn run_with_args_reports_tui_error() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
        let args = ["gedcom-viewer", path.to_str().unwrap()];
        let res = run_with_args(args, |_| Err(io::Error::other("terminal failure")));
        assert_eq!(res.unwrap_err(), "TUI error: terminal failure");
    }
}
