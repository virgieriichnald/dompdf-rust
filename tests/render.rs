/// The PDF as text with every FlateDecode stream inflated, so tests can read content
/// streams. Streams that do not inflate (encrypted ones) stay as they are.
fn raw_pdf(pdf: &[u8]) -> String {
    use std::io::Read;
    let mut out = Vec::with_capacity(pdf.len() * 4);
    let mut rest = pdf;
    while let Some(at) = rest.windows(7).position(|w| w == b"stream\n") {
        let head = &rest[..at + 7];
        let is_end = at >= 3 && &rest[at - 3..at] == b"end";
        let dict_start = head.windows(3).rposition(|w| w == b"obj").unwrap_or(0);
        let flate = head[dict_start..].windows(12).any(|w| w == b"/FlateDecode");
        out.extend_from_slice(head);
        rest = &rest[at + 7..];
        if is_end || !flate {
            continue;
        }
        let Some(end) = rest.windows(9).position(|w| w == b"endstream") else { continue };
        let mut inflated = Vec::new();
        if flate2::read::ZlibDecoder::new(&rest[..end]).read_to_end(&mut inflated).is_ok() {
            out.extend_from_slice(&inflated);
            out.push(b'\n');
            rest = &rest[end..];
        }
    }
    out.extend_from_slice(rest);
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn writes_pdf_metadata() {
    let pdf = html2pdf_rs::render_html(
        "<title>Judul Dokumen</title>\
         <meta name=\"author\" content=\"Budi\">\
         <meta name=\"description\" content=\"Ringkasan\">\
         <p>Isi</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Title (Judul Dokumen)"));
    assert!(raw.contains("/Author (Budi)"));
    assert!(raw.contains("/Subject (Ringkasan)"));
}

#[test]
fn options_override_pdf_metadata() {
    use std::path::Path;

    let options = html2pdf_rs::Options::default()
        .title("Judul Opsi")
        .author("Penulis Opsi")
        .subject("Subjek Opsi")
        .keywords("satu, dua");
    let pdf = html2pdf_rs::render_html_with_options(
        "<title>Judul HTML</title><meta name=\"author\" content=\"Penulis HTML\"><p>Isi</p>",
        Path::new("."),
        &options,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Title (Judul Opsi)"));
    assert!(raw.contains("/Author (Penulis Opsi)"));
    assert!(raw.contains("/Subject (Subjek Opsi)"));
    assert!(raw.contains("/Keywords (satu, dua)"));
}

#[test]
fn renders_additional_builtin_font_families() {
    let pdf = html2pdf_rs::render_html(
        "<p style=\"font-family:Times,serif\">Satu</p>\
         <p style=\"font-family:Courier,monospace\">Dua</p>\
         <p style=\"font-family:Symbol\">&#x221E;</p>\
         <p style=\"font-family:ZapfDingbats\">&#x2714;</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/BaseFont /Times-Roman"));
    assert!(raw.contains("/BaseFont /Courier"));
    assert!(raw.contains("/BaseFont /Symbol"));
    assert!(raw.contains("/BaseFont /ZapfDingbats"));
}

#[test]
fn decodes_windows_1252_html_bytes() {
    let decoded =
        html2pdf_rs::decode_html_bytes(b"<title>Caf\xe9 \x93Tes\x94</title>", "windows-1252");

    assert_eq!(decoded, "<title>Caf\u{e9} \u{201c}Tes\u{201d}</title>");
}

#[test]
fn decodes_ascii_with_replacement_for_high_bytes() {
    let decoded = html2pdf_rs::decode_html_bytes(b"abc\xe9", "ASCII");

    assert_eq!(decoded, "abc\u{fffd}");
}

#[test]
fn no_javascript_option_omits_scripts() {
    use std::path::Path;

    let options = html2pdf_rs::Options::default().no_javascript();
    let pdf = html2pdf_rs::render_html_with_options(
        "<script>document.title='X'</script><script>app.alert('Y')</script><p>Isi</p>",
        Path::new("."),
        &options,
    );
    let raw = raw_pdf(&pdf);

    assert!(!raw.contains("/JavaScript"));
    assert!(!raw.contains("/Names"));
}

#[test]
fn loads_external_css_and_imports() {
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-css-{}", std::process::id()));
    let css_directory = directory.join("css");
    fs::create_dir_all(&css_directory).unwrap();
    fs::write(
        css_directory.join("main.css"),
        "@import url('import.css'); p { color: green; }",
    )
    .unwrap();
    fs::write(css_directory.join("import.css"), "h1 { color: red; }").unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<link rel=\"stylesheet\" href=\"css/main.css\"><h1>Judul</h1><p>Paragraf</p>",
        &directory,
    );
    let raw = raw_pdf(&pdf);
    fs::remove_dir_all(&directory).unwrap();

    assert!(raw.contains("Judul"));
    assert!(raw.contains("Paragraf"));
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("0 0.5019608 0 rg"));
}

#[test]
fn applies_page_at_rule() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: letter landscape; margin: 1cm; }</style><p>Halaman</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("792 612"));
}

#[test]
fn resolves_base_href_and_image_link() {
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-base-{}", std::process::id()));
    let sub = directory.join("sub");
    fs::create_dir_all(&sub).unwrap();

    let mut png = Vec::new();
    let pixels = [0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    fs::write(sub.join("g.png"), &png).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<base href=\"sub/\"><a href=\"next.html\"><img src=\"g.png\" width=\"30\"></a>",
        &directory,
    );
    let raw = raw_pdf(&pdf);
    fs::remove_dir_all(&directory).unwrap();

    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("Im1 Do"));
    assert!(raw.contains("/Subtype /Link"));
    assert!(raw.contains("next.html"));
}

#[test]
fn applies_page_options() {
    use html2pdf_rs::Options;
    use std::path::Path;

    let options = Options::paper("letter").unwrap().landscape().margin(20.0);
    let pdf = html2pdf_rs::render_html_with_options("<p>Halaman</p>", Path::new("."), &options);
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("792 612"));
}

#[test]
fn paginates_long_content() {
    let html = format!(
        "<style>@page {{ margin: 0; }} p {{ margin: 0; }}</style>{}",
        "<p>Baris</p>".repeat(400)
    );
    let pdf = html2pdf_rs::render_html(&html);
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);

    assert_eq!(page_count(&raw), 2);
}

#[test]
fn ignores_forced_break_on_body() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 100pt 100pt; margin: 5pt; }</style>\
         <body style=\"page-break-before: always\"><p>Isi</p></body>",
    );
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);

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
    let raw_two = raw_pdf(&pdf_two);
    let raw_four = raw_pdf(&pdf_four);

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
    let raw_one = raw_pdf(&pdf_one);
    let raw_ten = raw_pdf(&pdf_ten);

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
    let raw = raw_pdf(&pdf);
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
    let flat_y = text_matrices(&raw_pdf(&flat))[0].1;
    let nested_y = text_matrices(&raw_pdf(&nested))[0].1;

    assert!((flat_y - nested_y).abs() < 0.5);
}

#[test]
fn applies_page_margin_shorthand_per_side() {
    let pdf = html2pdf_rs::render_html(
        "<style>@page { size: 200pt 200pt; margin: 10pt 20pt 30pt 40pt; }\
         div { font-size: 10pt; line-height: 1.2; margin: 0; }</style><div>A</div>",
    );
    let raw = raw_pdf(&pdf);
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
    let first_matrix = text_matrices(&raw_pdf(&first))[0];
    let second_matrix = text_matrices(&raw_pdf(&second))[0];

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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    let matrices = text_matrices(&raw);

    assert!(raw.contains("Item"));
    assert!(matrices.len() >= 2);
}

#[test]
fn keeps_inline_block_content_on_the_same_line() {
    let pdf = html2pdf_rs::render_html(
        "<span>Sebelum</span><span style=\"display:inline-block\">Antara</span><span>Sesudah</span>",
    );
    let raw = raw_pdf(&pdf);
    let matrices = text_matrices(&raw);

    assert!(matrices.len() >= 3);
    assert!((matrices[0].1 - matrices[2].1).abs() < 0.2);
}

#[test]
fn renders_pdf_with_text() {
    let pdf = html2pdf_rs::render_html("<h1>Halo</h1><p>Dunia dompdf</p>");
    assert!(pdf.starts_with(b"%PDF-"));

    let raw = raw_pdf(&pdf);
    assert!(raw.contains("Halo"));
    assert!(raw.contains("Dunia"));
}

#[test]
fn applies_inline_style() {
    let pdf = html2pdf_rs::render_html(
        "<style>.merah { color: red; }</style><p class=\"merah\">Merah</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("Merah"));
}

#[test]
fn embeds_data_uri_image() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();

    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html(&format!(
        "<img src=\"data:image/png;base64,{encoded}\" width=\"40\" height=\"20\">"
    ));
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("/DeviceRGB"));
    assert!(raw.contains("Im1 Do"));
}

#[test]
fn preserves_image_alpha_with_smask() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
    use std::path::Path;

    let mut png = Vec::new();
    let pixels = [
        255, 0, 0, 128, 0, 255, 0, 255, 0, 0, 255, 64, 255, 255, 255, 0,
    ];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgba8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let html = format!("<img src=\"data:image/png;base64,{encoded}\" width=\"40\" height=\"20\">");

    let pdf = html2pdf_rs::render_html(&html);
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("/SMask"));
    assert!(raw.contains("/DeviceGray"));

    let options = html2pdf_rs::Options::default().pdf_a();
    let pdf_a = html2pdf_rs::render_html_with_options(&html, Path::new("."), &options);
    assert!(!raw_pdf(&pdf_a).contains("/SMask"));
}

#[test]
fn embeds_local_image() {
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let directory = std::env::temp_dir();
    let path = directory.join(format!("html2pdf-rs-{}.png", std::process::id()));
    let mut png = Vec::new();
    let pixels = [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    std::fs::write(&path, &png).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        &format!(
            "<img src=\"{}\" width=\"30\">",
            path.file_name().unwrap().to_string_lossy()
        ),
        &directory,
    );
    let raw = raw_pdf(&pdf);
    std::fs::remove_file(&path).unwrap();

    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("Im1 Do"));
}

