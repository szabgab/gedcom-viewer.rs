use gedcom_viewer::pdf::{render_pdf_bytes, write_lines_pdf};

#[test]
fn renders_valid_single_and_multi_page_pdfs() {
    let empty_pdf = render_pdf_bytes(&[]);
    let empty_str = String::from_utf8(empty_pdf).unwrap();
    assert!(empty_str.starts_with("%PDF-1.4\n"));
    assert!(empty_str.contains("/Count 1"));
    assert!(empty_str.trim_end().ends_with("%%EOF"));

    // Generate enough lines to span multiple pages, including wrapping, escaping, and non-ASCII.
    let mut lines = vec![
        "Name: Gábor (Szabó) \\Test\t!".to_string(),
        "Long line: ".to_string() + &"word ".repeat(25),
        "Multi\nline".to_string(),
    ];
    for i in 0..55 {
        lines.push(format!("Line {i}"));
    }

    let multi_pdf = render_pdf_bytes(&lines);
    let multi_str = String::from_utf8(multi_pdf).unwrap();
    assert!(multi_str.contains("/Count 2"));
    assert!(multi_str.contains("Gabor \\(Szabo\\) \\\\Test !"));
    assert!(multi_str.contains("xref"));
    assert!(multi_str.contains("%%EOF"));

    let out_path = std::env::temp_dir().join("gedcom_viewer_pdf_unit_test.pdf");
    write_lines_pdf(&out_path, &lines).unwrap();
    let written = std::fs::read(&out_path).unwrap();
    assert!(written.starts_with(b"%PDF-1.4\n"));
    let _ = std::fs::remove_file(&out_path);
}
