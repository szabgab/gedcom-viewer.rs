use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use gedcom_viewer::gedcom::{parse_gedcom, read_gedcom_file};
use gedcom_viewer::tui::{App, ViewMode, parse_cli_path, render, run_event_loop};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    buffer
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>()
}

#[test]
fn app_selection_and_key_handling() {
    let mut empty = App::new(vec![]);
    assert_eq!(empty.table_state.selected(), None);
    empty.select_next();
    empty.select_previous();
    assert_eq!(empty.table_state.selected(), None);

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::new(data.individuals);

    assert_eq!(app.table_state.selected(), Some(0));
    app.handle_key(KeyEvent::from(KeyCode::Up));
    assert_eq!(app.table_state.selected(), Some(0));

    app.handle_key(KeyEvent::from(KeyCode::Down));
    assert_eq!(app.table_state.selected(), Some(1));

    app.handle_key(KeyEvent::from(KeyCode::Char('x')));
    assert!(!app.should_quit);

    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert!(app.should_quit);
}

#[test]
fn parses_cli_path_arguments() {
    assert_eq!(
        parse_cli_path(["gedcom-viewer", "forest.ged"]),
        Ok(PathBuf::from("forest.ged"))
    );
    assert!(parse_cli_path(["gedcom-viewer"]).is_err());
    assert!(parse_cli_path(["gedcom-viewer", "a.ged", "b.ged"]).is_err());
}

#[test]
fn renders_synthetic_forest_people_table() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::new(data.individuals);

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();

    let text = buffer_text(&terminal);
    assert!(text.contains("People"));
    assert!(text.contains("Given name"));
    assert!(text.contains("Surname"));
    assert!(text.contains("Gender"));
    assert!(text.contains("Date of birth"));
    assert!(text.contains("Date of death"));
    assert!(text.contains("Arthur"));
    assert!(text.contains("Pendelton"));
    assert!(text.contains("14 MAY 1968"));
    assert!(text.contains("Edward"));
    assert!(text.contains("04 DEC 2012"));
}

#[test]
fn run_event_loop_processes_events_until_quit() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::new(data.individuals);

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut release_key = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    release_key.kind = KeyEventKind::Release;

    let mut events = VecDeque::from([
        Event::FocusGained,
        Event::Key(release_key),
        Event::Key(KeyEvent::from(KeyCode::Down)),
        Event::Key(KeyEvent::from(KeyCode::Char('q'))),
    ]);

    run_event_loop(&mut terminal, &mut app, || {
        Ok(events.pop_front().expect("unexpected event poll"))
    })
    .unwrap();

    assert!(app.should_quit);
    assert_eq!(app.table_state.selected(), Some(1));
}