#[test]
fn draws_background_and_border() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"background-color:#ff0000;border:2px solid blue\">Kotak</div>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("Kotak"));
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("0 0 1 rg"));
    assert!(raw.contains(" re"));
}

#[test]
fn draws_non_solid_border_styles() {
    let style = "border:2pt";
    let text = "x".repeat(120);
    let solid = html2pdf_rs::render_html(&format!("<div style=\"{style} solid\">{text}</div>"));
    let dashed = html2pdf_rs::render_html(&format!("<div style=\"{style} dashed\">{text}</div>"));
    let dotted = html2pdf_rs::render_html(&format!("<div style=\"{style} dotted\">{text}</div>"));
    let double = html2pdf_rs::render_html(&format!("<div style=\"{style} double\">{text}</div>"));
    let solid_rects = pdf_rects(&raw_pdf(&solid)).len();

    assert!(pdf_rects(&raw_pdf(&dashed)).len() > solid_rects + 20);
    assert!(pdf_rects(&raw_pdf(&dotted)).len() > solid_rects + 20);
    assert!(pdf_rects(&raw_pdf(&double)).len() > solid_rects);
}

#[test]
fn draws_outline_with_offset() {
    let plain = html2pdf_rs::render_html("<div>x</div>");
    let outlined = html2pdf_rs::render_html(
        "<div style=\"outline:3pt dashed red;outline-offset:2pt\">x</div>",
    );
    let plain_rects = pdf_rects(&raw_pdf(&plain)).len();
    let outlined_raw = raw_pdf(&outlined);

    assert!(outlined_raw.contains("1 0 0 rg"));
    assert!(pdf_rects(&outlined_raw).len() > plain_rects);
}

#[test]
fn renders_table_with_colspan() {
    let pdf = html2pdf_rs::render_html(
        "<table border=\"1\"><tr><td colspan=\"2\">Atas</td></tr>\
         <tr><td>Kiri</td><td>Kanan</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("Atas"));
    assert!(raw.contains("Kiri"));
    assert!(raw.contains("Kanan"));
}

#[test]
fn renders_list_items() {
    let pdf = html2pdf_rs::render_html("<ul><li>Satu</li><li>Dua</li></ul>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("Satu"));
    assert!(raw.contains("Dua"));
}

#[test]
fn adds_link_annotation() {
    let pdf = html2pdf_rs::render_html("<a href=\"https://example.com\">Klik</a>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Subtype /Link"));
    assert!(raw.contains("/URI (https://example.com)"));
    assert!(raw.contains("/Annots"));
}

#[test]
fn embeds_inline_svg() {
    let pdf = html2pdf_rs::render_html(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\">\
         <rect width=\"20\" height=\"20\" fill=\"red\"/></svg>",
    );
    let raw = raw_pdf(&pdf);

    // Inline SVG is drawn as vector paths, not as the raster image XObject.
    assert!(raw.contains("/Subtype /Image"));
    assert!(!raw.contains("Im1 Do"));
    assert!(raw.contains("\nf\n"));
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
fn resolves_extended_paper_sizes_and_dpi() {
    use html2pdf_rs::Options;
    use html2pdf_rs::css::{Length, Unit, paper_size, px_scale};

    assert_eq!(paper_size("B5"), Some((498.90, 708.66)));
    assert_eq!(paper_size("commercial #10 envelope"), Some((684.0, 297.0)));

    let options = Options::paper("b5").unwrap().dpi(192.0);
    assert_eq!((options.width, options.height), (498.90, 708.66));
    assert!((px_scale(192.0) - 0.375).abs() < 0.0001);
    assert_eq!(
        Length {
            value: 192.0,
            unit: Unit::Px
        }
        .resolve_with(12.0, px_scale(192.0)),
        72.0
    );
}

#[test]
fn rejects_images_over_byte_limit() {
    use base64::Engine;
    use html2pdf_rs::Options;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
    use std::path::Path;

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let html = format!("<img src=\"data:image/png;base64,{encoded}\">");

    let rejected = html2pdf_rs::render_html_with_options(
        &html,
        Path::new("."),
        &Options::default().image_byte_limit(4),
    );
    let accepted = html2pdf_rs::render_html_with_options(
        &html,
        Path::new("."),
        &Options::default().image_byte_limit(png.len()),
    );

    // A rejected image is replaced by the broken-image placeholder, so the
    // 2px source image never reaches the output.
    let rejected = raw_pdf(&rejected);
    let accepted = raw_pdf(&accepted);
    let width_of = |raw: &str| {
        raw.split("/Width ")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .map(str::to_string)
    };
    assert!(rejected.contains("/Subtype /Image"));
    assert_eq!(width_of(&accepted).as_deref(), Some("2"));
    assert_ne!(width_of(&rejected).as_deref(), Some("2"));
}

#[test]
fn embeds_bmp_image() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::bmp::BmpEncoder};

    let mut bmp = Vec::new();
    let pixels = [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255];
    BmpEncoder::new(&mut bmp)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bmp);

    let pdf = html2pdf_rs::render_html(&format!(
        "<img src=\"data:image/bmp;base64,{encoded}\" width=\"30\">"
    ));

    assert!(raw_pdf(&pdf).contains("/Subtype /Image"));
}

#[test]
fn applies_presentational_attributes_with_css_precedence() {
    let pdf = html2pdf_rs::render_html("<p bgcolor=\"#ff0000\" align=\"center\">Teks</p>");
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("1 0 0 rg"));

    let pdf = html2pdf_rs::render_html(
        "<style>p{background-color:blue}</style><p bgcolor=\"red\">Teks</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("0 0 1 rg"));
    assert!(!raw.contains("1 0 0 rg"));

    let pdf =
        html2pdf_rs::render_html("<p bgcolor=\"red\" style=\"background-color:green\">Teks</p>");
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("["));
    assert!(raw.contains("]"));
}

#[test]
fn draws_box_shadow_behind_box() {
    let plain = raw_pdf(&html2pdf_rs::render_html(
        "<style>div{width:60pt;height:20pt;background:#ffffff}</style><div>x</div>",
    ))
    .to_string();
    let shadowed = raw_pdf(&html2pdf_rs::render_html(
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

    let plain = raw_pdf(&html2pdf_rs::render_html(
        "<p style=\"color:#000000\">Halo</p>",
    ))
    .to_string();
    let shadowed = raw_pdf(&html2pdf_rs::render_html(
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
    let raw = raw_pdf(&pdf);
    let positions = text_matrices(&raw);
    assert!(positions.len() >= 2);
    assert!((positions[1].0 - positions[0].0 - 60.0).abs() < 2.0);

    let pdf = html2pdf_rs::render_html(
        "<table><caption>Judul Tabel</caption><tr><td>A</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("Judul"));
    assert!(raw.contains("Tabel"));
}

#[test]
fn applies_font_shorthand() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("font:italic bold 16px/1.5 \"Times New Roman\", serif"),
        12.0,
    );
    assert!(style.bold);
    assert!(style.italic);
    assert_eq!(style.font_family, "Times New Roman");
    assert!((style.font_size - 12.0).abs() < 0.001);
    assert!((style.line_height - 1.5).abs() < 0.001);

    let mut style = Style {
        bold: true,
        ..Style::default()
    };
    apply_declarations(&mut style, &parse_declarations("font:12pt Arial"), 12.0);
    assert!(!style.bold);
    assert!(!style.italic);
    assert_eq!(style.font_family, "Arial");
    assert!((style.font_size - 12.0).abs() < 0.001);
    assert!((style.line_height - 1.2).abs() < 0.001);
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
    assert!(raw_pdf(&pdf).contains("/Subtype /Image"));
}

#[test]
fn renders_ordered_list_markers() {
    let pdf = html2pdf_rs::render_html(
        "<ol start=\"3\" type=\"A\"><li>Satu</li><li>Dua</li></ol>\
         <ol reversed start=\"2\"><li>Tiga</li></ol>\
         <ol type=\"A\"><li value=\"5\">Lima</li><li>Enam</li></ol>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(C.)"));
    assert!(raw.contains("(D.)"));
    assert!(raw.contains("(2.)"));
    assert!(raw.contains("(E.)"));
    assert!(raw.contains("(F.)"));
}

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
    let raw = raw_pdf(&pdf);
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

    let uppercase = raw_pdf(&uppercase);
    let lowercase = raw_pdf(&lowercase);
    let capitalize = raw_pdf(&capitalize);

    assert!(uppercase.contains("HALO") && uppercase.contains("DUNIA"));
    assert!(lowercase.contains("halo") && lowercase.contains("dunia"));
    assert!(capitalize.contains("Halo") && capitalize.contains("Dunia"));
}

#[test]
fn word_spacing_moves_following_words() {
    let normal = html2pdf_rs::render_html("<p>A B</p>");
    let spaced = html2pdf_rs::render_html("<p style=\"word-spacing:20pt\">A B</p>");
    let normal_matrices = text_matrices(&raw_pdf(&normal));
    let spaced_matrices = text_matrices(&raw_pdf(&spaced));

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
    let normal_matrices = text_matrices(&raw_pdf(&normal));
    let break_word_matrices = text_matrices(&raw_pdf(&break_word));
    let break_all_matrices = text_matrices(&raw_pdf(&break_all));

    assert!(normal_matrices.len() <= 1);
    assert!(break_word_matrices.len() >= 2);
    assert!(break_all_matrices.len() >= 2);
}

#[test]
fn preserves_preformatted_whitespace_and_letter_spacing() {
    let pdf =
        html2pdf_rs::render_html("<p style=\"white-space:pre;letter-spacing:2pt\">a  b\nc</p>");
    let raw = raw_pdf(&pdf);

    assert!(raw.matches("( )").count() >= 2);
    assert!(raw.contains("2 Tc"));
}

#[test]
fn embeds_bold_face_for_bold_text() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:F;src:url('DejaVuSans.ttf');}\
         @font-face{font-family:F;src:url('DejaVuSans-Bold.ttf');font-weight:bold;}\
         p{font-family:F}</style><p>A <strong>B</strong></p>",
        &base,
    );
    let raw = raw_pdf(&pdf);

    assert_eq!(raw.matches("/FontFile2").count(), 2);
}

