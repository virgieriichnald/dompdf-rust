mod common;
use common::*;

#[test]
fn applies_page_at_rule() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: letter landscape; margin: 1cm; }</style><p>Halaman</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("792 612"));
}

#[test]
fn paginates_long_content() {
    let html = format!(
        "<style>@page {{ margin: 0; }} p {{ margin: 0; }}</style>{}",
        "<p>Baris</p>".repeat(400)
    );
    let pdf = html2pdf_rs::render_html(&html);
    let raw = String::from_utf8_lossy(&pdf);
    let pages = raw.matches("/Type /Page").count() - raw.matches("/Type /Pages").count();

    assert!(pages >= 5, "expected at least 5 pages, got {pages}");
}

fn page_count(raw: &str) -> usize {
    raw.matches("/Type /Page").count() - raw.matches("/Type /Pages").count()
}

#[test]
fn applies_page_break_before_always() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }\
         .row { font-size: 10pt; line-height: 1.2; }</style>\
         <div class=\"row\">Satu</div>\
         <div class=\"row\" style=\"page-break-before: always\">Dua</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(page_count(&raw), 2);
}

#[test]
fn applies_break_before_alias() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }\
         .row { font-size: 10pt; line-height: 1.2; }</style>\
         <div class=\"row\">Satu</div>\
         <div class=\"row\" style=\"break-before: page\">Dua</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(page_count(&raw), 2);
}

#[test]
fn applies_page_break_after_always() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }\
         .row { font-size: 10pt; line-height: 1.2; }</style>\
         <div class=\"row\" style=\"page-break-after: always\">Satu</div>\
         <div class=\"row\">Dua</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(page_count(&raw), 2);
}

#[test]
fn ignores_forced_break_on_body() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }</style>\
         <body style=\"page-break-before: always\"><p>Isi</p></body>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(page_count(&raw), 1);
}

#[test]
fn applies_page_break_before_to_table_row() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }\
         td { font-size: 10pt; line-height: 1.2; padding: 0; }</style>\
         <table><tr><td>Satu</td></tr>\
         <tr style=\"page-break-before: always\"><td>Dua</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(page_count(&raw), 2);
}

#[test]
fn honors_orphans_when_breaking() {
    let lines = (1..=5)
        .map(|value| format!("F{value}"))
        .collect::<Vec<_>>()
        .join("<br>");
    let build = |orphans: u32| {
        html2pdf_rs::render_html(&format!(
            "<style>@page {{ size: 100pt 100pt; margin: 5pt; }}\
             div {{ font-size: 10pt; line-height: 1.2; }}\
             .keep {{ orphans: {orphans}; }}</style>\
             <div>{lines}</div><div class=\"keep\">A<br>B<br>C<br>D</div>"
        ))
    };

    let pdf_two = build(2);
    let pdf_four = build(4);
    let raw_two = String::from_utf8_lossy(&pdf_two);
    let raw_four = String::from_utf8_lossy(&pdf_four);

    assert_eq!(page_count(&raw_two), 2);
    assert_eq!(page_count(&raw_four), 1);
}

#[test]
fn honors_widows_when_breaking() {
    let lines = (1..=30)
        .map(|value| format!("L{value}"))
        .collect::<Vec<_>>()
        .join("<br>");
    let build = |widows: u32| {
        html2pdf_rs::render_html(&format!(
            "<style>@page {{ size: 100pt 100pt; margin: 5pt; }}\
             div {{ font-size: 10pt; line-height: 1.2; widows: {widows}; }}</style>\
             <div>{lines}</div>"
        ))
    };

    let pdf_one = build(1);
    let pdf_ten = build(10);
    let raw_one = String::from_utf8_lossy(&pdf_one);
    let raw_ten = String::from_utf8_lossy(&pdf_ten);

    assert!(
        page_count(&raw_ten) < page_count(&raw_one),
        "widows 10: {}, widows 1: {}",
        page_count(&raw_ten),
        page_count(&raw_one)
    );
}

#[test]
fn applies_page_margin_shorthand_per_side() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 200pt 200pt; margin: 10pt 20pt 30pt 40pt; }\
         div { font-size: 10pt; line-height: 1.2; margin: 0; }</style><div>A</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(!matrices.is_empty());
    assert!((matrices[0].0 - 40.0).abs() < 0.5);
}

#[test]
fn applies_page_margin_longhands_per_side() {
    let build = |top: u32, left: u32| {
        html2pdf_rs::render_html(&format!(
            "<style>@page {{ size: 200pt 200pt; margin: 0; margin-top: {top}pt; margin-left: {left}pt; }}\
             div {{ font-size: 10pt; line-height: 1.2; margin: 0; }}</style><div>A</div>"
        ))
    };

    let first = build(10, 20);
    let second = build(40, 50);
    let first_matrix = text_matrices(&String::from_utf8_lossy(&first))[0];
    let second_matrix = text_matrices(&String::from_utf8_lossy(&second))[0];

    assert!((second_matrix.0 - first_matrix.0 - 30.0).abs() < 0.5);
    assert!((second_matrix.1 - first_matrix.1 + 30.0).abs() < 0.5);
}

#[test]
fn applies_page_pseudo_and_named_rules() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 200pt 300pt } @page :first { size: 100pt 150pt }</style>\
         <p>Pertama</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("100 150"));

    let pdf = html2pdf_rs::render_html(
        "<style>@page cover { size: 300pt 400pt } body { page: cover }</style><p>Sampul</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("300 400"));
}

#[test]
fn fixed_elements_repeat_on_every_page() {
    let body = "<p>line</p>".repeat(120);
    let pdf = html2pdf_rs::render_html(&format!(
        "<div style=\"position:fixed;top:0;left:0\">F</div>{body}"
    ));
    let raw = String::from_utf8_lossy(&pdf);
    let pages = page_count(&raw);
    assert!(pages >= 2, "pages {pages}");
    assert_eq!(raw.matches("(F) Tj").count(), pages);
}