#[test]
fn run_event_loop_propagates_draw_error() {
    struct FailingBackend;
    impl ratatui::backend::Backend for FailingBackend {
        type Error = std::io::Error;

        fn draw<'a, I>(&mut self, _content: I) -> std::io::Result<()>
        where
            I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>,
        {
            Err(std::io::Error::other("write failed"))
        }

        fn hide_cursor(&mut self) -> std::io::Result<()> {
            Ok(())
        }

        fn show_cursor(&mut self) -> std::io::Result<()> {
            Ok(())
        }

        fn get_cursor_position(&mut self) -> std::io::Result<ratatui::layout::Position> {
            Ok(ratatui::layout::Position::ORIGIN)
        }

        fn set_cursor_position<P: Into<ratatui::layout::Position>>(
            &mut self,
            _position: P,
        ) -> std::io::Result<()> {
            Ok(())
        }

        fn clear(&mut self) -> std::io::Result<()> {
            Ok(())
        }

        fn clear_region(
            &mut self,
            _clear_type: ratatui::backend::ClearType,
        ) -> std::io::Result<()> {
            Ok(())
        }

        fn size(&self) -> std::io::Result<ratatui::layout::Size> {
            Ok(ratatui::layout::Size::new(80, 24))
        }

        fn window_size(&mut self) -> std::io::Result<ratatui::backend::WindowSize> {
            Ok(ratatui::backend::WindowSize {
                columns_rows: ratatui::layout::Size::new(80, 24),
                pixels: ratatui::layout::Size::new(0, 0),
            })
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut terminal = Terminal::new(FailingBackend).unwrap();
    let mut app = App::new(vec![]);

    let err = run_event_loop(&mut terminal, &mut app, || unreachable!()).unwrap_err();
    assert!(err.to_string().contains("write failed"));
}

#[test]
fn page_up_page_down_home_and_end_navigation() {
    let mut empty = App::new(vec![]);
    empty.handle_key(KeyEvent::from(KeyCode::Home));
    empty.handle_key(KeyEvent::from(KeyCode::End));
    empty.handle_key(KeyEvent::from(KeyCode::PageDown));
    empty.handle_key(KeyEvent::from(KeyCode::PageUp));
    assert_eq!(empty.table_state.selected(), None);

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::new(data.individuals);

    // Render into a 100x8 terminal: 8 - 3 = 5 visible rows per page.
    let backend = TestBackend::new(100, 8);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    assert_eq!(app.page_size, 5);

    app.handle_key(KeyEvent::from(KeyCode::PageDown));
    assert_eq!(app.table_state.selected(), Some(5));

    app.handle_key(KeyEvent::from(KeyCode::PageDown));
    assert_eq!(app.table_state.selected(), Some(10));

    app.handle_key(KeyEvent::from(KeyCode::PageDown));
    assert_eq!(app.table_state.selected(), Some(11));

    app.handle_key(KeyEvent::from(KeyCode::PageUp));
    assert_eq!(app.table_state.selected(), Some(6));

    app.handle_key(KeyEvent::from(KeyCode::Home));
    assert_eq!(app.table_state.selected(), Some(0));

    app.handle_key(KeyEvent::from(KeyCode::End));
    assert_eq!(app.table_state.selected(), Some(11));
}

#[test]
fn enter_opens_person_details_and_esc_returns_to_list() {
    let mut empty = App::new(vec![]);
    empty.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(empty.view_mode, ViewMode::List);

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::new(data.individuals);

    // Select Edward (index 4) who has prefix, places, burial, occupation, and notes.
    for _ in 0..4 {
        app.handle_key(KeyEvent::from(KeyCode::Down));
    }
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.view_mode, ViewMode::Details);

    let backend = TestBackend::new(100, 25);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();

    let text = buffer_text(&terminal);
    assert!(text.contains("Person Details"));
    assert!(
        text.contains("Geni: https://www.geni.com/people/Edward-Pendelton/1000000000000000005")
    );
    assert!(text.contains("Dr."));
    assert!(text.contains("Edward"));
    assert!(text.contains("Bath, Somerset, United Kingdom"));
    assert!(text.contains("09 DEC 2012"));
    assert!(text.contains("Physician"));

    // Navigate relative selection and ignore unknown key in detail view.
    assert_eq!(app.selected_relative, Some(0));
    app.handle_key(KeyEvent::from(KeyCode::Down));
    assert_eq!(app.selected_relative, Some(1));
    app.handle_key(KeyEvent::from(KeyCode::Up));
    assert_eq!(app.selected_relative, Some(0));
    app.handle_key(KeyEvent::from(KeyCode::End));
    assert_eq!(app.selected_relative, Some(2));
    app.handle_key(KeyEvent::from(KeyCode::Home));
    assert_eq!(app.selected_relative, Some(0));
    app.handle_key(KeyEvent::from(KeyCode::Char('x')));
    assert_eq!(app.view_mode, ViewMode::Details);

    // Esc returns to list view.
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.view_mode, ViewMode::List);
    assert!(!app.should_quit);

    // q in detail view quits the application.
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    app.handle_key(KeyEvent::from(KeyCode::Char('q')));
    assert!(app.should_quit);

    // Person with no relatives scrolls detail_scroll on Down/Up/Home.
    let solo = parse_gedcom("0 @I1@ INDI\n1 NAME Solo /Person/\n0 TRLR\n");
    let mut solo_app = App::from_gedcom(solo);
    solo_app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(solo_app.selected_relative, None);
    solo_app.handle_key(KeyEvent::from(KeyCode::Down));
    assert_eq!(solo_app.detail_scroll, 1);
    solo_app.handle_key(KeyEvent::from(KeyCode::Up));
    assert_eq!(solo_app.detail_scroll, 0);
    solo_app.handle_key(KeyEvent::from(KeyCode::Down));
    solo_app.handle_key(KeyEvent::from(KeyCode::Home));
    assert_eq!(solo_app.detail_scroll, 0);
    solo_app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(solo_app.view_mode, ViewMode::Details);
}