#[test]
fn embeds_ttf_font() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.ttf');}\
         p{font-family:DejaVu}</style><p>Halo Unicode</p>",
        &base,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Subtype /Type0"));
    assert!(raw.contains("/Identity-H"));
    assert!(raw.contains("/FontFile2"));
    assert!(raw.contains("Tj"));
}

fn encode_woff2_base128(value: u32, output: &mut Vec<u8>) {
    let mut value = value;
    let mut bytes = Vec::new();
    loop {
        bytes.push((value & 0x7f) as u8);
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    bytes.reverse();
    let count = bytes.len();
    for (index, byte) in bytes.into_iter().enumerate() {
        output.push(if index + 1 == count {
            byte
        } else {
            byte | 0x80
        });
    }
}

fn make_test_woff2(ttf: &[u8]) -> Vec<u8> {
    fn u16be(bytes: &[u8], offset: usize) -> usize {
        u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize
    }
    fn u32be(bytes: &[u8], offset: usize) -> usize {
        u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize
    }
    fn known_index(tag: &[u8; 4]) -> Option<u8> {
        let tags = [
            b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ",
            b"fpgm", b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp",
            b"hdmx", b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF",
            b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL",
            b"SVG ", b"sbix", b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc",
            b"feat", b"fmtx", b"fvar", b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx",
            b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat", b"Gloc", b"Feat", b"Sill",
        ];
        tags.iter()
            .position(|candidate| **candidate == *tag)
            .map(|index| index as u8)
    }

    let num_tables = u16be(ttf, 4);
    let mut directory = Vec::new();
    let mut font_data = Vec::new();
    for index in 0..num_tables {
        let record = 12 + index * 16;
        let tag = &ttf[record..record + 4];
        let tag = <&[u8; 4]>::try_from(tag).unwrap();
        let offset = u32be(ttf, record + 8);
        let length = u32be(ttf, record + 12);
        let data = &ttf[offset..offset + length];
        let known = known_index(tag);
        let mut flags = known.unwrap_or(63);
        if tag == b"glyf" || tag == b"loca" {
            flags |= 3 << 6;
        }
        if known.is_none() {
            directory.push(flags);
            directory.extend_from_slice(tag);
        } else {
            directory.push(flags);
        }
        encode_woff2_base128(length as u32, &mut directory);
        font_data.extend_from_slice(data);
    }

    let mut compressed = Vec::new();
    {
        let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 11, 22);
        std::io::Write::write_all(&mut writer, &font_data).unwrap();
    }
    let mut output = Vec::new();
    output.extend_from_slice(b"wOF2");
    output.extend_from_slice(&ttf[0..4]);
    let total_len = 48 + directory.len() + compressed.len();
    output.extend_from_slice(&(total_len as u32).to_be_bytes());
    output.extend_from_slice(&(num_tables as u16).to_be_bytes());
    output.extend_from_slice(&0u16.to_be_bytes());
    output.extend_from_slice(&(ttf.len() as u32).to_be_bytes());
    output.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    output.extend_from_slice(&1u16.to_be_bytes());
    output.extend_from_slice(&0u16.to_be_bytes());
    output.extend_from_slice(&[0u8; 20]);
    output.extend_from_slice(&directory);
    output.extend_from_slice(&compressed);
    output
}

#[test]
fn embeds_woff2_font() {
    use std::fs;

    let source =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/DejaVuSans.ttf");
    let ttf = fs::read(source).unwrap();
    let woff2 = make_test_woff2(&ttf);
    let directory = std::env::temp_dir().join(format!("html2pdf-rs-woff2-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("DejaVuSans.woff2");
    fs::write(&path, &woff2).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.woff2');}\
         p{font-family:DejaVu}</style><p>Halo WOFF2</p>",
        &directory,
    );
    fs::remove_dir_all(&directory).unwrap();
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/FontFile2"), "missing embedded font");
    assert!(raw.contains("Tj"), "missing text");
}

#[test]
fn embeds_production_woff2_font() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.woff2');}\
         p{font-family:DejaVu}</style><p>Halo WOFF2 produksi</p>",
        &base,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/FontFile2"), "missing embedded font");
    assert!(raw.contains("Tj"), "missing text");
}

#[test]
fn applies_media_rules_and_conditional_imports() {
    use std::fs;

    let pdf = html2pdf_rs::render_html(
        "<style>@media screen { p { color: blue } }\
         @media print and (min-width: 100px) { p { color: red } }</style><p>Media</p>",
    );
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("100 150"));

    let pdf = html2pdf_rs::render_html(
        "<style>@page cover { size: 300pt 400pt } body { page: cover }</style><p>Sampul</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("300 400"));
}

#[test]
fn restricts_local_resources_with_chroot() {
    use html2pdf_rs::{ResourcePolicy, read_bytes};
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-chroot-{}", std::process::id()));
    let root = directory.join("root");
    let outside = directory.join("outside");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(root.join("allowed.txt"), "allowed").unwrap();
    fs::write(outside.join("secret.txt"), "secret").unwrap();

    let policy = ResourcePolicy::default().chroot(&root.to_string_lossy());
    let allowed = read_bytes("allowed.txt", &root, &policy);
    let blocked = read_bytes("../outside/secret.txt", &root, &policy);
    fs::remove_dir_all(&directory).unwrap();

    assert_eq!(allowed.as_deref(), Some(b"allowed".as_slice()));
    assert!(blocked.is_none());
}

#[test]
fn resolves_css_variables_and_calc() {
    let pdf = html2pdf_rs::render_html(
        "<style>:root { --warna: red; --ukuran: 20pt }\
         p { color: var(--warna); font-size: calc(var(--ukuran) + 4pt) }</style><p>Variabel</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("24 Tf"));
}

#[test]
fn renders_text_decorations() {
    let pdf = html2pdf_rs::render_html(
        "<style>p { text-decoration: line-through overline }</style><p>Teks</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(Teks) Tj"));
    assert!(raw.matches(" l\nS").count() >= 2);
}

#[test]
fn writes_internal_anchor_destinations() {
    let pdf =
        html2pdf_rs::render_html("<a href=\"#tujuan\">Ke tujuan</a><h2 id=\"tujuan\">Tujuan</h2>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Dests"));
    assert!(raw.contains("/GoTo"));
    assert!(raw.contains("tujuan"));
    assert!(raw.contains("/XYZ"));
}

#[test]
fn overlays_page_text_with_tokens() {
    use html2pdf_rs::{Options, PageTextLocation};
    use std::path::Path;

    let options = Options::default()
        .page_text("Hal {PAGE_NUM}/{PAGE_COUNT}")
        .page_text_location(PageTextLocation::BottomRight);
    let pdf = html2pdf_rs::render_html_with_options("<p>Isi</p>", Path::new("."), &options);
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(Hal 1/1)"));
}

#[test]
fn renders_pseudo_element_generated_content() {
    let pdf = html2pdf_rs::render_html(
        "<style>.item::before { content: '>> ' }\
         .item::after { content: attr(data-suffix) }</style>\
         <p class=\"item\" data-suffix=\" <<\">Tengah</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(>>)"));
    assert!(raw.contains("(Tengah)"));
    assert!(raw.contains("(<<)"));
}

#[test]
fn applies_relative_positioning_offsets() {
    let pdf =
        html2pdf_rs::render_html("<div style=\"position:relative;left:40pt;top:10pt\">Geser</div>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("1 0 0 1 94 "));
}

fn text_matrices(raw: &str) -> Vec<(f32, f32)> {
    raw.match_indices("1 0 0 1 ")
        .filter_map(|(index, _)| {
            let rest = &raw[index + "1 0 0 1 ".len()..];
            let end = rest.find(" Tm")?;
            let values = rest[..end]
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            if values.len() >= 2 {
                Some((values[0], values[1]))
            } else {
                None
            }
        })
        .collect()
}

fn pdf_rects(raw: &str) -> Vec<[f32; 4]> {
    raw.match_indices(" re")
        .filter_map(|(index, _)| {
            let start = raw[..index].rfind('\n').map_or(0, |newline| newline + 1);
            let values = raw[start..index]
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            values.try_into().ok()
        })
        .collect()
}

fn background_image_transforms(raw: &str) -> Vec<[f32; 6]> {
    raw.lines()
        .filter(|line| line.trim_end().ends_with(" cm"))
        .filter_map(|line| {
            let values = line
                .trim()
                .trim_end_matches(" cm")
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            values.try_into().ok()
        })
        .filter(|values: &[f32; 6]| (values[0] - 20.0).abs() < 0.01)
        .collect()
}

fn image_draw_count(raw: &str) -> usize {
    raw.matches("/Im1 Do").count()
}

#[test]
fn encrypts_pdf_with_standard_security() {
    let options = html2pdf_rs::Options::default().encrypt("secret");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>Halaman terenkripsi</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Encrypt "), "missing Encrypt entry");
    assert!(raw.contains("/Filter /Standard"), "missing standard filter");
    assert!(raw.contains("/ID [<"), "missing file ID");
    assert!(raw.contains("startxref"), "missing xref");
}

#[test]
fn encrypts_pdf_with_aes_128() {
    let options = html2pdf_rs::Options::default().encrypt_aes("secret");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>Halaman terenkripsi AES</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/V 4"), "missing AES revision");
    assert!(raw.contains("/R 4"), "missing security revision 4");
    assert!(raw.contains("/AESV2"), "missing AESV2 crypt filter");
    assert!(raw.contains("/Length 128"), "wrong key length");
    assert!(
        raw.contains("/EncryptMetadata true"),
        "missing metadata flag"
    );
}

#[test]
fn writes_pdf_a_output_intent_and_metadata() {
    let options = html2pdf_rs::Options::default().pdf_a();
    let pdf = html2pdf_rs::render_html_with_options(
        "<html lang=\"id\"><head><title>PDF A</title></head><body><p>Halo</p></body></html>",
        std::path::Path::new("."),
        &options,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.starts_with("%PDF-1.4"), "wrong PDF version");
    assert!(raw.contains("/GTS_PDFA1"), "missing PDF/A output intent");
    assert!(
        raw.contains("/DestOutputProfile"),
        "missing ICC output profile"
    );
    assert!(raw.contains("/N 3"), "wrong ICC profile color space");
    assert!(
        raw.contains("/OutputIntents ["),
        "missing catalog output intents"
    );
    assert!(raw.contains("/Type /Metadata"), "missing XMP metadata");
    assert!(raw.contains("/Lang (id)"), "missing document language");
    assert_eq!(
        raw.matches("/Lang (id)").count(),
        1,
        "duplicate language entry"
    );
}

#[test]
fn renders_background_image_with_opacity_and_radius() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html(&format!(
        "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
         background-repeat: no-repeat; opacity: 0.5; border-radius: 6pt }}</style>\
         <div>Latar</div>"
    ));
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/ExtGState"));
    assert!(raw.contains("/GS1"));
    assert!(raw.contains(" gs"));
    assert!(raw.contains("Im1 Do"));
}

