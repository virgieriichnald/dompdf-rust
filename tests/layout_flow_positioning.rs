mod common;
use common::*;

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
fn applies_relative_positioning_offsets() {
    let pdf =
        html2pdf_rs::render_html("<div style=\"position:relative;left:40pt;top:10pt\">Geser</div>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("1 0 0 1 94 "));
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
fn visibility_hidden_hides_text_but_keeps_space() {
    let pdf =
        html2pdf_rs::render_html("<p><span style=\"visibility:hidden\">Ghost</span> Shown</p>");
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
fn inset_shorthand_sets_all_offsets() {
    use html2pdf_rs::css::{Style, style_for};
    use scraper::{Element, Html};

    let document = Html::parse_fragment("<div style=\"position:absolute;inset:10px 20px\">X</div>");
    let element = document.root_element().first_element_child().unwrap();
    let style = style_for(&element, &Style::default(), &[]);
    assert!(style.offset_top.is_some() && style.offset_bottom.is_some());
    assert!(style.offset_left.is_some() && style.offset_right.is_some());
    assert_eq!(
        format!("{:?}", style.offset_top),
        format!("{:?}", style.offset_bottom)
    );
    assert_eq!(
        format!("{:?}", style.offset_left),
        format!("{:?}", style.offset_right)
    );
}

#[test]
fn deep_nesting_renders_without_stack_overflow() {
    let depth = 5000;
    let html = format!("{}deepest{}", "<div>".repeat(depth), "</div>".repeat(depth));
    let raw = String::from_utf8_lossy(&html2pdf_rs::render_html(&html)).into_owned();

    assert!(raw.contains("(deepest)"));
}