fn buffer_lines(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

#[test]
fn profile_page_shows_family_member_names() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Select Julian (index 2): child in @F1@ (Arthur, Clara, Elena), spouse in @F4@ (Nora, Oliver).
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));

    let backend = TestBackend::new(120, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();

    let lines = buffer_lines(&terminal);
    assert!(lines.iter().any(|l| l.contains("Family:")));
    assert!(!lines.iter().any(|l| l.contains("Family (child):")));
    assert!(!lines.iter().any(|l| l.contains("Family (spouse):")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Father: Arthur Pendelton"))
    );
    assert!(lines.iter().any(|l| l.contains("  Mother: Clara Varga")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Sibling: Elena Pendelton"))
    );
    assert!(lines.iter().any(|l| l.contains("  Spouse: Nora Lindqvist")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Child: Oliver Pendelton"))
    );

    // Verify fallbacks: given-only, surname-only, nameless, unknown individual, and empty family.
    let edge_gedcom = parse_gedcom(
        "0 @I1@ INDI\n1 NAME /Doe/\n1 FAMS @F1@\n0 @I2@ INDI\n1 NAME Cher\n1 FAMS @F1@\n0 @I3@ INDI\n1 FAMS @F2@\n0 @I4@ INDI\n1 FAMC @F3@\n0 @F1@ FAM\n1 HUSB @I1@\n1 WIFE @I2@\n1 CHIL @I99@\n0 @F2@ FAM\n1 WIFE @I3@\n0 @F3@ FAM\n1 HUSB @I3@\n1 CHIL @I4@\n0 TRLR\n",
    );
    let mut edge_app = App::from_gedcom(edge_gedcom);

    // Select @I2@ (Cher) -> Family: Spouse: Doe, Child: @I99@ on separate lines
    edge_app.handle_key(KeyEvent::from(KeyCode::Down));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    terminal.draw(|frame| render(frame, &mut edge_app)).unwrap();
    let cher_lines = buffer_lines(&terminal);
    assert!(cher_lines.iter().any(|l| l.contains("Family:")));
    assert!(cher_lines.iter().any(|l| l.contains("  Spouse: Doe")));
    assert!(cher_lines.iter().any(|l| l.contains("  Child: @I99@")));

    // Select @I3@ (nameless, sole member of @F2@) -> Family: @F2@
    edge_app.handle_key(KeyEvent::from(KeyCode::Esc));
    edge_app.handle_key(KeyEvent::from(KeyCode::Down));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    terminal.draw(|frame| render(frame, &mut edge_app)).unwrap();
    let sole_lines = buffer_lines(&terminal);
    assert!(sole_lines.iter().any(|l| l.contains("Family:")));
    assert!(sole_lines.iter().any(|l| l.contains("  @F2@")));

    // Select @I1@ (husband of Cher) -> Family: Spouse: Cher, Child: @I99@
    edge_app.handle_key(KeyEvent::from(KeyCode::Esc));
    edge_app.handle_key(KeyEvent::from(KeyCode::Home));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    terminal.draw(|frame| render(frame, &mut edge_app)).unwrap();
    let doe_lines = buffer_lines(&terminal);
    assert!(doe_lines.iter().any(|l| l.contains("Family:")));
    assert!(doe_lines.iter().any(|l| l.contains("  Spouse: Cher")));
    assert!(doe_lines.iter().any(|l| l.contains("  Child: @I99@")));

    // Pressing Enter on selected relative ("Cher") opens Cher's profile.
    edge_app.handle_key(KeyEvent::from(KeyCode::Down));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(
        edge_app.selected_individual().map(|p| p.id.as_str()),
        Some("@I2@")
    );
    terminal.draw(|frame| render(frame, &mut edge_app)).unwrap();
    let switched_lines = buffer_lines(&terminal);
    assert!(switched_lines.iter().any(|l| l.contains("ID: @I2@")));
    assert!(switched_lines.iter().any(|l| l.contains("  Spouse: Doe")));

    // Pressing Enter on an unresolved relative (@I99@) stays on the current profile.
    edge_app.handle_key(KeyEvent::from(KeyCode::Down));
    edge_app.handle_key(KeyEvent::from(KeyCode::Down));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(
        edge_app.selected_individual().map(|p| p.id.as_str()),
        Some("@I2@")
    );

    // Select @I4@ (child of nameless @I3@) -> Family (child): Father: @I3@
    edge_app.handle_key(KeyEvent::from(KeyCode::Esc));
    edge_app.handle_key(KeyEvent::from(KeyCode::End));
    edge_app.handle_key(KeyEvent::from(KeyCode::Enter));
    terminal.draw(|frame| render(frame, &mut edge_app)).unwrap();
    let child_of_nameless = buffer_lines(&terminal);
    assert!(
        child_of_nameless
            .iter()
            .any(|l| l.contains("  Father: @I3@"))
    );
}

#[test]
fn detail_history_tracks_visits_and_less_than_goes_back() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Open Julian (index 2 -> @I1000000000000000003@).
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.table_state.selected(), Some(2));
    assert!(app.detail_history.is_empty());

    // Pressing '<' with empty history stays on Julian.
    app.handle_key(KeyEvent::from(KeyCode::Char('<')));
    assert_eq!(app.table_state.selected(), Some(2));

    // Enter on first relative (Father: Arthur Pendelton, index 1 after Family header).
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.detail_person_idx, Some(0));
    assert_eq!(app.detail_history, vec![2]);

    // Enter on Arthur's first relative (Father: Edward Pendelton, index 1 after Family header).
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.detail_person_idx, Some(4));
    assert_eq!(app.detail_history, vec![2, 0]);

    // '<' returns to Arthur (index 0).
    app.handle_key(KeyEvent::from(KeyCode::Char('<')));
    assert_eq!(app.detail_person_idx, Some(0));
    assert_eq!(app.detail_history, vec![2]);

    // '<' returns to Julian (index 2).
    app.handle_key(KeyEvent::from(KeyCode::Char('<')));
    assert_eq!(app.detail_person_idx, Some(2));
    assert!(app.detail_history.is_empty());

    // Navigating forward then pressing Esc clears history.
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.detail_history, vec![2]);
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.view_mode, ViewMode::List);
    assert!(app.detail_history.is_empty());
}