#[test]
fn background_clip_controls_background_color_extent() {
    let render = |clip: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<div style=\"background:red;background-clip:{clip};padding:10pt;\
             border:5pt solid green;font-size:40pt;line-height:2\">x</div>"
        ));
        pdf_rects(&raw_pdf(&pdf))[0]
    };

    let border = render("border-box");
    let content = render("content-box");
    assert!(content[0] > border[0] + 14.0, "border={border:?}");
    assert!(content[2] < border[2] - 28.0, "content={content:?}");
}

#[test]
fn background_origin_controls_image_placement() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let render = |origin: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<div style=\"background-image:url(data:image/png;base64,{encoded});\
             background-repeat:no-repeat;background-size:20pt 20pt;background-position:left top;\
             background-origin:{origin};padding:10pt;border:5pt solid black;line-height:3\">x</div>"
        ));
        background_image_transforms(&raw_pdf(&pdf))[0]
    };

    let padding = render("padding-box");
    let content = render("content-box");
    assert!(content[4] > padding[4] + 8.0, "padding={padding:?}");
}

#[test]
fn parses_background_clip_origin_and_attachment() {
    use html2pdf_rs::css::{
        BackgroundAttachment, BackgroundBox, Style, apply_declarations, parse_declarations,
    };

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations(
            "background-clip:content-box;background-origin:border-box;background-attachment:fixed",
        ),
        12.0,
    );
    assert_eq!(style.background_clip, BackgroundBox::ContentBox);
    assert_eq!(style.background_origin, BackgroundBox::BorderBox);
    assert_eq!(style.background_attachment, BackgroundAttachment::Fixed);

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("background:padding-box content-box red local"),
        12.0,
    );
    assert_eq!(style.background_origin, BackgroundBox::PaddingBox);
    assert_eq!(style.background_clip, BackgroundBox::ContentBox);
    assert_eq!(style.background_attachment, BackgroundAttachment::Local);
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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    let rect = pdf_rects(&raw)[0];

    assert!((rect[2] - 100.0).abs() < 0.5, "rect={rect:?}");
}

#[test]
fn css_height_reserves_vertical_space() {
    let render = |height: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<div style=\"{height};background:red\">x</div><p>Setelah</p>"
        ));
        text_matrices(&raw_pdf(&pdf))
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
    let rect = pdf_rects(&raw_pdf(&pdf))[0];

    assert!((rect[2] - 100.0).abs() < 0.5, "rect={rect:?}");
    assert!((rect[3] - 50.0).abs() < 0.5, "rect={rect:?}");
}

#[test]
fn css_dimensions_size_images() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html(&format!(
        "<img src=\"data:image/png;base64,{encoded}\" style=\"width:60pt;height:30pt\">"
    ));
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("60 0 0 30 "), "raw={raw}");
}

#[test]
fn renders_absolute_overlay_with_z_index() {
    let pdf = html2pdf_rs::render_html(
        "<style>.box { position: absolute; left: 120pt; top: 30pt; z-index: 5 }</style>\
         <p>Isi</p><div class=\"box\">Overlay</div>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("1 0 0 1 174 "));
    assert!(raw.find("(Isi)").unwrap() < raw.find("(Overlay)").unwrap());
}

#[test]
fn resolves_css_counters_in_generated_content() {
    let pdf = html2pdf_rs::render_html(
        "<style>body { counter-reset: n }\
         h1::before { counter-increment: n; content: '[' counter(n) ']' }</style><h1>X</h1>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("([1])"));
}

#[test]
fn sizes_table_columns_from_content() {
    let pdf = html2pdf_rs::render_html("<table><tr><td>A</td><td>BBBBBBBBBB</td></tr></table>");
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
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
        let raw = raw_pdf(&pdf);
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
        text_matrices(&raw_pdf(&pdf))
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
        text_matrices(&raw_pdf(&pdf))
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
    let matrices = text_matrices(&raw_pdf(&pdf));

    assert_eq!(matrices.len(), 1, "matrices={matrices:?}");
}

#[test]
fn renders_nested_counters() {
    let pdf = html2pdf_rs::render_html(
        "<style>section { counter-reset: bab }\
         section::before { counter-increment: bab; content: counters(bab, '.') ' ' }</style>\
         <section>Luar<section>Dalam</section></section>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(1)"));
    assert!(raw.contains("(1.1)"));
}

#[test]
fn resolves_calc_percent_against_containing_width() {
    let plain = html2pdf_rs::render_html("<p style=\"margin-top:1pt\">Atas</p>");
    let calculated = html2pdf_rs::render_html("<p style=\"margin-top:calc(10% + 1pt)\">Atas</p>");
    let plain_y = text_matrices(&raw_pdf(&plain))[0].1;
    let calculated_y = text_matrices(&raw_pdf(&calculated))[0].1;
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
    let raw = raw_pdf(&corners);

    assert_ne!(uniform, corners);
    assert!(raw.contains(" c"));
}

#[test]
fn positions_background_image_from_right_top() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html(&format!(
        "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
         background-repeat: no-repeat; background-size: 20pt 20pt; \
         background-position: right top }}</style><div>Latar</div>"
    ));
    let raw = raw_pdf(&pdf);
    let transform_x = raw
        .lines()
        .filter(|line| line.trim_end().ends_with(" cm"))
        .filter_map(|line| {
            let values = line
                .trim()
                .trim_end_matches(" cm")
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            (values.len() == 6 && (values[0] - 20.0).abs() < 0.01).then_some(values[4])
        })
        .find(|x| *x > 500.0);

    assert!(transform_x.is_some());
}

#[test]
fn background_repeat_x_and_y_tile_only_requested_axis() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let render = |repeat: &str| {
        let raw = html2pdf_rs::render_html(&format!(
            "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
             background-size: 20pt 20pt; background-repeat: {repeat}; \
             line-height: 60pt }}</style><div>Latar</div>"
        ));
        raw_pdf(&raw)
    };

    let none = render("no-repeat");
    assert_eq!(image_draw_count(&none), 1);

    let repeat_x = render("repeat-x");
    let x_tiles = background_image_transforms(&repeat_x);
    assert!(x_tiles.len() > 1);
    assert!(x_tiles.iter().all(|values| (values[3] - 20.0).abs() < 0.01));

    let repeat_y = render("repeat-y");
    let y_tiles = background_image_transforms(&repeat_y);
    assert!(y_tiles.len() > 1);
    let first_x = y_tiles[0][4];
    assert!(
        y_tiles
            .iter()
            .all(|values| (values[4] - first_x).abs() < 0.01)
    );
}

#[test]
fn background_position_allows_negative_lengths() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let render = |position: &str| {
        let raw = html2pdf_rs::render_html(&format!(
            "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
             background-size: 20pt 20pt; background-repeat: no-repeat; \
             background-position: {position} }}</style><div>Latar</div>"
        ));
        background_image_transforms(&raw_pdf(&raw))
            .into_iter()
            .map(|values| values[4])
            .fold(f32::INFINITY, f32::min)
    };

    let negative_x = render("-10pt 0");
    let positive_x = render("10pt 0");
    assert!((positive_x - negative_x - 20.0).abs() < 0.5);
}

#[test]
fn background_size_one_value_preserves_aspect_ratio() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [
        255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0, 255, 255, 255, 0,
    ];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 4, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let render = |size: &str| {
        let raw = html2pdf_rs::render_html(&format!(
            "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
             background-repeat: no-repeat; background-size: {size} }}</style><div>Latar</div>"
        ));
        background_image_transforms(&raw_pdf(&raw))[0]
    };

    let width_only = render("20pt");
    assert!((width_only[0] - 20.0).abs() < 0.01);
    assert!((width_only[3] - 10.0).abs() < 0.01);

    let height_only = render("auto 10pt");
    assert!((height_only[0] - 20.0).abs() < 0.01);
    assert!((height_only[3] - 10.0).abs() < 0.01);
}

#[test]
fn renders_hierarchical_bookmarks_from_headings() {
    let pdf = html2pdf_rs::render_html(
        "<h1>Bab Satu</h1><p>Isi</p><h2>Bagian A</h2><p>A</p>\
         <h1>Bab Dua</h1><p>B</p>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/Type /Outlines"));
    assert!(raw.contains("/PageMode /UseOutlines"));
    assert!(raw.contains("/Count 3"));
    let object_id = |title: &str| {
        let marker = format!("/Title ({title})");
        let lines = raw.lines().collect::<Vec<_>>();
        let position = lines.iter().position(|line| line.contains(&marker))?;
        lines[..position]
            .iter()
            .rev()
            .find(|line| line.contains(" obj"))?
            .split_whitespace()
            .next()
            .map(str::to_string)
    };
    let first = object_id("Bab Satu").expect("first heading object");
    let nested = object_id("Bagian A").expect("nested heading object");

    assert!(raw.contains(&format!("/Parent {first} 0 R")));
    assert!(nested != first);
}

