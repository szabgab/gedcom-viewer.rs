use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use deunicode::deunicode_char;

const PAGE_WIDTH: i32 = 612;
const PAGE_HEIGHT: i32 = 792;
const MARGIN_LEFT: i32 = 50;
const MARGIN_TOP: i32 = 742;
const MARGIN_BOTTOM: i32 = 50;
const LINE_HEIGHT: i32 = 15;
const FONT_SIZE: i32 = 11;
const MAX_CHARS_PER_LINE: usize = 85;

/// Renders plain text lines into a valid multi-page PDF 1.4 byte buffer.
pub fn render_pdf_bytes(lines: &[String]) -> Vec<u8> {
    let wrapped = wrap_lines(lines);
    let lines_per_page = ((MARGIN_TOP - MARGIN_BOTTOM) / LINE_HEIGHT).max(1) as usize;
    let pages: Vec<&[String]> = if wrapped.is_empty() {
        vec![&[]]
    } else {
        wrapped.chunks(lines_per_page).collect()
    };

    build_pdf_document(&pages)
}

/// Writes plain text lines to a PDF file at `path`.
pub fn write_lines_pdf(path: &Path, lines: &[String]) -> io::Result<()> {
    let bytes = render_pdf_bytes(lines);
    fs::write(path, bytes)
}

fn wrap_lines(lines: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for line in lines {
        for raw_subline in line.split('\n') {
            if raw_subline.chars().count() <= MAX_CHARS_PER_LINE {
                result.push(raw_subline.to_string());
                continue;
            }
            let mut current = String::new();
            for word in raw_subline.split_whitespace() {
                let word_len = word.chars().count();
                let current_len = current.chars().count();
                if !current.is_empty() && current_len + 1 + word_len > MAX_CHARS_PER_LINE {
                    result.push(std::mem::take(&mut current));
                }
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
            if !current.is_empty() {
                result.push(current);
            }
        }
    }
    result
}

fn encode_pdf_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let mapped = if ch.is_ascii() {
            ch.to_string()
        } else {
            deunicode_char(ch).unwrap_or("?").to_string()
        };
        for c in mapped.chars() {
            match c {
                '\\' | '(' | ')' => {
                    out.push('\\');
                    out.push(c);
                }
                c if (' '..='~').contains(&c) => out.push(c),
                _ => out.push(' '),
            }
        }
    }
    out
}

fn build_page_stream(page_lines: &[String]) -> String {
    let mut stream = String::from("BT\n");
    let _ = writeln!(stream, "/F1 {FONT_SIZE} Tf");
    let _ = writeln!(stream, "{MARGIN_LEFT} {MARGIN_TOP} Td");
    let _ = writeln!(stream, "{LINE_HEIGHT} TL");
    for (idx, line) in page_lines.iter().enumerate() {
        if idx > 0 {
            stream.push_str("T*\n");
        }
        let escaped = encode_pdf_text(line);
        let _ = writeln!(stream, "({escaped}) Tj");
    }
    stream.push_str("ET\n");
    stream
}

fn build_pdf_document(pages: &[&[String]]) -> Vec<u8> {
    // Object IDs:
    // 1: Catalog
    // 2: Pages
    // 3: Font (Helvetica)
    // 4..: For each page i: (4 + 2*i) = Page, (5 + 2*i) = Content stream
    let page_count = pages.len();
    let total_objects = 3 + page_count * 2;

    let mut objects: Vec<String> = Vec::with_capacity(total_objects);
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());

    let kids: String = (0..page_count)
        .map(|i| format!("{} 0 R", 4 + i * 2))
        .collect::<Vec<_>>()
        .join(" ");
    objects.push(format!(
        "<< /Type /Pages /Kids [{kids}] /Count {page_count} >>"
    ));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());

    for (i, page_lines) in pages.iter().enumerate() {
        let page_obj_id = 4 + i * 2;
        let content_obj_id = page_obj_id + 1;
        let stream = build_page_stream(page_lines);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_obj_id} 0 R >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(total_objects + 1);
    offsets.push(0usize);

    for (idx, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        let _ = writeln!(pdf, "{} 0 obj\n{body}\nendobj", idx + 1);
    }

    let xref_offset = pdf.len();
    let _ = writeln!(pdf, "xref\n0 {}", total_objects + 1);
    let _ = writeln!(pdf, "0000000000 65535 f ");
    for offset in offsets.iter().skip(1) {
        let _ = writeln!(pdf, "{offset:010} 00000 n ");
    }
    let _ = writeln!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF",
        total_objects + 1
    );

    pdf.into_bytes()
}