#[test]
fn search_filters_people_list_by_name() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();

    // Press '/' to enter search mode and type "varga" (case-insensitive).
    app.handle_key(KeyEvent::from(KeyCode::Char('/')));
    assert!(app.search_active);
    for ch in ['v', 'a', 'r', 'g', 'a', 'x'] {
        app.handle_key(KeyEvent::from(KeyCode::Char(ch)));
    }
    app.handle_key(KeyEvent::from(KeyCode::Backspace));
    app.handle_key(KeyEvent::from(KeyCode::Tab));
    assert_eq!(app.search_query, "varga");
    assert_eq!(app.filtered_indices(), vec![1, 6]);
    assert_eq!(app.table_state.selected(), Some(0));

    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let lines = buffer_lines(&terminal);
    assert!(lines.iter().any(|l| l.contains("Search")));
    assert!(lines.iter().any(|l| l.contains("/varga_")));
    assert!(lines.iter().any(|l| l.contains("Clara")));
    assert!(lines.iter().any(|l| l.contains("István")));
    assert!(!lines.iter().any(|l| l.contains("Arthur")));

    // Enter exits search input mode while keeping the filter active.
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert!(!app.search_active);
    assert_eq!(app.search_query, "varga");
    assert_eq!(
        app.selected_individual()
            .and_then(|p| p.given_name.as_deref()),
        Some("Clara")
    );

    // Select second filtered match (István Varga) and open his profile.
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.view_mode, ViewMode::Details);
    assert_eq!(
        app.selected_individual()
            .and_then(|p| p.given_name.as_deref()),
        Some("István")
    );

    // Return to list; Esc clears active filter without quitting.
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.view_mode, ViewMode::List);
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert!(!app.should_quit);
    assert!(app.search_query.is_empty());
    assert_eq!(app.filtered_indices().len(), 12);
}

#[test]
fn search_cancel_and_empty_results() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Query with no matches clears selection; Esc while typing cancels search.
    app.handle_key(KeyEvent::from(KeyCode::Char('/')));
    for ch in ['z', 'z', 'z'] {
        app.handle_key(KeyEvent::from(KeyCode::Char(ch)));
    }
    assert!(app.filtered_indices().is_empty());
    assert_eq!(app.table_state.selected(), None);
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert!(!app.search_active);
    assert!(app.search_query.is_empty());
    assert_eq!(app.table_state.selected(), Some(0));
}

#[test]
fn search_matches_accented_characters_using_ascii() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // "istvan" matches "István Varga" (index 6).
    app.handle_key(KeyEvent::from(KeyCode::Char('/')));
    for ch in ['i', 's', 't', 'v', 'a', 'n'] {
        app.handle_key(KeyEvent::from(KeyCode::Char(ch)));
    }
    assert_eq!(app.filtered_indices(), vec![6]);

    // "kovacs" matches "Erzsébet Kovács" (index 7).
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    app.handle_key(KeyEvent::from(KeyCode::Char('/')));
    for ch in ['k', 'o', 'v', 'a', 'c', 's'] {
        app.handle_key(KeyEvent::from(KeyCode::Char(ch)));
    }
    assert_eq!(app.filtered_indices(), vec![7]);
}

