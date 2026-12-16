mod common;
use common::*;

#[test]
fn renders_css_display_list_item() {
    let pdf = html2pdf_rs::render_html(
        "<style>.item { display: list-item; }</style><div class=\"item\">Item</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(raw.contains("Item"));
    assert!(matrices.len() >= 2);
}

#[test]
fn renders_list_items() {
    let pdf = html2pdf_rs::render_html("<ul><li>Satu</li><li>Dua</li></ul>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("Satu"));
    assert!(raw.contains("Dua"));
}

#[test]
fn applies_quotes_to_generated_content() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("quotes:\"[\" \"]\" \"{\" \"}\""),
        12.0,
    );
    assert_eq!(style.quotes[0], ("[".to_string(), "]".to_string()));
    assert_eq!(style.quotes[1], ("{".to_string(), "}".to_string()));

    let pdf = html2pdf_rs::render_html(
        "<style>q{quotes:\"[\" \"]\"}q:before{content:open-quote}q:after{content:close-quote}</style>\
         <q>Halo</q>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("["));
    assert!(raw.contains("]"));
}

#[test]
fn renders_ordered_list_markers() {
    let pdf = html2pdf_rs::render_html(
        "<ol start=\"3\" type=\"A\"><li>Satu</li><li>Dua</li></ol>\
         <ol reversed start=\"2\"><li>Tiga</li></ol>\
         <ol type=\"A\"><li value=\"5\">Lima</li><li>Enam</li></ol>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(C.)"));
    assert!(raw.contains("(D.)"));
    assert!(raw.contains("(2.)"));
    assert!(raw.contains("(E.)"));
    assert!(raw.contains("(F.)"));
}

#[test]
fn renders_pseudo_element_generated_content() {
    let pdf = html2pdf_rs::render_html(
        "<style>.item::before { content: '>> ' }\
         .item::after { content: attr(data-suffix) }</style>\
         <p class=\"item\" data-suffix=\" <<\">Tengah</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(>>)"));
    assert!(raw.contains("(Tengah)"));
    assert!(raw.contains("(<<)"));
}

#[test]
fn resolves_css_counters_in_generated_content() {
    let pdf = html2pdf_rs::render_html(
        "<style>body { counter-reset: n }\
         h1::before { counter-increment: n; content: '[' counter(n) ']' }</style><h1>X</h1>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("([1])"));
}

#[test]
fn renders_nested_counters() {
    let pdf = html2pdf_rs::render_html(
        "<style>section { counter-reset: bab }\
         section::before { counter-increment: bab; content: counters(bab, '.') ' ' }</style>\
         <section>Luar<section>Dalam</section></section>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(1)"));
    assert!(raw.contains("(1.1)"));
}

#[test]
fn supports_counter_set() {
    let pdf = html2pdf_rs::render_html(
        "<style>counter { counter-reset: x 0 }\
         p { counter-set: x 5; counter-increment: x }\
         p::before { content: counter(x) }</style>\
         <counter><p>A</p></counter>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(6)"));
}

#[test]
fn supports_multiple_counters_per_declaration() {
    let pdf = html2pdf_rs::render_html(
        "<style>body { counter-reset: a 1 b 7 }\
         p { counter-increment: a b 2 }\
         p::before { content: counter(a) '-' counter(b) }</style>\
         <p>A</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(2-9)"), "missing multiple counter values");
}

#[test]
fn supports_custom_counter_style() {
    let pdf = html2pdf_rs::render_html(
        "<style>@counter-style ticks { system: cyclic; symbols: '*' '+'; suffix: '' }\
         ol { list-style-type: ticks }\
         li::before { content: counter(list-item, ticks) }</style>\
         <ol><li>A</li><li>B</li></ol>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(*)"));
    assert!(raw.contains("(+)"));
}

#[test]
fn decimal_leading_zero_pads_markers() {
    let pdf = html2pdf_rs::render_html(
        "<ol style=\"list-style-type:decimal-leading-zero\"><li>a</li></ol>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("(01"));
}

#[test]
fn greek_markers_use_greek_letters() {
    let pdf = html2pdf_rs::render_html(
        "<ol style=\"list-style-type:lower-greek;font-family:'DejaVu Sans'\"><li>a</li></ol>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/FontFile2"));
    assert!(!raw.contains("(1"));
}

#[test]
fn no_open_quote_emits_nothing() {
    let pdf = html2pdf_rs::render_html(
        "<style>p::before{content:no-open-quote \"A\"}</style><p>B</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("(A) Tj"));
    assert!(!raw.contains("no-open"));
}

#[test]
fn no_close_quote_emits_nothing() {
    let pdf = html2pdf_rs::render_html(
        "<style>p::after{content:\"A\" no-close-quote}</style><p>B</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("(A) Tj"));
    assert!(!raw.contains("no-close"));
}
