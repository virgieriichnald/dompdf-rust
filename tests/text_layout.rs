mod common;
use common::*;

#[test]
fn parses_important_and_text_features() {
    use html2pdf_rs::css::{Style, TextAlign, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations(
            "text-align:justify;text-indent:1cm;letter-spacing:2pt;white-space:pre",
        ),
        12.0,
    );
    assert_eq!(style.text_align, TextAlign::Justify);
    assert!((style.text_indent_pt() - 28.34645).abs() < 0.01);
    assert!((style.letter_spacing_pt() - 2.0).abs() < 0.001);
    assert_eq!(style.white_space, html2pdf_rs::css::WhiteSpace::Pre);

    let pdf = html2pdf_rs::render_html(
        "<style>p{color:red !important} p{color:blue}</style><p style=\"color:green\">X</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("1 0 0 rg"));
    assert!(!raw.contains("0 0 1 rg"));
    assert!(!raw.contains("0 0.5019608 0 rg"));
}

#[test]
fn applies_text_transform_values() {
    let uppercase =
        html2pdf_rs::render_html("<p style=\"text-transform:uppercase\">halo dunia</p>");
    let lowercase =
        html2pdf_rs::render_html("<p style=\"text-transform:lowercase\">HALO DUNIA</p>");
    let capitalize =
        html2pdf_rs::render_html("<p style=\"text-transform:capitalize\">halo dunia</p>");

    let uppercase = String::from_utf8_lossy(&uppercase);
    let lowercase = String::from_utf8_lossy(&lowercase);
    let capitalize = String::from_utf8_lossy(&capitalize);

    assert!(uppercase.contains("HALO") && uppercase.contains("DUNIA"));
    assert!(lowercase.contains("halo") && lowercase.contains("dunia"));
    assert!(capitalize.contains("Halo") && capitalize.contains("Dunia"));
}

#[test]
fn word_spacing_moves_following_words() {
    let normal = html2pdf_rs::render_html("<p>A B</p>");
    let spaced = html2pdf_rs::render_html("<p style=\"word-spacing:20pt\">A B</p>");
    let normal_matrices = text_matrices(&String::from_utf8_lossy(&normal));
    let spaced_matrices = text_matrices(&String::from_utf8_lossy(&spaced));

    assert!(normal_matrices.len() >= 3);
    assert!(spaced_matrices.len() >= 3);
    assert!(spaced_matrices[2].0 - normal_matrices[2].0 > 10.0);
}

#[test]
fn wraps_long_words_with_overflow_wrap_and_word_break() {
    let long = "x".repeat(150);
    let normal = html2pdf_rs::render_html(&format!("<div>{long}</div>"));
    let break_word = html2pdf_rs::render_html(&format!(
        "<div style=\"overflow-wrap:break-word\">{long}</div>"
    ));
    let break_all =
        html2pdf_rs::render_html(&format!("<div style=\"word-break:break-all\">{long}</div>"));
    let normal_matrices = text_matrices(&String::from_utf8_lossy(&normal));
    let break_word_matrices = text_matrices(&String::from_utf8_lossy(&break_word));
    let break_all_matrices = text_matrices(&String::from_utf8_lossy(&break_all));

    assert!(normal_matrices.len() <= 1);
    assert!(break_word_matrices.len() >= 2);
    assert!(break_all_matrices.len() >= 2);
}

#[test]
fn preserves_preformatted_whitespace_and_letter_spacing() {
    let pdf =
        html2pdf_rs::render_html("<p style=\"white-space:pre;letter-spacing:2pt\">a  b\nc</p>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.matches("( )").count() >= 2);
    assert!(raw.contains("2 Tc"));
}

#[test]
fn renders_text_decorations() {
    let pdf = html2pdf_rs::render_html(
        "<style>p { text-decoration: line-through overline }</style><p>Teks</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(Teks) Tj"));
    assert!(raw.matches(" l\nS").count() >= 2);
}

#[test]
fn vertical_align_sub_and_super_shift_baseline() {
    use html2pdf_rs::css::{Style, VerticalAlign, style_for};
    use scraper::Html;

    let document = Html::parse_fragment(
        "<span style=\"vertical-align:sub\">a</span><span style=\"vertical-align:super\">b</span>",
    );
    let root = document.root_element();
    let mut children = root.children().filter_map(scraper::ElementRef::wrap);
    let sub = children.next().unwrap();
    let sup = children.next().unwrap();
    let sub_style = style_for(&sub, &Style::default(), &[]);
    let sup_style = style_for(&sup, &Style::default(), &[]);
    assert_eq!(sub_style.vertical_align, VerticalAlign::Sub);
    assert_eq!(sup_style.vertical_align, VerticalAlign::Super);
    assert!(sub_style.baseline_shift < 0.0);
    assert!(sup_style.baseline_shift > 0.0);
}

#[test]
fn soft_hyphen_breaks_long_word_with_hyphen() {
    let pdf = html2pdf_rs::render_html("<div style=\"width:30px\">super&shy;kalifragilistik</div>");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(!raw.contains("(superkalifragilistik)"));
    assert!(raw.contains("(super-)"));
    assert!(raw.contains("(kalifragilistik)"));
}

#[test]
fn small_caps_uppercases_lowercase_letters() {
    let pdf = html2pdf_rs::render_html("<p style=\"font-variant:small-caps\">hello</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(!raw.contains("(hello)"));
    assert!(raw.contains("(ELLO)") || raw.contains("(HELLO)"));
}

#[test]
fn pre_line_collapses_spaces_and_keeps_newlines() {
    let pdf = html2pdf_rs::render_html("<p style=\"white-space:pre-line\">a    b\nc</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert_eq!(raw.matches("( ) Tj").count(), 1);
    assert!(raw.contains("(c) Tj"));
}

#[test]
fn pre_wrap_keeps_spaces() {
    let pdf = html2pdf_rs::render_html("<p style=\"white-space:pre-wrap\">a    b</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert_eq!(raw.matches("( ) Tj").count(), 4);
}

#[test]
fn superscript_grows_its_line() {
    let plain = html2pdf_rs::render_html("<p>x</p><p>z</p>");
    let raised = html2pdf_rs::render_html("<p>x<sup>y</sup></p><p>z</p>");
    let plain_y = text_matrices(&String::from_utf8_lossy(&plain))
        .last()
        .unwrap()
        .1;
    let raised_y = text_matrices(&String::from_utf8_lossy(&raised))
        .last()
        .unwrap()
        .1;
    assert!(
        raised_y < plain_y - 1.0,
        "plain {plain_y}, raised {raised_y}"
    );
}

#[test]
fn baseline_sits_0_95em_below_line_top_like_dompdf() {
    // dompdf (measured, Times New Roman): A4 top 787.89 minus 54pt margin, 12pt baseline at 776.485.
    let pdf = html2pdf_rs::render_html(
        "<p style=\"margin:0;font-size:12pt;font-family:'Times New Roman'\">Hg</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let (_, y) = *text_matrices(&raw).first().unwrap();
    assert!((y - 776.49).abs() < 0.1, "baseline was {y}");
}