#[test]
fn profile_page_lists_all_descendants_across_generations() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Select Thomas Pendelton (index 9): 4 generations of descendants.
    for _ in 0..9 {
        app.handle_key(KeyEvent::from(KeyCode::Down));
    }
    app.handle_key(KeyEvent::from(KeyCode::Enter));

    let backend = TestBackend::new(120, 35);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();

    let lines = buffer_lines(&terminal);
    assert!(lines.iter().any(|l| l.contains("Descendants:")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Gen 1: Edward Pendelton"))
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Gen 2: Arthur Pendelton"))
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Gen 3: Julian Pendelton"))
    );
    assert!(lines.iter().any(|l| l.contains("  Gen 3: Elena Pendelton")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("  Gen 4: Oliver Pendelton"))
    );

    // Pressing End selects the last descendant (Oliver Pendelton) and Enter opens his profile.
    app.handle_key(KeyEvent::from(KeyCode::End));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(
        app.selected_individual()
            .and_then(|p| p.given_name.as_deref()),
        Some("Oliver")
    );

    // Cycle safety and missing family reference in descendants traversal.
    let cyclic = parse_gedcom(
        "0 @I1@ INDI\n1 NAME Root /One/\n1 FAMS @F1@\n1 FAMS @F_MISSING@\n0 @I2@ INDI\n1 NAME Child /Two/\n1 FAMS @F2@\n0 @F1@ FAM\n1 HUSB @I1@\n1 CHIL @I2@\n0 @F2@ FAM\n1 HUSB @I2@\n1 CHIL @I1@\n0 TRLR\n",
    );
    let mut cyclic_app = App::from_gedcom(cyclic);
    cyclic_app.handle_key(KeyEvent::from(KeyCode::Enter));
    terminal
        .draw(|frame| render(frame, &mut cyclic_app))
        .unwrap();
    let cyclic_lines = buffer_lines(&terminal);
    assert!(
        cyclic_lines
            .iter()
            .any(|l| l.contains("  Gen 1: Child Two"))
    );
    assert!(!cyclic_lines.iter().any(|l| l.contains("Gen 2:")));
}

#[test]
fn pressing_p_on_person_page_generates_pdf_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    let out_dir = std::env::temp_dir().join("gedcom_viewer_tui_pdf_test");
    std::fs::create_dir_all(&out_dir).unwrap();
    app.pdf_output_dir = out_dir.clone();

    // Open Edward Pendelton (index 4).
    for _ in 0..4 {
        app.handle_key(KeyEvent::from(KeyCode::Down));
    }
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    app.handle_key(KeyEvent::from(KeyCode::Char('p')));

    let expected_pdf = out_dir.join("I1000000000000000005.pdf");
    assert!(expected_pdf.exists());
    let pdf_text = String::from_utf8(std::fs::read(&expected_pdf).unwrap()).unwrap();
    assert!(pdf_text.starts_with("%PDF-1.4\n"));
    assert!(pdf_text.contains("Full name: Edward /Pendelton/"));
    assert!(pdf_text.contains("Given name: Edward"));
    assert!(pdf_text.contains("https://www.geni.com/people/Edward-Pendelton/1000000000000000005"));
    assert!(pdf_text.contains("Physician"));

    let backend = TestBackend::new(120, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let lines = buffer_lines(&terminal);
    assert!(lines.iter().any(|l| l.contains("Saved PDF:")));

    // Error path when output directory does not exist.
    app.pdf_output_dir = out_dir.join("nonexistent_subdir");
    app.handle_key(KeyEvent::from(KeyCode::Char('p')));
    assert!(
        app.status_message
            .as_deref()
            .is_some_and(|msg| msg.starts_with("PDF error:"))
    );

    // Fallback filename when ID has no alphanumeric characters, and no-op when no person selected.
    let mut weird = App::new(vec![gedcom_viewer::gedcom::Individual {
        id: "@@@".to_string(),
        ..Default::default()
    }]);
    weird.pdf_output_dir = out_dir.clone();
    weird.handle_key(KeyEvent::from(KeyCode::Enter));
    weird.handle_key(KeyEvent::from(KeyCode::Char('p')));
    assert!(out_dir.join("person.pdf").exists());

    weird.detail_person_idx = None;
    weird.status_message = None;
    weird.handle_key(KeyEvent::from(KeyCode::Char('p')));
    assert_eq!(weird.status_message, None);

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn pressing_h_shows_page_specific_help_and_closes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();

    // Help on List page.
    app.handle_key(KeyEvent::from(KeyCode::Char('h')));
    assert!(app.show_help);
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let list_help = buffer_text(&terminal);
    assert!(list_help.contains("Help - People List"));
    assert!(list_help.contains("Search people by name"));

    // Unhandled key in help keeps help open; 'h' closes it.
    app.handle_key(KeyEvent::from(KeyCode::Char('x')));
    assert!(app.show_help);
    app.handle_key(KeyEvent::from(KeyCode::Char('h')));
    assert!(!app.show_help);

    // Help on Details page.
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    app.handle_key(KeyEvent::from(KeyCode::Char('h')));
    assert!(app.show_help);
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let detail_help = buffer_text(&terminal);
    assert!(detail_help.contains("Help - Person Details"));
    assert!(detail_help.contains("Export the person's details to a PDF file"));
    assert!(detail_help.contains("Go back to the previously viewed person"));

    // Esc closes help back to Details; 'q' in help quits.
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert!(!app.show_help);
    assert_eq!(app.view_mode, ViewMode::Details);

    app.handle_key(KeyEvent::from(KeyCode::Char('h')));
    app.handle_key(KeyEvent::from(KeyCode::Char('q')));
    assert!(app.should_quit);
}

