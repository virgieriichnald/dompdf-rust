mod common;
use common::{pdf_rects, text_matrices};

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
fn collapses_adjacent_vertical_margins() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 200pt 200pt; margin: 10pt; }\
         div { font-size: 10pt; line-height: 1.2; }</style>\
         <div style=\"margin-bottom: 30pt\">A</div>\
         <div style=\"margin-top: 50pt\">B</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 2);
    let gap = matrices[0].1 - matrices[1].1;
    assert!((gap - 62.0).abs() < 1.0, "expected 62pt gap, got {gap}");
}

#[test]
fn collapses_parent_and_first_child_top_margins() {
    let build = |nested: bool| {
        let body = if nested {
            "<div style=\"margin-top:40pt\"><div style=\"margin-top:20pt\">A</div></div>"
        } else {
            "<div style=\"margin-top:40pt\">A</div>"
        };
        html2pdf_rs::render_html(&format!(
            "<style>@page {{ size: 200pt 200pt; margin: 10pt; }}\
             div {{ font-size: 10pt; line-height: 1.2; margin: 0; }}</style>{body}"
        ))
    };

    let flat = build(false);
    let nested = build(true);
    let flat_y = text_matrices(&String::from_utf8_lossy(&flat))[0].1;
    let nested_y = text_matrices(&String::from_utf8_lossy(&nested))[0].1;

    assert!((flat_y - nested_y).abs() < 0.5);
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
fn renders_css_display_table_roles() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 200pt 200pt; margin: 10pt; }\
         .table { display: table; }\
         .header { display: table-header-group; }\
         .row { display: table-row; }\
         .cell { display: table-cell; }</style>\
         <div class=\"table\">\
           <div class=\"header\"><div class=\"row\"><div class=\"cell\">H</div></div></div>\
           <div class=\"row\"><div class=\"cell\">A</div><div class=\"cell\">BBBBB</div></div>\
         </div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(raw.contains("H"));
    assert!(raw.contains("A"));
    assert!(raw.contains("BBBBB"));
    assert!(matrices.len() >= 3);
    assert!((matrices[1].1 - matrices[2].1).abs() < 0.2);
    assert!(matrices[2].0 - matrices[1].0 > 10.0);
}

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
fn keeps_inline_block_content_on_the_same_line() {
    let pdf = html2pdf_rs::render_html(
        "<span>Sebelum</span><span style=\"display:inline-block\">Antara</span><span>Sesudah</span>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 3);
    assert!((matrices[0].1 - matrices[2].1).abs() < 0.2);
}

#[test]
fn applies_inline_style() {
    let pdf = html2pdf_rs::render_html(
        "<style>.merah { color: red; }</style><p class=\"merah\">Merah</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("Merah"));
}

#[test]
fn draws_non_solid_border_styles() {
    let style = "border:2pt";
    let text = "x".repeat(120);
    let solid = html2pdf_rs::render_html(&format!("<div style=\"{style} solid\">{text}</div>"));
    let dashed = html2pdf_rs::render_html(&format!("<div style=\"{style} dashed\">{text}</div>"));
    let dotted = html2pdf_rs::render_html(&format!("<div style=\"{style} dotted\">{text}</div>"));
    let double = html2pdf_rs::render_html(&format!("<div style=\"{style} double\">{text}</div>"));
    let solid_rects = pdf_rects(&String::from_utf8_lossy(&solid)).len();

    assert!(pdf_rects(&String::from_utf8_lossy(&dashed)).len() > solid_rects + 20);
    assert!(pdf_rects(&String::from_utf8_lossy(&dotted)).len() > solid_rects + 20);
    assert!(pdf_rects(&String::from_utf8_lossy(&double)).len() > solid_rects);
}

#[test]
fn draws_outline_with_offset() {
    let plain = html2pdf_rs::render_html("<div>x</div>");
    let outlined = html2pdf_rs::render_html(
        "<div style=\"outline:3pt dashed red;outline-offset:2pt\">x</div>",
    );
    let plain_rects = pdf_rects(&String::from_utf8_lossy(&plain)).len();
    let outlined_raw = String::from_utf8_lossy(&outlined);

    assert!(outlined_raw.contains("1 0 0 rg"));
    assert!(pdf_rects(&outlined_raw).len() > plain_rects);
}

#[test]
fn renders_table_with_colspan() {
    let pdf = html2pdf_rs::render_html(
        "<table border=\"1\"><tr><td colspan=\"2\">Atas</td></tr>\
         <tr><td>Kiri</td><td>Kanan</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("Atas"));
    assert!(raw.contains("Kiri"));
    assert!(raw.contains("Kanan"));
}

#[test]
fn renders_list_items() {
    let pdf = html2pdf_rs::render_html("<ul><li>Satu</li><li>Dua</li></ul>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("Satu"));
    assert!(raw.contains("Dua"));
}

#[test]
fn parses_extended_color_syntax() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("color: rgb(0 0 255 / 50%); background-color: hsl(0, 100%, 50%)"),
        12.0,
    );

    assert_eq!(style.color, [0.0, 0.0, 1.0]);
    assert_eq!(style.background, Some([1.0, 0.0, 0.0]));

    apply_declarations(
        &mut style,
        &parse_declarations("color: cmyk(0,1,1,0)"),
        12.0,
    );
    assert_eq!(style.color, [1.0, 0.0, 0.0]);
}

#[test]
fn applies_box_shorthand_and_unitless_line_height() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations(
            "margin: 1pt 2pt 3pt 4pt; padding: 5pt 6pt; font-size: large; line-height: 150%",
        ),
        12.0,
    );

    assert_eq!(style.margin_top_pt(), 1.0);
    assert_eq!(style.margin_right_pt(), 2.0);
    assert_eq!(style.margin_bottom_pt(), 3.0);
    assert_eq!(style.margin_left_pt(), 4.0);
    assert_eq!(style.padding_top_pt(), 5.0);
    assert_eq!(style.padding_right_pt(), 6.0);
    assert_eq!(style.padding_bottom_pt(), 5.0);
    assert_eq!(style.padding_left_pt(), 6.0);
    assert!((style.font_size - 14.4).abs() < 0.001);
    assert!((style.line_height - 1.5).abs() < 0.001);
}

