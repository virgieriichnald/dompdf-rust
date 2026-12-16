mod common;
use common::*;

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
fn resolves_calc_percent_against_containing_width() {
    let plain = html2pdf_rs::render_html("<p style=\"margin-top:1pt\">Atas</p>");
    let calculated = html2pdf_rs::render_html("<p style=\"margin-top:calc(10% + 1pt)\">Atas</p>");
    let plain_y = text_matrices(&String::from_utf8_lossy(&plain))[0].1;
    let calculated_y = text_matrices(&String::from_utf8_lossy(&calculated))[0].1;
    let shift = plain_y - calculated_y;

    assert!(shift > 40.0 && shift < 60.0);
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