#[test]
fn omits_outlines_without_headings() {
    let pdf = html2pdf_rs::render_html("<p>Tanpa judul</p>");
    let raw = raw_pdf(&pdf);

    assert!(!raw.contains("/Type /Outlines"));
    assert!(!raw.contains("/PageMode /UseOutlines"));
}

#[test]
fn supports_counter_set() {
    let pdf = html2pdf_rs::render_html(
        "<style>counter { counter-reset: x 0 }\
         p { counter-set: x 5; counter-increment: x }\
         p::before { content: counter(x) }</style>\
         <counter><p>A</p></counter>",
    );
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);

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
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(*)"));
    assert!(raw.contains("(+)"));
}

fn encode_woff1(sfnt: &[u8]) -> Vec<u8> {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    let get_u16 = |offset: usize| u16::from_be_bytes(sfnt[offset..offset + 2].try_into().unwrap());
    let get_u32 = |offset: usize| u32::from_be_bytes(sfnt[offset..offset + 4].try_into().unwrap());
    let flavor = get_u32(0);
    let num_tables = get_u16(4) as usize;
    let mut directory = Vec::new();
    let mut payload = Vec::new();

    for index in 0..num_tables {
        let base = 12 + index * 16;
        let tag = get_u32(base);
        let checksum = get_u32(base + 4);
        let offset = get_u32(base + 8) as usize;
        let length = get_u32(base + 12) as usize;
        let original = &sfnt[offset..offset + length];
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(original).unwrap();
        let encoded = encoder.finish().unwrap();
        let compressed = if encoded.len() < original.len() {
            encoded
        } else {
            original.to_vec()
        };
        let table_offset = 44 + num_tables * 20 + payload.len();
        directory.extend_from_slice(&tag.to_be_bytes());
        directory.extend_from_slice(&(table_offset as u32).to_be_bytes());
        directory.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        directory.extend_from_slice(&(length as u32).to_be_bytes());
        directory.extend_from_slice(&checksum.to_be_bytes());
        payload.extend_from_slice(&compressed);
        let padding = (4 - payload.len() % 4) % 4;
        payload.resize(payload.len() + padding, 0);
    }

    let mut woff = Vec::new();
    woff.extend_from_slice(b"wOFF");
    woff.extend_from_slice(&flavor.to_be_bytes());
    woff.extend_from_slice(&((44 + directory.len() + payload.len()) as u32).to_be_bytes());
    woff.extend_from_slice(&(num_tables as u16).to_be_bytes());
    woff.extend_from_slice(&0u16.to_be_bytes());
    woff.extend_from_slice(&(sfnt.len() as u32).to_be_bytes());
    woff.extend_from_slice(&1u16.to_be_bytes());
    woff.extend_from_slice(&0u16.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&directory);
    woff.extend_from_slice(&payload);
    woff
}

#[test]
fn writes_tagged_pdf_structure() {
    let pdf = html2pdf_rs::render_html("<html lang='id'><h1>Judul</h1><p>Isi</p></html>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/StructTreeRoot"));
    assert!(raw.contains("/MarkInfo"));
    assert!(raw.contains("/Marked true"));
    assert!(raw.contains("/Lang (id)"));
    assert!(raw.contains("/S /H1"));
    assert!(raw.contains("/ParentTree"));
    assert!(raw.contains("/MCID"));
}

#[test]
fn embeds_woff_font() {
    use std::fs;

    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let woff = encode_woff1(&fs::read(source.join("DejaVuSans.ttf")).unwrap());
    let directory = std::env::temp_dir().join(format!("html2pdf-rs-woff-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("DejaVu.woff"), woff).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:W;src:url('DejaVu.woff')}\
         p{font-family:W}</style><p>Halo WOFF</p>",
        &directory,
    );
    fs::remove_dir_all(&directory).ok();
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/FontFile2"));
    assert!(raw.contains("Tj"));
}

#[test]
fn renders_acroform_fields() {
    let pdf = html2pdf_rs::render_html(
        "<form><input name='q' value='Halo'><input type='checkbox' name='ok' checked>\
         <select name='kota'><option>Jakarta</option><option selected>Bandung</option></select>\
         </form>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/AcroForm"));
    assert!(raw.contains("/FT /Tx"));
    assert!(raw.contains("/FT /Btn"));
    assert!(raw.contains("/FT /Ch"));
    assert!(raw.contains("/T (q)"));
    assert!(raw.contains("/T (ok)"));
    assert!(raw.contains("/V (Halo)"));
    assert!(raw.contains("/Opt [(Jakarta) (Bandung)]"));
    assert!(raw.contains("/AP <<"));
    assert!(raw.contains("/Subtype /Form"));
}

#[test]
fn embeds_document_and_inline_javascript() {
    let pdf = html2pdf_rs::render_html(
        "<script>app.alert('halo');</script><button onclick='app.alert(\"klik\")'>Klik</button>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/JavaScript <<"));
    assert!(raw.contains("/S /JavaScript"));
    assert!(raw.contains("app.alert('halo')"));
    assert!(raw.contains("app.alert(\"klik\")"));
}

#[test]
fn resolves_background_position_length_against_container_height() {
    use base64::Engine;
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

    let mut png = Vec::new();
    let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    let render_at = |offset: &str| {
        let pdf = html2pdf_rs::render_html(&format!(
            "<style>div {{ background-image: url(data:image/png;base64,{encoded}); \
             background-repeat: no-repeat; background-size: 20pt 20pt; line-height: 10; \
             background-position: right {offset} }}</style><div>X</div>"
        ));
        let raw = raw_pdf(&pdf);
        raw.lines()
            .filter(|line| line.trim_end().ends_with(" cm"))
            .filter_map(|line| {
                let values = line
                    .trim()
                    .trim_end_matches(" cm")
                    .split_whitespace()
                    .filter_map(|value| value.parse::<f32>().ok())
                    .collect::<Vec<_>>();
                (values.len() == 6 && (values[0] - 20.0).abs() < 0.01).then_some(values[5])
            })
            .find(|y| *y > 0.0)
            .unwrap_or(0.0)
    };

    let top = render_at("0pt");
    let shifted = render_at("30pt");

    assert!((top - shifted - 30.0).abs() < 1.0);
}

#[test]
fn visibility_hidden_hides_text_but_keeps_space() {
    let pdf = html2pdf_rs::render_html(
        "<p><span style=\"visibility:hidden\">Ghost</span> Shown</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(!raw.contains("(Ghost)"));
    assert!(raw.contains("(Shown)"));
}

#[test]
fn overflow_hidden_clips_content() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"width:100px;overflow:hidden\">Clipped text here</div>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains(" re"));
    assert!(raw.contains("W\nn"));
}

#[test]
fn rotate_transform_emits_rotation_matrix() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"transform:rotate(90deg)\">Turned</div>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains(" cm"));
    assert!(raw.contains("-1 1 "));
}

#[test]
fn vertical_align_sub_and_super_shift_baseline() {
    use html2pdf_rs::css::{Style, VerticalAlign, style_for};
    use scraper::{Html};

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
    let pdf = html2pdf_rs::render_html(
        "<div style=\"width:30px\">super&shy;kalifragilistik</div>",
    );
    let raw = raw_pdf(&pdf);
    assert!(!raw.contains("(superkalifragilistik)"));
    assert!(raw.contains("(super-)"));
    assert!(raw.contains("(kalifragilistik)"));
}

#[test]
fn small_caps_uppercases_lowercase_letters() {
    let pdf = html2pdf_rs::render_html(
        "<p style=\"font-variant:small-caps\">hello</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(!raw.contains("(hello)"));
    assert!(raw.contains("(ELLO)") || raw.contains("(HELLO)"));
}

#[test]
fn media_type_option_selects_matching_media_rules() {
    let html = "<style>@media screen{p{color:red}}</style><p>Teks</p>";
    let base = std::path::Path::new(".");
    let screen = html2pdf_rs::Options::default().media_type("screen");
    let raw = raw_pdf(&html2pdf_rs::render_html_with_options(html, base, &screen));
    assert!(raw.contains("1 0 0 rg"));

    let print = html2pdf_rs::Options::default().media_type("print");
    let raw = raw_pdf(&html2pdf_rs::render_html_with_options(html, base, &print));
    assert!(!raw.contains("1 0 0 rg"));
}

#[test]
fn font_subsetting_shrinks_embedded_truetype() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let html = "<style>@font-face{font-family:F;src:url('DejaVuSans.woff2');}\
                p{font-family:F}</style><p>Hi</p>";
    let subset = html2pdf_rs::render_html_with_options(
        html,
        &fixtures,
        &html2pdf_rs::Options::default(),
    );
    let full = html2pdf_rs::render_html_with_options(
        html,
        &fixtures,
        &html2pdf_rs::Options::default().no_font_subsetting(),
    );
    assert!(subset.len() < full.len());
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
fn pre_line_collapses_spaces_and_keeps_newlines() {
    let pdf = html2pdf_rs::render_html("<p style=\"white-space:pre-line\">a    b\nc</p>");
    let raw = raw_pdf(&pdf);
    assert_eq!(raw.matches("( ) Tj").count(), 1);
    assert!(raw.contains("(c) Tj"));
}

#[test]
fn pre_wrap_keeps_spaces() {
    let pdf = html2pdf_rs::render_html("<p style=\"white-space:pre-wrap\">a    b</p>");
    let raw = raw_pdf(&pdf);
    assert_eq!(raw.matches("( ) Tj").count(), 4);
}

#[test]
fn currentcolor_border_uses_text_colour() {
    let pdf = html2pdf_rs::render_html(
        "<p style=\"color:red;border:1px solid currentcolor\">X</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.matches("1 0 0 rg").count() >= 2);
}

#[test]
fn per_side_border_colours_are_drawn() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"border-width:1px;border-style:solid;border-top-color:red;border-bottom-color:blue\">X</div>",
    );
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("(01"));
}