#[test]
fn applies_presentational_attributes_with_css_precedence() {
    let pdf = html2pdf_rs::render_html("<p bgcolor=\"#ff0000\" align=\"center\">Teks</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("1 0 0 rg"));

    let pdf = html2pdf_rs::render_html(
        "<style>p{background-color:blue}</style><p bgcolor=\"red\">Teks</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("0 0 1 rg"));
    assert!(!raw.contains("1 0 0 rg"));

    let pdf =
        html2pdf_rs::render_html("<p bgcolor=\"red\" style=\"background-color:green\">Teks</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("0 0.5019608 0 rg"));
    assert!(!raw.contains("1 0 0 rg"));
}

#[test]
fn applies_html4_presentational_attributes() {
    use html2pdf_rs::css::{Style, TextAlign, VerticalAlign, WhiteSpace, style_for};
    use scraper::{Element, ElementRef, Html};

    let document = Html::parse_fragment(
        "<table width=\"200\" border=\"1\" cellpadding=\"4\" cellspacing=\"6\" bgcolor=\"#ff0000\">\
         <tr><td align=\"right\" valign=\"bottom\" nowrap>X</td></tr></table>",
    );
    let table = document.root_element().first_element_child().unwrap();
    let table_style = style_for(&table, &Style::default(), &[]);
    assert_eq!(table_style.background, Some([1.0, 0.0, 0.0]));
    assert!(table_style.border.is_some_and(|border| border.width == 1.0));
    // Bare HTML sizes are pixels: 6px = 4.5pt, 4px = 3pt, 200px = 150pt.
    assert!((table_style.border_spacing - 4.5).abs() < 0.001);
    assert!((table_style.padding_top_pt() - 3.0).abs() < 0.001);
    assert!((table_style.width_pt().unwrap() - 150.0).abs() < 0.001);

    let cell = table
        .descendants()
        .filter_map(ElementRef::wrap)
        .find(|element| element.value().name() == "td")
        .unwrap();
    let cell_style = style_for(&cell, &table_style, &[]);
    assert_eq!(cell_style.text_align, TextAlign::Right);
    assert_eq!(cell_style.vertical_align, VerticalAlign::Bottom);
    assert_eq!(cell_style.white_space, WhiteSpace::Nowrap);

    let font_document =
        Html::parse_fragment("<font face=\"Courier\" size=\"5\" color=\"blue\">X</font>");
    let font = font_document.root_element().first_element_child().unwrap();
    let font_style = style_for(&font, &Style::default(), &[]);
    assert_eq!(font_style.font_family, "Courier");
    assert!((font_style.font_size - 18.0).abs() < 0.001);
    assert_eq!(font_style.color, [0.0, 0.0, 1.0]);

    let image_document = Html::parse_fragment("<img align=\"top\" hspace=\"3\" vspace=\"5\">");
    let image = image_document.root_element().first_element_child().unwrap();
    let image_style = style_for(&image, &Style::default(), &[]);
    assert_eq!(image_style.vertical_align, VerticalAlign::Top);
    // hspace/vspace are pixels: 3px = 2.25pt, 5px = 3.75pt.
    assert!((image_style.margin_left_pt() - 2.25).abs() < 0.001);
    assert!((image_style.margin_top_pt() - 3.75).abs() < 0.001);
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
fn draws_box_shadow_behind_box() {
    let plain = String::from_utf8_lossy(&html2pdf_rs::render_html(
        "<style>div{width:60pt;height:20pt;background:#ffffff}</style><div>x</div>",
    ))
    .to_string();
    let shadowed = String::from_utf8_lossy(&html2pdf_rs::render_html(
        "<style>div{width:60pt;height:20pt;background:#ffffff;\
         box-shadow:2pt 3pt 4pt rgba(0,0,0,0.5)}</style><div>x</div>",
    ))
    .to_string();
    let plain_rects = pdf_rects(&plain);
    let shadow_rects = pdf_rects(&shadowed);
    assert!(shadow_rects.len() > plain_rects.len());
    assert!(
        shadow_rects
            .iter()
            .any(|rect| (rect[2] - 64.0).abs() < 0.2 && rect[3] > 14.5)
    );
}

#[test]
fn draws_text_shadow_behind_text() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("text-shadow:1pt 2pt 3pt red"),
        12.0,
    );
    assert_eq!(style.text_shadow.len(), 1);
    assert_eq!(style.text_shadow[0].offset_x, 1.0);
    assert_eq!(style.text_shadow[0].offset_y, 2.0);
    assert_eq!(style.text_shadow[0].blur, 3.0);

    let plain = String::from_utf8_lossy(&html2pdf_rs::render_html(
        "<p style=\"color:#000000\">Halo</p>",
    ))
    .to_string();
    let shadowed = String::from_utf8_lossy(&html2pdf_rs::render_html(
        "<p style=\"color:#000000;text-shadow:1pt 2pt red\">Halo</p>",
    ))
    .to_string();
    assert!(shadowed.matches("Tj").count() > plain.matches("Tj").count());
}

#[test]
fn applies_table_layout_and_caption_properties() {
    use html2pdf_rs::css::{CaptionSide, EmptyCells, Style, TableLayout, style_for};
    use scraper::{Element, Html};

    let document = Html::parse_fragment(
        "<table style=\"table-layout:fixed;caption-side:bottom;empty-cells:hide\">\
         <caption>Judul</caption><tr><td></td></tr></table>",
    );
    let table = document.root_element().first_element_child().unwrap();
    let table_style = style_for(&table, &Style::default(), &[]);
    assert_eq!(table_style.table_layout, TableLayout::Fixed);
    assert_eq!(table_style.caption_side, CaptionSide::Bottom);
    assert_eq!(table_style.empty_cells, EmptyCells::Hide);

    let caption = table
        .descendants()
        .filter_map(scraper::ElementRef::wrap)
        .find(|element| element.value().name() == "caption")
        .unwrap();
    let caption_style = style_for(&caption, &table_style, &[]);
    assert_eq!(caption_style.caption_side, CaptionSide::Bottom);

    let pdf = html2pdf_rs::render_html(
        "<table style=\"table-layout:fixed;width:200pt\"><tr>\
         <td style=\"width:60pt\">A</td><td>B</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let positions = text_matrices(&raw);
    assert!(positions.len() >= 2);
    assert!((positions[1].0 - positions[0].0 - 60.0).abs() < 2.0);

    let pdf = html2pdf_rs::render_html(
        "<table><caption>Judul Tabel</caption><tr><td>A</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("Judul"));
    assert!(raw.contains("Tabel"));
}

#[test]
fn applies_box_sizing_and_list_style_shorthand() {
    use base64::Engine;
    use html2pdf_rs::css::{
        BoxSizing, ListStyle, ListStylePosition, Style, apply_declarations, parse_declarations,
    };
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations(
            "box-sizing:border-box;width:100px;padding:10px;border:2px solid black",
        ),
        12.0,
    );
    assert_eq!(style.box_sizing, BoxSizing::BorderBox);
    assert!((style.width_pt().unwrap() - 57.0).abs() < 0.01);

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("list-style:square inside url(marker.png)"),
        12.0,
    );
    assert_eq!(style.list_style, ListStyle::Square);
    assert_eq!(style.list_style_position, ListStylePosition::Inside);
    assert_eq!(style.list_style_image.as_deref(), Some("marker.png"));

    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(&[255, 0, 0, 255], 1, 1, ExtendedColorType::Rgba8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html(&format!(
        "<style>li{{list-style-image:url(data:image/png;base64,{encoded})}}</style>\
         <ol><li>X</li></ol>"
    ));
    assert!(String::from_utf8_lossy(&pdf).contains("/Subtype /Image"));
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
fn applies_media_rules_and_conditional_imports() {
    use std::fs;

    let pdf = html2pdf_rs::render_html(
        "<style>@media screen { p { color: blue } }\
         @media print and (min-width: 100px) { p { color: red } }</style><p>Media</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("1 0 0 rg"));
    assert!(!raw.contains("0 0 1 rg"));

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-media-{}", std::process::id()));
    let css = directory.join("css");
    fs::create_dir_all(&css).unwrap();
    fs::write(
        css.join("main.css"),
        "@import url('print.css') print; @import url('screen.css') screen;",
    )
    .unwrap();
    fs::write(css.join("print.css"), "p { color: green }").unwrap();
    fs::write(css.join("screen.css"), "p { color: blue }").unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<link rel=\"stylesheet\" href=\"css/main.css\"><p>Impor</p>",
        &directory,
    );
    let raw = String::from_utf8_lossy(&pdf);
    fs::remove_dir_all(&directory).unwrap();

    assert!(raw.contains("0 0.5019608 0 rg"));
    assert!(!raw.contains("0 0 1 rg"));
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
fn resolves_css_variables_and_calc() {
    let pdf = html2pdf_rs::render_html(
        "<style>:root { --warna: red; --ukuran: 20pt }\
         p { color: var(--warna); font-size: calc(var(--ukuran) + 4pt) }</style><p>Variabel</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("24 Tf"));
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
fn applies_relative_positioning_offsets() {
    let pdf =
        html2pdf_rs::render_html("<div style=\"position:relative;left:40pt;top:10pt\">Geser</div>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("1 0 0 1 94 "));
}

#[test]
fn parses_css_box_dimensions() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations(
            "width:120pt;height:60pt;min-width:80pt;max-width:200pt;min-height:40pt;max-height:100pt",
        ),
        12.0,
    );
    assert_eq!(style.width_pt(), Some(120.0));
    assert_eq!(style.height_pt(), Some(60.0));

    style.width = None;
    assert_eq!(style.width_pt(), Some(80.0));
    style.max_width = None;
    assert_eq!(style.width_pt(), Some(80.0));
    style.min_width = None;
    assert_eq!(style.width_pt(), None);

    style.containing_width = 400.0;
    style.width = Some(html2pdf_rs::css::parse_length("50%").unwrap());
    assert_eq!(style.width_pt(), Some(200.0));
}

#[test]
fn css_width_constrains_block_and_wraps_text() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"width:120pt;background:red\">AAAA BBBB CCCC DDDD EEEE</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let rect = pdf_rects(&raw)[0];
    let matrices = text_matrices(&raw);

    assert!((rect[2] - 120.0).abs() < 0.5, "rect={rect:?}");
    assert!(matrices.len() > 1, "matrices={matrices:?}");
}

#[test]
fn css_max_width_clamps_background() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"max-width:100pt;background:red\">AAAA BBBB CCCC DDDD EEEE FFFF</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let rect = pdf_rects(&raw)[0];

    assert!((rect[2] - 100.0).abs() < 0.5, "rect={rect:?}");
}

#[test]
fn css_height_reserves_vertical_space() {
    let render = |height: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<div style=\"{height};background:red\">x</div><p>Setelah</p>"
        ));
        text_matrices(&String::from_utf8_lossy(&pdf))
            .into_iter()
            .map(|matrix| matrix.1)
            .fold(f32::INFINITY, f32::min)
    };

    let auto = render("");
    let fixed = render("height:80pt");
    assert!(fixed < auto - 60.0, "auto={auto} fixed={fixed}");
}

#[test]
fn css_dimensions_size_absolute_overlay() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"position:absolute;left:10pt;top:10pt;width:100pt;height:50pt;\
         background:red\">x</div>",
    );
    let rect = pdf_rects(&String::from_utf8_lossy(&pdf))[0];

    assert!((rect[2] - 100.0).abs() < 0.5, "rect={rect:?}");
    assert!((rect[3] - 50.0).abs() < 0.5, "rect={rect:?}");
}