#[test]
fn pressing_enter_on_family_opens_family_list_view() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Open Julian Pendelton (index 2).
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Down));
    app.handle_key(KeyEvent::from(KeyCode::Enter));

    // Family header is selected by default (index 0); pressing Enter opens the family list.
    assert_eq!(app.selected_relative, Some(0));
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.view_mode, ViewMode::List);
    assert_eq!(app.filtered_indices(), vec![0, 1, 3, 8, 11]);

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let lines = buffer_lines(&terminal);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("The family of Julian Pendelton"))
    );
    assert!(lines.iter().any(|l| l.contains("Arthur")));
    assert!(lines.iter().any(|l| l.contains("Clara")));
    assert!(lines.iter().any(|l| l.contains("Elena")));
    assert!(lines.iter().any(|l| l.contains("Nora")));
    assert!(lines.iter().any(|l| l.contains("Oliver")));
    assert!(!lines.iter().any(|l| l.contains("Edward")));

    // Esc returns from the family list back to Julian's profile.
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.view_mode, ViewMode::Details);
    assert_eq!(app.detail_person_idx, Some(2));
    assert!(app.family_filter.is_none());
}

#[test]
fn pressing_enter_on_descendants_opens_descendants_list_view() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();
    let mut app = App::from_gedcom(data);

    // Open Thomas Pendelton (index 9): Family has 2 members (Beatrice, Edward), so Descendants header is at index 3.
    for _ in 0..9 {
        app.handle_key(KeyEvent::from(KeyCode::Down));
    }
    app.handle_key(KeyEvent::from(KeyCode::Enter));
    for _ in 0..3 {
        app.handle_key(KeyEvent::from(KeyCode::Down));
    }
    assert_eq!(app.selected_relative, Some(3));

    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    // Render while Descendants header (index 3) is selected, and while a relative (index 1) is selected.
    app.selected_relative = Some(1);
    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    app.selected_relative = Some(3);

    app.handle_key(KeyEvent::from(KeyCode::Enter));
    assert_eq!(app.view_mode, ViewMode::List);
    assert_eq!(app.filtered_indices(), vec![4, 0, 2, 3, 11]);

    terminal.draw(|frame| render(frame, &mut app)).unwrap();
    let lines = buffer_lines(&terminal);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("The descendants of Thomas Pendelton"))
    );
    assert!(lines.iter().any(|l| l.contains("Edward")));
    assert!(lines.iter().any(|l| l.contains("Arthur")));
    assert!(lines.iter().any(|l| l.contains("Julian")));
    assert!(lines.iter().any(|l| l.contains("Elena")));
    assert!(lines.iter().any(|l| l.contains("Oliver")));
    assert!(!lines.iter().any(|l| l.contains("Beatrice")));

    // Esc returns from the descendants list back to Thomas's profile.
    app.handle_key(KeyEvent::from(KeyCode::Esc));
    assert_eq!(app.view_mode, ViewMode::Details);
    assert_eq!(app.detail_person_idx, Some(9));
    assert!(app.family_filter.is_none());
}