#[test]
fn greek_markers_use_greek_letters() {
    let pdf = html2pdf_rs::render_html(
        "<ol style=\"list-style-type:lower-greek;font-family:'DejaVu Sans'\"><li>a</li></ol>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("/FontFile2"));
    // `(1.` is a decimal marker in a content stream; a bare `(1` also matches compressed binary.
    assert!(!raw.contains("(1."));
}

#[test]
fn dejavu_sans_renders_unicode_without_a_font_file() {
    let pdf = html2pdf_rs::render_html("<p style=\"font-family:'DejaVu Sans'\">שלום</p>");
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("/FontFile2"));
    assert!(!raw.contains("(????)"));
}

#[test]
fn table_honours_left_margin() {
    let plain = html2pdf_rs::render_html("<table><tr><td>X</td></tr></table>");
    let shifted = html2pdf_rs::render_html(
        "<table style=\"margin-left:50px\"><tr><td>X</td></tr></table>",
    );
    let plain_x = text_matrices(&raw_pdf(&plain)).last().unwrap().0;
    let shifted_x = text_matrices(&raw_pdf(&shifted)).last().unwrap().0;
    // 50px is 37.5pt; the margin must be applied once, not twice.
    assert!((shifted_x - plain_x - 37.5).abs() < 0.1, "shift was {}", shifted_x - plain_x);
}

#[test]
fn superscript_grows_its_line() {
    let plain = html2pdf_rs::render_html("<p>x</p><p>z</p>");
    let raised = html2pdf_rs::render_html("<p>x<sup>y</sup></p><p>z</p>");
    let plain_y = text_matrices(&raw_pdf(&plain)).last().unwrap().1;
    let raised_y = text_matrices(&raw_pdf(&raised)).last().unwrap().1;
    assert!(raised_y < plain_y - 1.0, "plain {plain_y}, raised {raised_y}");
}

#[test]
fn fixed_elements_repeat_on_every_page() {
    let body = "<p>line</p>".repeat(120);
    let pdf = html2pdf_rs::render_html(&format!(
        "<div style=\"position:fixed;top:0;left:0\">F</div>{body}"
    ));
    let raw = raw_pdf(&pdf);
    let pages = page_count(&raw);
    assert!(pages >= 2, "pages {pages}");
    assert_eq!(raw.matches("(F) Tj").count(), pages);
}

#[test]
fn no_open_quote_emits_nothing() {
    let pdf = html2pdf_rs::render_html(
        "<style>p::before{content:no-open-quote \"A\"}</style><p>B</p>",
    );
    let raw = raw_pdf(&pdf);
    assert!(raw.contains("(A) Tj"));
    assert!(!raw.contains("no-open"));
}