#[test]
fn renders_absolute_overlay_with_z_index() {
    let pdf = html2pdf_rs::render_html(
        "<style>.box { position: absolute; left: 120pt; top: 30pt; z-index: 5 }</style>\
         <p>Isi</p><div class=\"box\">Overlay</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("1 0 0 1 174 "));
    assert!(raw.find("(Isi)").unwrap() < raw.find("(Overlay)").unwrap());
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
fn sizes_table_columns_from_content() {
    let pdf = html2pdf_rs::render_html("<table><tr><td>A</td><td>BBBBBBBBBB</td></tr></table>");
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 2);
    assert!(matrices[1].0 - matrices[0].0 > 40.0);
    assert!(matrices[1].0 - matrices[0].0 < 150.0);
}

#[test]
fn aligns_table_cell_content_to_bottom() {
    let pdf = html2pdf_rs::render_html(
        "<style>td { vertical-align: bottom }</style>\
         <table><tr><td>A</td><td>B<br>C<br>D</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 4);
    assert!((matrices[0].1 - matrices.last().unwrap().1).abs() < 0.2);
}

#[test]
fn repeats_table_header_across_pages() {
    let rows = (1..=60)
        .map(|index| format!("<tr><td>R{index}</td></tr>"))
        .collect::<String>();
    let pdf = html2pdf_rs::render_html(&format!(
        "<table><thead><tr><th>Header</th></tr></thead><tbody>{rows}</tbody></table>"
    ));
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.matches("(Header)").count() >= 2);
    // Every repeat sits at the top of its page, never at the bottom of the previous one.
    let header_ys = raw
        .match_indices("(Header) Tj")
        .map(|(index, _)| text_matrices(&raw[..index]).last().unwrap().1)
        .collect::<Vec<_>>();
    assert!(header_ys.iter().all(|y| (y - header_ys[0]).abs() < 0.01), "{header_ys:?}");
}

#[test]
fn collapsed_table_cells_match_dompdf_positions() {
    // Positions measured from dompdf 3.x output for the same document.
    let pdf = html2pdf_rs::render_html(
        "<style>@page{margin:36pt} body{margin:0;font-family:'Times New Roman';font-size:9pt} \
         p{margin:0 0 8pt 0} table{border-collapse:collapse;width:100%} \
         th,td{border:1px solid #000;padding:4px 6px}</style><p>Sub</p>\
         <table><thead><tr><th>No</th><th>Tanggal</th></tr></thead>\
         <tbody><tr><td>1</td><td>02/02/2026</td></tr></tbody></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let at = |text: &str| {
        let index = raw.find(&format!("({text}) Tj")).unwrap();
        *text_matrices(&raw[..index]).last().unwrap()
    };
    for (text, x, y) in [
        ("No", 106.69, 774.89),
        ("Tanggal", 357.7, 774.89),
        ("1", 41.25, 757.45),
        ("02/02/2026", 192.87, 757.45),
    ] {
        let (actual_x, actual_y) = at(text);
        assert!((actual_x - x).abs() < 0.05 && (actual_y - y).abs() < 0.05, "{text}: {actual_x},{actual_y}");
    }
}

#[test]
fn applies_rgba_alpha_to_text_background_and_border() {
    let pdf = html2pdf_rs::render_html(
        "<style>p { color: rgba(255,0,0,0.5); background-color: rgba(0,0,255,0.25); \
         border: 1pt solid rgba(0,128,0,0.75) }</style><p>Alfa</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/ca 0.5"));
    assert!(raw.contains("/ca 0.25"));
    assert!(raw.contains("/ca 0.75"));
}

