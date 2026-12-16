mod common;
use common::*;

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
    assert!(
        header_ys.iter().all(|y| (y - header_ys[0]).abs() < 0.01),
        "{header_ys:?}"
    );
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
        assert!(
            (actual_x - x).abs() < 0.05 && (actual_y - y).abs() < 0.05,
            "{text}: {actual_x},{actual_y}"
        );
    }
}

#[test]
fn table_honours_left_margin() {
    let plain = html2pdf_rs::render_html("<table><tr><td>X</td></tr></table>");
    let shifted =
        html2pdf_rs::render_html("<table style=\"margin-left:50px\"><tr><td>X</td></tr></table>");
    let plain_x = text_matrices(&String::from_utf8_lossy(&plain))
        .last()
        .unwrap()
        .0;
    let shifted_x = text_matrices(&String::from_utf8_lossy(&shifted))
        .last()
        .unwrap()
        .0;
    // 50px is 37.5pt; the margin must be applied once, not twice.
    assert!(
        (shifted_x - plain_x - 37.5).abs() < 0.1,
        "shift was {}",
        shifted_x - plain_x
    );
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
    for (text, x, y) in [
        ("RA", 39.0, 784.8),
        ("RB", 214.9, 793.4),
        ("RD", 385.7, 776.3),
    ] {
        let (actual_x, actual_y) = at(text);
        assert!(
            (actual_x - x).abs() < 0.1 && (actual_y - y).abs() < 0.1,
            "{text}: {actual_x},{actual_y}"
        );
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