#[test]
fn no_close_quote_emits_nothing() {
    let pdf = html2pdf_rs::render_html(
        "<style>p::after{content:\"A\" no-close-quote}</style><p>B</p>",
    );
    let raw = raw_pdf(&pdf);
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
    let plain = raw_pdf(&plain).matches(" c\n").count();
    let rounded_raw = raw_pdf(&rounded).to_string();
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
fn baseline_sits_0_95em_below_line_top_like_dompdf() {
    // dompdf (measured, Times New Roman): A4 top 787.89 minus 54pt margin, 12pt baseline at 776.485.
    let pdf = html2pdf_rs::render_html(
        "<p style=\"margin:0;font-size:12pt;font-family:'Times New Roman'\">Hg</p>",
    );
    let raw = raw_pdf(&pdf);
    let (_, y) = *text_matrices(&raw).first().unwrap();
    assert!((y - 776.49).abs() < 0.1, "baseline was {y}");
}

#[test]
fn centred_text_in_table_cell_stays_in_its_cell() {
    // The first cell is about 40pt wide at the page's left margin; its centred text must
    // stay inside it, not centre on the whole page width.
    let pdf = html2pdf_rs::render_html(
        "<table><tr><td style=\"text-align:center\">1</td><td>Wide column text here</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);
    let (x, _) = *text_matrices(&raw).first().unwrap();
    assert!(x > 36.0 && x < 80.0, "centred cell text at x {x}");
}

#[test]
fn deep_nesting_renders_without_stack_overflow() {
    let depth = 5000;
    let html = format!("{}deepest{}", "<div>".repeat(depth), "</div>".repeat(depth));
    let raw = raw_pdf(&html2pdf_rs::render_html(&html));

    assert!(raw.contains("(deepest)"));
}

#[test]
fn self_importing_stylesheet_does_not_loop() {
    let dir = std::env::temp_dir().join(format!("html2pdf-import-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("loop.css"), "@import \"loop.css\"; p { color: red }").unwrap();
    let pdf = html2pdf_rs::render_html_with_base(
        "<link rel=\"stylesheet\" href=\"loop.css\"><p>Looped</p>",
        &dir,
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(Looped)"));
    assert!(raw.contains("1 0 0 rg"));
}

#[test]
fn colspan_and_rowspan_add_columns_instead_of_dropping_cells() {
    let pdf = html2pdf_rs::render_html(
        "<table><tr><td colspan=\"2\">AAA</td><td>BBB</td></tr><tr><td>a</td><td>b</td></tr></table>\
         <table><tr><td rowspan=\"2\">A</td><td>B</td></tr><tr><td>C</td><td>DDD</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("(BBB)"));
    assert!(raw.contains("(DDD)"));
}

#[test]
fn cli_paper_keeps_earlier_options() {
    let dir = std::env::temp_dir().join(format!("html2pdf-cli-paper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("in.html");
    let output = dir.join("out.pdf");
    std::fs::write(&input, "<p>x</p>").unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_html2pdf-rs"))
        .args(["--encrypt", "secret", "--landscape", "--paper", "letter"])
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap();
    let raw = raw_pdf(&std::fs::read(&output).unwrap());

    assert!(status.success());
    assert!(raw.contains("/Encrypt"));
    assert!(raw.contains("/MediaBox [0 0 792 612]"));
}

#[test]
fn rowspan_cell_is_drawn_once_and_centred_like_dompdf() {
    // Positions measured from dompdf 3.x output for the same document.
    let pdf = html2pdf_rs::render_html(
        "<style>@page{margin:36pt} body{margin:0;font-family:'Times New Roman';font-size:10pt} \
         table{border-collapse:collapse;width:100%} td{border:1px solid #000;padding:3px}</style>\
         <table><tr><td rowspan=\"2\">RA</td><td>RB</td></tr><tr><td>RC</td><td>RD</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);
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
    let raw = raw_pdf(&pdf);
    let index = raw.find("(Ket) Tj").unwrap();
    let (x, _) = *text_matrices(&raw[..index]).last().unwrap();

    assert!((x - 364.9).abs() < 0.1, "{x}");
}

#[test]
fn encryption_defaults_to_aes_and_rc4_is_opt_in() {
    let render = |options: html2pdf_rs::Options| {
        let pdf = html2pdf_rs::render_html_with_options("<p>x</p>", std::path::Path::new("."), &options);
        raw_pdf(&pdf)
    };

    assert!(render(html2pdf_rs::Options::default().encrypt("secret")).contains("/CFM /AESV2"));
    assert!(render(html2pdf_rs::Options::default().encrypt("secret").rc4()).contains("/V 1 /R 2"));
}

#[test]
fn local_files_outside_the_document_folder_need_a_chroot() {
    let directory = std::env::temp_dir().join(format!("html2pdf-default-chroot-{}", std::process::id()));
    let document = directory.join("doc");
    std::fs::create_dir_all(&document).unwrap();
    // A 3x2 PNG, told apart from the broken-image placeholder by its width.
    let mut image = Vec::new();
    image::RgbImage::new(3, 2)
        .write_to(&mut std::io::Cursor::new(&mut image), image::ImageFormat::Png)
        .unwrap();
    std::fs::write(document.join("inside.png"), &image).unwrap();
    std::fs::write(directory.join("outside.png"), &image).unwrap();
    let images = |options: &html2pdf_rs::Options, src: &str| {
        let pdf = html2pdf_rs::render_html_with_options(&format!("<img src=\"{src}\">"), &document, options);
        raw_pdf(&pdf).matches("/Width 3").count()
    };
    let default = html2pdf_rs::Options::default();
    let widened = html2pdf_rs::Options::default().chroot(&directory.to_string_lossy());

    let inside = images(&default, "inside.png");
    let outside = images(&default, "../outside.png");
    let outside_widened = images(&widened, "../outside.png");
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((inside, outside, outside_widened), (1, 0, 1));
}

#[test]
fn empty_base_means_current_folder() {
    // The CLI passes `Path::new("doc.html").parent()`, which is "", for a bare file name.
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:F;src:url('assets/fonts/DejaVuSans.ttf');}p{font-family:F}</style><p>A</p>",
        std::path::Path::new(""),
    );

    assert_eq!(raw_pdf(&pdf).matches("/FontFile2").count(), 1);
}

#[test]
fn svg_data_uri_image_is_drawn() {
    use base64::Engine;
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10' fill='red'/></svg>";
    let uri = base64::engine::general_purpose::STANDARD.encode(svg);
    let pdf = html2pdf_rs::render_html(&format!("<img src=\"data:image/svg+xml;base64,{uri}\">"));
    let raw = raw_pdf(&pdf);

    // Drawn as vector paths (a filled rect), not as the broken-image raster placeholder.
    assert!(!raw.contains("Im1 Do"));
    assert!(raw.contains("\nf\n"));
}

#[test]
fn fixed_box_percent_top_and_rotation() {
    use html2pdf_rs::layout::{Document, Effect};
    let html = "<style>@page{margin:0}</style>\
        <div style=\"position:fixed;top:50%;left:0;width:100%;transform:rotate(-30deg)\">W</div><p>x</p>";
    let document = Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let page = &document.pages[0];
    let text = page
        .overlays
        .iter()
        .find(|overlay| !overlay.line.items.is_empty())
        .expect("watermark line");

    // Half the page height, not half the font size.
    assert!((text.line.top - page.geometry.height / 2.0).abs() < 1.0, "top = {}", text.line.top);
    assert!(matches!(text.line.effects.first(), Some(Effect::Transform { .. })));
}

#[test]
fn image_and_font_streams_are_compressed() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let mut png = Vec::new();
    image::RgbImage::from_pixel(200, 200, image::Rgb([10, 20, 30]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    use base64::Engine;
    let uri = base64::engine::general_purpose::STANDARD.encode(&png);
    let pdf = html2pdf_rs::render_html_with_base(
        &format!("<style>@font-face{{font-family:F;src:url('DejaVuSans.ttf');}}p{{font-family:F}}</style><p>A</p><img src=\"data:image/png;base64,{uri}\">"),
        &base,
    );

    // 200x200 RGB is 120 KB raw; a flat colour deflates to almost nothing.
    assert!(pdf.len() < 40_000, "pdf is {} bytes", pdf.len());
    assert!(raw_pdf(&pdf).matches("/FlateDecode").count() >= 2);
}

#[test]
fn file_url_font_loads_inside_chroot_only() {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let html = format!(
        "<style>@font-face{{font-family:F;src:url('file://{}/DejaVuSans.ttf');}}p{{font-family:F}}</style><p>A</p>",
        fonts.display()
    );
    let count = |options: &html2pdf_rs::Options| {
        let pdf = html2pdf_rs::render_html_with_options(&html, std::path::Path::new("tests"), options);
        raw_pdf(&pdf).matches("/FontFile2").count()
    };

    let inside = count(&html2pdf_rs::Options::default().chroot(&fonts.to_string_lossy()));
    let outside = count(&html2pdf_rs::Options::default());

    assert_eq!((inside, outside), (1, 0));
}

#[test]
fn nested_table_in_cell_keeps_its_rows() {
    let html = "<table border=\"1\"><tr><td>Outer</td><td><table><tr><td>Inner</td></tr><tr><td>Second</td></tr></table></td></tr></table>";
    let document = html2pdf_rs::layout::Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let text: String = document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.items)
        .filter_map(|item| match item {
            html2pdf_rs::layout::InlineItem::Text(run) => Some(run.text.as_str()),
            _ => None,
        })
        .collect();

    assert!(text.contains("Inner") && text.contains("Second"), "text = {text:?}");
}

#[test]
fn jpeg_is_embedded_as_is() {
    use base64::Engine;
    let mut jpeg = Vec::new();
    image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([(x * 4) as u8, (y * 5) as u8, 90]))
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();
    let uri = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    let pdf = html2pdf_rs::render_html(&format!("<img src=\"data:image/jpeg;base64,{uri}\">"));

    assert!(raw_pdf(&pdf).contains("/DCTDecode"));
    // The JPEG bytes appear verbatim in the file.
    assert!(pdf.windows(jpeg.len()).any(|window| window == jpeg.as_slice()));
}

#[test]
fn positioned_box_opacity_applies_once() {
    let pdf = html2pdf_rs::render_html("<div style=\"position:absolute;top:0;opacity:0.1\">W</div>");
    let raw = raw_pdf(&pdf);

    assert!(raw.contains("/ca 0.1"), "alpha states: {:?}", raw.matches("/ca ").count());
    assert!(!raw.contains("/ca 0.01"));
}

#[test]
fn columns_do_not_shrink_below_their_longest_word() {
    use html2pdf_rs::layout::{Document, InlineItem};
    let cells: String = (0..14).map(|i| format!("<td>01/11/2026-{i}</td>")).collect();
    let html = format!("<table><tr>{cells}</tr></table>");
    let document = Document::from_html_with_options(&html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let mut runs: Vec<(f32, f32)> = document.pages[0]
        .lines
        .iter()
        .filter(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(_))))
        .map(|line| (line.left, line.left + line.width))
        .collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Each cell's text ends before the next one starts.
    for pair in runs.windows(2) {
        assert!(pair[0].1 <= pair[1].0 + 0.5, "overlap: {pair:?}");
    }
}

#[test]
fn no_tagging_drops_structure_but_keeps_text() {
    let html = "<html lang='id'><h1>Judul</h1><p>Isi</p></html>";
    let base = std::path::Path::new(".");
    let tagged = raw_pdf(&html2pdf_rs::render_html(html));
    let plain = raw_pdf(&html2pdf_rs::render_html_with_options(html, base, &html2pdf_rs::Options::default().no_tagging()));
    let ua = raw_pdf(&html2pdf_rs::render_html_with_options(html, base, &html2pdf_rs::Options::default().no_tagging().pdf_ua()));

    assert!(tagged.contains("/StructTreeRoot") && tagged.contains("/MCID"));
    assert!(!plain.contains("/StructTreeRoot") && !plain.contains("/MCID") && !plain.contains("/StructParents"));
    assert!(plain.contains("Judul"), "text still drawn");
    // PDF/UA needs tags, so it wins over no_tagging.
    assert!(ua.contains("/StructTreeRoot"));
}

#[test]
fn percent_width_table_in_cell_fits_the_cell() {
    use html2pdf_rs::layout::{Document, InlineItem};
    let html = "<table style=\"width:100%\"><tr>\
        <td style=\"width:50%\"><table style=\"width:100%\"><tr><td>L1</td><td>LEFTVALUE</td></tr></table></td>\
        <td style=\"width:50%\"><table style=\"width:100%\"><tr><td>R1</td><td>RIGHTVALUE</td></tr></table></td>\
        </tr></table>";
    let document = Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let page = &document.pages[0];
    let left_of = |needle: &str| {
        page.lines
            .iter()
            .find(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(run) if run.text.contains(needle))))
            .map(|line| line.left)
            .unwrap_or(f32::NAN)
    };
    let content_width = page.geometry.width - page.geometry.margin_left - page.geometry.margin_right;

    // Each nested table stays inside its own half of the page.
    assert!(left_of("LEFTVALUE") < content_width / 2.0, "left value at {}", left_of("LEFTVALUE"));
    assert!(left_of("RIGHTVALUE") < content_width, "right value at {}", left_of("RIGHTVALUE"));
    assert!(left_of("R1") >= content_width / 2.0 - 1.0);
}

#[test]
fn justify_leaves_the_last_line_unstretched() {
    use html2pdf_rs::css::TextAlign;
    let words = "kata ".repeat(60);
    let html = format!("<p style=\"text-align:justify;width:200px\">{words}akhir</p>");
    let document = html2pdf_rs::layout::Document::from_html_with_options(&html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let aligns: Vec<TextAlign> = document.pages[0].lines.iter().filter(|line| !line.items.is_empty()).map(|line| line.align).collect();

    assert!(aligns.len() > 2);
    assert!(aligns[..aligns.len() - 1].iter().all(|align| *align == TextAlign::Justify));
    assert_eq!(*aligns.last().unwrap(), TextAlign::Left);
}

#[test]
fn nested_table_cell_is_as_tall_as_its_content() {
    use html2pdf_rs::layout::{Document, InlineItem};
    let html = "<table><tr><td><table><tr><td>a</td></tr><tr><td>b</td></tr><tr><td>c</td></tr></table></td></tr></table>";
    let document = Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let lines = &document.pages[0].lines;
    let text_bottom = lines
        .iter()
        .filter(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(_))))
        .map(|line| line.top + line.height)
        .fold(0.0f32, f32::max);
    let outer_box = lines.iter().filter(|line| line.items.is_empty()).map(|line| line.top + line.height).fold(0.0f32, f32::max);

    let texts = lines.iter().filter(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(_)))).count();
    assert_eq!(texts, 3);
    // Padding adds a few points; the old line sum made the outer cell about twice as tall.
    assert!(outer_box < text_bottom + 6.0, "outer box ends at {outer_box}, text at {text_bottom}");
}

#[test]
fn block_border_inside_a_cell_is_kept() {
    let html = "<table><tr><td><div style=\"border-bottom:1px solid #000\">Judul</div>isi</td></tr></table>";
    let document = html2pdf_rs::layout::Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());

    assert!(document.pages[0].lines.iter().any(|line| line.border.is_some()), "the heading rule was dropped");
}