#[test]
fn wraps_text_around_floats() {
    let pdf = html2pdf_rs::render_html(
        "<div style='float:left;border:1pt solid black;padding:4pt'>FLOATING</div>\
         <p>AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);
    let first_text_x = matrices.first().map(|(x, _)| *x).unwrap_or(0.0);

    assert!(first_text_x > 100.0, "x={first_text_x}");
}

#[test]
fn positions_float_and_respects_clear() {
    let pdf = html2pdf_rs::render_html(
        "<style>.f { float: left; border: 1pt solid black } \
         .c { clear: both }</style><div class=\"f\">F</div><p class=\"c\">Setelah</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 2);
    assert!(matrices[1].1 > matrices[0].1);
}

#[test]
fn stacks_floats_on_the_same_side() {
    let render = |floats: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<style>.f {{ float: left; border: 1pt solid black }} \
             .c {{ clear: left }}</style>{floats}<p class=\"c\">Setelah</p>"
        ));
        let raw = String::from_utf8_lossy(&pdf);
        text_matrices(&raw)
            .into_iter()
            .map(|matrix| matrix.1)
            .fold(f32::INFINITY, f32::min)
    };

    let one = render("<div class=\"f\">Satu</div>");
    let two = render("<div class=\"f\">Satu</div><div class=\"f\">Dua</div>");
    assert!(two < one - 10.0);
}

