mod common;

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