#[test]
fn spaces_follow_the_source_across_inline_elements() {
    use html2pdf_rs::layout::{Document, InlineItem};
    let text_of = |html: &str| -> String {
        let document = Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
        document.pages[0]
            .lines
            .iter()
            .flat_map(|line| &line.items)
            .filter_map(|item| match item {
                InlineItem::Text(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect()
    };

    assert_eq!(text_of("<p>ini, <strong>Rabu</strong>, tanggal</p>"), "ini, Rabu, tanggal");
    assert_eq!(text_of("<p>a<b>b</b>c d</p>"), "abc d");
    assert_eq!(text_of("<p>p <b> q </b> r</p>"), "p q r");
    assert_eq!(text_of("<p>s\n<b>t</b></p>"), "s t");
}

#[test]
fn table_bottom_margin_separates_the_next_block() {
    use html2pdf_rs::layout::{Document, InlineItem};
    let top_of_after = |margin: &str| {
        let html = format!("<table style=\"margin-bottom:{margin}\"><tr><td>a</td></tr></table><p style=\"margin-top:0\">AFTER</p>");
        let document = Document::from_html_with_options(&html, std::path::Path::new("."), &html2pdf_rs::Options::default());
        document.pages[0]
            .lines
            .iter()
            .find(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(run) if run.text == "AFTER")))
            .map(|line| line.top)
            .unwrap()
    };

    // 40px is 30pt at 96 dpi.
    assert!((top_of_after("40px") - top_of_after("0") - 30.0).abs() < 0.5);
}

#[test]
fn percent_cell_widths_are_honoured() {
    use html2pdf_rs::layout::{Document, InlineItem};
    // Padding pushes the desired total past the table width, the case that used to squeeze the label column.
    let html = format!(
        "<table style=\"width:100%\"><tr><td style=\"width:28%;padding:6px\">Information Cases</td>\
         <td style=\"width:72%;padding:6px\">VALUE {}</td></tr></table>",
        "panjang ".repeat(40)
    );
    let document = Document::from_html_with_options(&html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let page = &document.pages[0];
    let content_width = page.geometry.width - page.geometry.margin_left - page.geometry.margin_right;
    let value_left = page
        .lines
        .iter()
        .find(|line| line.items.iter().any(|item| matches!(item, InlineItem::Text(run) if run.text == "VALUE")))
        .map(|line| line.left)
        .unwrap();

    // The second column starts 28% in, plus its cell padding.
    assert!((value_left - content_width * 0.28).abs() < 6.0, "value at {value_left}, expected about {}", content_width * 0.28);
}

#[test]
fn min_height_box_encloses_padding_and_content() {
    let html = "<div style=\"border:1px solid #000;padding:10px;min-height:48px\">x</div>";
    let document = html2pdf_rs::layout::Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let line = &document.pages[0].lines[0];
    let box_height = line.height + line.box_extend[0] + line.box_extend[1];

    // content-box: 48px content + 2 x 10px padding = 68px = 51pt; borders are drawn on the box edge.
    assert!((box_height - 51.0).abs() < 0.5, "box is {box_height}pt");
}

#[test]
fn padding_is_inside_the_border_box() {
    let html = "<div style=\"border:1px solid #000;padding:20px\">x</div>";
    let document = html2pdf_rs::layout::Document::from_html_with_options(html, std::path::Path::new("."), &html2pdf_rs::Options::default());
    let line = &document.pages[0].lines[0];

    assert_eq!(line.box_extend, [15.0, 15.0]);
}

#[test]
fn nth_child_stripes_count_per_parent() {
    // Matched from a once-per-document cache; stripes must still restart in each parent.
    let rows = |n: usize| (0..n).map(|i| format!("<tr><td>r{i}</td></tr>")).collect::<String>();
    let pdf = html2pdf_rs::render_html(&format!(
        "<style>tr:nth-child(even) td{{background:#ff0000}} p:nth-of-type(2){{background:#0000ff}}</style>\
         <table>{}</table><table>{}</table><div><span>s</span><p>a</p><p>b</p><p>c</p></div>",
        rows(4),
        rows(3)
    ));
    let raw = raw_pdf(&pdf);

    assert_eq!(raw.matches("1 0 0 rg").count(), 3);
    assert_eq!(raw.matches("0 0 1 rg").count(), 1);
}

#[test]
fn class_prefilter_keeps_matching_selectors() {
    let pdf = html2pdf_rs::render_html(
        "<style>div .a.b{background:#ff0000} td.x:first-child{background:#0000ff}</style>\
         <div><p class=\"b c a\">hit</p><p class=\"a\">miss</p></div><table><tr><td class=\"x\">hit</td><td class=\"x\">miss</td></tr></table>",
    );
    let raw = raw_pdf(&pdf);

    assert_eq!(raw.matches("1 0 0 rg").count(), 1);
    assert_eq!(raw.matches("0 0 1 rg").count(), 1);
}

#[test]
fn max_width_and_max_height_keep_the_image_ratio() {
    // A 2x4 image limited to 100x100px must stay 1:2, i.e. 37.5x75pt, never stretched.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAAECAIAAAArjXluAAAAEElEQVR4nGP4z8AARAzYKAB3pAf53le34gAAAABJRU5ErkJggg==";
    let pdf = html2pdf_rs::render_html(&format!(
        "<img src=\"data:image/png;base64,{png}\" style=\"max-width:100px;max-height:100px;height:400px\">\
         <img src=\"data:image/png;base64,{png}\" style=\"max-width:100px\">"
    ));
    let raw = raw_pdf(&pdf);

    // First: explicit height capped to 100px, auto width follows. Second: 2px wide, not widened to 100px.
    assert!(raw.contains("37.5 0 0 75 "), "{raw}");
    assert!(raw.contains("1.5 0 0 3 "));
}

#[test]
fn links_have_no_visible_border() {
    let raw = raw_pdf(&html2pdf_rs::render_html("<a href=\"https://example.com\">x</a>"));

    assert!(raw.contains("/Border [0 0 0]"), "{raw}");
}

#[test]
fn clip_boxes_move_with_table_cell_content() {
    let pdf = html2pdf_rs::render_html(
        "<p>a</p><p>b</p><table><tr><td><div style=\"overflow:hidden;height:20px\">dalam</div></td></tr></table>",
    );
    let raw = raw_pdf(&pdf);
    let number = |line: &str| line.split_whitespace().map(|n| n.parse::<f32>().unwrap_or(0.0)).collect::<Vec<_>>();
    let clip = raw.lines().zip(raw.lines().skip(1)).find(|(_, next)| next.trim() == "W").map(|(rect, _)| number(rect)).expect("clip");
    let baseline = raw.lines().take_while(|line| !line.contains("(dalam)")).filter(|line| line.ends_with(" Tm") || line.ends_with(" Td")).last().map(number).expect("text position");
    let y = baseline[baseline.len() - 2];

    assert!(y > clip[1] && y < clip[1] + clip[3], "text at {y} outside clip {clip:?}\n{raw}");
}

#[test]
fn inline_backgrounds_and_empty_bars_are_painted() {
    let raw = raw_pdf(&html2pdf_rs::render_html(
        "<p>a <span style=\"background:#ff0000;padding:1px 8px\">b</span></p>\
         <div style=\"background:#00ff00;height:6px;width:60%\"></div>",
    ));

    assert!(raw.contains("1 0 0 rg"), "badge fill: {raw}");
    assert!(raw.contains("0 1 0 rg"), "bar fill: {raw}");
}

#[test]
fn empty_cells_keep_their_height() {
    let raw = raw_pdf(&html2pdf_rs::render_html(
        "<table><tr><td style=\"height:40px;background:#ff0000;padding:0\"></td></tr></table>",
    ));

    // 40px is 30pt.
    assert!(raw.lines().any(|line| line.ends_with(" re") && line.split_whitespace().nth(3) == Some("30")), "{raw}");
}

#[test]
fn percent_columns_never_overflow_and_box_grids_shrink_to_fit() {
    let cells = "<td style=\"width:33.33%;background:#ff0000;padding:0\">x</td>".repeat(4);
    let boxes = "<td style=\"padding:0\"><div style=\"width:40px;height:40px;background:#00ff00\"></div></td>".repeat(2);
    let raw = raw_pdf(&html2pdf_rs::render_html(&format!(
        "<table style=\"width:400px;border-collapse:collapse\"><tr>{cells}</tr></table><table style=\"border-collapse:collapse\"><tr>{boxes}</tr></table>"
    )));
    let widths = |color: &str| {
        let mut fill = "";
        let mut found = Vec::new();
        for line in raw.lines() {
            if line.ends_with(" rg") {
                fill = line;
            } else if line.ends_with(" re") && fill == color {
                found.push(line.split_whitespace().nth(2).unwrap().parse::<f32>().unwrap());
            }
        }
        found
    };

    // 400px = 300pt shared by four columns; two 40px boxes stay 30pt each.
    assert_eq!(widths("1 0 0 rg"), vec![75.0; 4], "{raw}");
    assert!(widths("0 1 0 rg").iter().all(|&width| width == 30.0), "{raw}");
}

#[test]
fn child_blocks_inherit_text_align_and_hidden_cells_clip() {
    let x_of = |html: &str| {
        let raw = raw_pdf(&html2pdf_rs::render_html(html));
        let line = raw.lines().find(|line| line.ends_with(" Tm")).expect("text").to_string();
        line.split_whitespace().nth(4).unwrap().parse::<f32>().unwrap()
    };
    assert!(x_of("<div style=\"text-align:center\"><div>x</div></div>") > 200.0);

    let raw = raw_pdf(&html2pdf_rs::render_html(
        "<table style=\"width:100px;table-layout:fixed\"><tr><td style=\"overflow:hidden;white-space:nowrap\">teks yang jauh lebih panjang dari selnya</td></tr></table>",
    ));
    assert!(raw.lines().any(|line| line.trim() == "W"), "{raw}");
}

#[test]
fn universal_margin_reset_removes_page_margins() {
    let raw = raw_pdf(&html2pdf_rs::render_html(
        "<style>@page { margin: 20mm } * { margin: 0; padding: 0 }</style><p>x</p>",
    ));
    let line = raw.lines().find(|line| line.ends_with(" Tm")).expect("text");

    assert_eq!(line.split_whitespace().nth(4), Some("0"), "{line}");
}

#[test]
fn a_table_keeps_the_spacing_of_the_block_it_opens() {
    let y = |html: &str| {
        let raw = raw_pdf(&html2pdf_rs::render_html(html));
        let line = raw.lines().filter(|line| line.ends_with(" Tm")).last().expect("text").to_string();
        line.split_whitespace().nth(5).unwrap().parse::<f32>().unwrap()
    };
    let table = "<table><tr><td>x</td></tr></table>";

    assert!(y(table) - y(&format!("<div style=\"margin-top:40px\">{table}</div>")) >= 29.0);
}

#[test]
fn a_nested_table_taller_than_the_space_left_keeps_every_row() {
    let rows = (0..30).map(|i| format!("<tr><td>baris{i}x</td></tr>")).collect::<String>();
    let filler = "<p>isi</p>".repeat(25);
    let raw = raw_pdf(&html2pdf_rs::render_html(&format!("{filler}<table><tr><td><table>{rows}</table></td></tr></table>")));

    for i in 0..30 {
        assert!(raw.contains(&format!("(baris{i}x)")), "row {i} lost");
    }
}