#[test]
fn floats_respect_horizontal_margins() {
    let render = |margin: u32| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<style>.f {{ float: left; margin-right: {margin}pt }}</style>\
             <div class=\"f\">F</div><p>Teks</p>"
        ));
        text_matrices(&String::from_utf8_lossy(&pdf))
            .into_iter()
            .map(|matrix| matrix.0)
            .fold(0.0f32, f32::max)
    };

    let narrow = render(0);
    let wide = render(80);
    assert!(wide > narrow + 60.0, "narrow={narrow} wide={wide}");
}

#[test]
fn clear_respects_float_bottom_margin() {
    let render = |margin: u32| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<style>.f {{ float: left; margin-bottom: {margin}pt }} \
             .c {{ clear: left }}</style><div class=\"f\">F</div><p class=\"c\">Setelah</p>"
        ));
        text_matrices(&String::from_utf8_lossy(&pdf))
            .into_iter()
            .map(|matrix| matrix.1)
            .fold(f32::INFINITY, f32::min)
    };

    let tight = render(0);
    let roomy = render(60);
    assert!(roomy < tight - 45.0, "tight={tight} roomy={roomy}");
}

#[test]
fn absolute_overlay_uses_full_available_width() {
    let text = "A".repeat(90);
    let pdf = html2pdf_rs::render_html(&format!(
        "<div style=\"position:absolute;left:0;top:0\">{text}</div>"
    ));
    let matrices = text_matrices(&String::from_utf8_lossy(&pdf));

    assert_eq!(matrices.len(), 1, "matrices={matrices:?}");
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
fn resolves_calc_percent_against_containing_width() {
    let plain = html2pdf_rs::render_html("<p style=\"margin-top:1pt\">Atas</p>");
    let calculated = html2pdf_rs::render_html("<p style=\"margin-top:calc(10% + 1pt)\">Atas</p>");
    let plain_y = text_matrices(&String::from_utf8_lossy(&plain))[0].1;
    let calculated_y = text_matrices(&String::from_utf8_lossy(&calculated))[0].1;
    let shift = plain_y - calculated_y;

    assert!(shift > 40.0 && shift < 60.0);
}

#[test]
fn renders_individual_border_radius_corners() {
    let uniform = html2pdf_rs::render_html(
        "<p style=\"border:1pt solid black;border-radius:2pt\">RRRRRRRRRRRRRRRRRRRRRRRRRRRR</p>",
    );
    let corners = html2pdf_rs::render_html(
        "<p style=\"border:1pt solid black;border-radius:2pt 4pt 6pt 8pt\">RRRRRRRRRRRRRRRRRRRRRRRRRRRR</p>",
    );
    let raw = String::from_utf8_lossy(&corners);

    assert_ne!(uniform, corners);
    assert!(raw.contains(" c"));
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
fn visibility_hidden_hides_text_but_keeps_space() {
    let pdf = html2pdf_rs::render_html(
        "<p><span style=\"visibility:hidden\">Ghost</span> Shown</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(!raw.contains("(Ghost)"));
    assert!(raw.contains("(Shown)"));
}

#[test]
fn overflow_hidden_clips_content() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"width:100px;overflow:hidden\">Clipped text here</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains(" re"));
    assert!(raw.contains("W\nn"));
}

#[test]
fn rotate_transform_emits_rotation_matrix() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"transform:rotate(90deg)\">Turned</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains(" cm"));
    assert!(raw.contains("-1 1 "));
}

#[test]
fn media_type_option_selects_matching_media_rules() {
    let html = "<style>@media screen{p{color:red}}</style><p>Teks</p>";
    let base = std::path::Path::new(".");
    let screen = html2pdf_rs::Options::default().media_type("screen");
    let raw = String::from_utf8_lossy(&html2pdf_rs::render_html_with_options(html, base, &screen))
        .into_owned();
    assert!(raw.contains("1 0 0 rg"));

    let print = html2pdf_rs::Options::default().media_type("print");
    let raw = String::from_utf8_lossy(&html2pdf_rs::render_html_with_options(html, base, &print))
        .into_owned();
    assert!(!raw.contains("1 0 0 rg"));
}

#[test]
fn debug_layout_draws_extra_boxes() {
    let html = "<p>Box</p>";
    let plain = html2pdf_rs::render_html(html);
    let debug = html2pdf_rs::render_html_with_options(
        html,
        std::path::Path::new("."),
        &html2pdf_rs::Options::default().debug_layout(),
    );
    assert_ne!(plain, debug);
}

#[test]
fn currentcolor_border_uses_text_colour() {
    let pdf = html2pdf_rs::render_html(
        "<p style=\"color:red;border:1px solid currentcolor\">X</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.matches("1 0 0 rg").count() >= 2);
}

#[test]
fn per_side_border_colours_are_drawn() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"border-width:1px;border-style:solid;border-top-color:red;border-bottom-color:blue\">X</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("0 0 1 rg"));
}

#[test]
fn border_width_and_colour_accept_one_to_four_values() {
    use html2pdf_rs::css::{Style, style_for};
    use scraper::{Element, Html};

    let document = Html::parse_fragment(
        "<div style=\"border-style:solid;border-width:1px 5px;border-color:red blue\">X</div>",
    );
    let element = document.root_element().first_element_child().unwrap();
    let border = style_for(&element, &Style::default(), &[]).border.unwrap();
    assert!((border.side_width(0) - 0.75).abs() < 0.001);
    assert!((border.side_width(1) - 3.75).abs() < 0.001);
    assert_eq!(border.side_color(0), [1.0, 0.0, 0.0]);
    assert_eq!(border.side_color(1), [0.0, 0.0, 1.0]);
}

#[test]
fn bordered_block_draws_top_and_bottom_once() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"width:60px;border:2px solid red\">lorem ipsum dolor sit amet consectetur</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    // One rect per line for each side edge, plus one top and one bottom for the block.
    let mut ys: Vec<i64> = text_matrices(&raw).iter().map(|(_, y)| (*y * 10.0) as i64).collect();
    ys.sort();
    ys.dedup();
    let lines = ys.len();
    assert!(lines > 1, "text should wrap");
    assert_eq!(pdf_rects(&raw).len(), 2 * lines + 2);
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
fn table_honours_left_margin() {
    let plain = html2pdf_rs::render_html("<table><tr><td>X</td></tr></table>");
    let shifted = html2pdf_rs::render_html(
        "<table style=\"margin-left:50px\"><tr><td>X</td></tr></table>",
    );
    let plain_x = text_matrices(&String::from_utf8_lossy(&plain)).last().unwrap().0;
    let shifted_x = text_matrices(&String::from_utf8_lossy(&shifted)).last().unwrap().0;
    // 50px is 37.5pt; the margin must be applied once, not twice.
    assert!((shifted_x - plain_x - 37.5).abs() < 0.1, "shift was {}", shifted_x - plain_x);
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

#[test]
fn per_corner_radius_draws_curves() {
    let plain = html2pdf_rs::render_html(
        "<div style=\"border:1px solid red;width:100px\">X</div>",
    );
    let rounded = html2pdf_rs::render_html(
        "<div style=\"border:1px solid red;width:100px;border-top-left-radius:10px\">X</div>",
    );
    let plain = String::from_utf8_lossy(&plain).matches(" c\n").count();
    let rounded_raw = String::from_utf8_lossy(&rounded).to_string();
    let rounded_count = rounded_raw.matches(" c\n").count();
    assert!(rounded_count > plain, "plain {plain}, rounded {rounded_count}");
    // The rounded path starts at (left + radius, top). Only the top-left corner is
    // rounded, so a curve must end on that same top edge at that same x.
    let start = rounded_raw.lines().find(|line| line.ends_with(" m")).unwrap();
    let mut parts = start.split_whitespace();
    let (x, y) = (parts.next().unwrap(), parts.next().unwrap());
    assert!(
        rounded_raw.lines().any(|line| line.ends_with(&format!(" {x} {y} c"))),
        "no curve at the top-left corner"
    );
}

#[test]
fn inset_shorthand_sets_all_offsets() {
    use html2pdf_rs::css::{Style, style_for};
    use scraper::{Element, Html};

    let document = Html::parse_fragment("<div style=\"position:absolute;inset:10px 20px\">X</div>");
    let element = document.root_element().first_element_child().unwrap();
    let style = style_for(&element, &Style::default(), &[]);
    assert!(style.offset_top.is_some() && style.offset_bottom.is_some());
    assert!(style.offset_left.is_some() && style.offset_right.is_some());
    assert_eq!(format!("{:?}", style.offset_top), format!("{:?}", style.offset_bottom));
    assert_eq!(format!("{:?}", style.offset_left), format!("{:?}", style.offset_right));
}

#[test]
fn centred_text_in_table_cell_stays_in_its_cell() {
    // The first cell is about 40pt wide at the page's left margin; its centred text must
    // stay inside it, not centre on the whole page width.
    let pdf = html2pdf_rs::render_html(
        "<table><tr><td style=\"text-align:center\">1</td><td>Wide column text here</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let (x, _) = *text_matrices(&raw).first().unwrap();
    assert!(x > 36.0 && x < 80.0, "centred cell text at x {x}");
}

#[test]
fn deep_nesting_renders_without_stack_overflow() {
    let depth = 5000;
    let html = format!("{}deepest{}", "<div>".repeat(depth), "</div>".repeat(depth));
    let raw = String::from_utf8_lossy(&html2pdf_rs::render_html(&html)).into_owned();

    assert!(raw.contains("(deepest)"));
}

#[test]
fn colspan_and_rowspan_add_columns_instead_of_dropping_cells() {
    let pdf = html2pdf_rs::render_html(
        "<table><tr><td colspan=\"2\">AAA</td><td>BBB</td></tr><tr><td>a</td><td>b</td></tr></table>\
         <table><tr><td rowspan=\"2\">A</td><td>B</td></tr><tr><td>C</td><td>DDD</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(BBB)"));
    assert!(raw.contains("(DDD)"));
}

#[test]
fn rowspan_cell_is_drawn_once_and_centred_like_dompdf() {
    // Positions measured from dompdf 3.x output for the same document.
    let pdf = html2pdf_rs::render_html(
        "<style>@page{margin:36pt} body{margin:0;font-family:'Times New Roman';font-size:10pt} \
         table{border-collapse:collapse;width:100%} td{border:1px solid #000;padding:3px}</style>\
         <table><tr><td rowspan=\"2\">RA</td><td>RB</td></tr><tr><td>RC</td><td>RD</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let at = |text: &str| {
        let index = raw.find(&format!("({text}) Tj")).unwrap();
        *text_matrices(&raw[..index]).last().unwrap()
    };

    assert_eq!(raw.matches("(RA) Tj").count(), 1);
    for (text, x, y) in [("RA", 39.0, 784.8), ("RB", 214.9, 793.4), ("RD", 385.7, 776.3)] {
        let (actual_x, actual_y) = at(text);
        assert!((actual_x - x).abs() < 0.1 && (actual_y - y).abs() < 0.1, "{text}: {actual_x},{actual_y}");
    }
}

#[test]
fn spanning_cell_widens_columns_like_dompdf() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page{margin:36pt} body{margin:0;font-family:'Times New Roman';font-size:10pt} \
         table{border-collapse:collapse;width:100%} td{border:1px solid #000;padding:3px}</style>\
         <table><tr><td>No</td><td>Nama</td><td>Ket</td></tr>\
         <tr><td>1</td><td colspan=\"2\">Gabungan dua kolom</td></tr></table>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let index = raw.find("(Ket) Tj").unwrap();
    let (x, _) = *text_matrices(&raw[..index]).last().unwrap();

    assert!((x - 364.9).abs() < 0.1, "{x}");
}
