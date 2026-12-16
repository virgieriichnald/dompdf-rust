mod common;
use common::*;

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
fn css_max_width_clamps_background() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"max-width:100pt;background:red\">AAAA BBBB CCCC DDDD EEEE FFFF</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);
    let rect = pdf_rects(&raw)[0];

    assert!((rect[2] - 100.0).abs() < 0.5, "rect={rect:?}");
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
fn currentcolor_border_uses_text_colour() {
    let pdf =
        html2pdf_rs::render_html("<p style=\"color:red;border:1px solid currentcolor\">X</p>");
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
    let mut ys: Vec<i64> = text_matrices(&raw)
        .iter()
        .map(|(_, y)| (*y * 10.0) as i64)
        .collect();
    ys.sort();
    ys.dedup();
    let lines = ys.len();
    assert!(lines > 1, "text should wrap");
    assert_eq!(pdf_rects(&raw).len(), 2 * lines + 2);
}

#[test]
fn per_corner_radius_draws_curves() {
    let plain = html2pdf_rs::render_html("<div style=\"border:1px solid red;width:100px\">X</div>");
    let rounded = html2pdf_rs::render_html(
        "<div style=\"border:1px solid red;width:100px;border-top-left-radius:10px\">X</div>",
    );
    let plain = String::from_utf8_lossy(&plain).matches(" c\n").count();
    let rounded_raw = String::from_utf8_lossy(&rounded).to_string();
    let rounded_count = rounded_raw.matches(" c\n").count();
    assert!(
        rounded_count > plain,
        "plain {plain}, rounded {rounded_count}"
    );
    // The rounded path starts at (left + radius, top). Only the top-left corner is
    // rounded, so a curve must end on that same top edge at that same x.
    let start = rounded_raw
        .lines()
        .find(|line| line.ends_with(" m"))
        .unwrap();
    let mut parts = start.split_whitespace();
    let (x, y) = (parts.next().unwrap(), parts.next().unwrap());
    assert!(
        rounded_raw
            .lines()
            .any(|line| line.ends_with(&format!(" {x} {y} c"))),
        "no curve at the top-left corner"
    );
}
