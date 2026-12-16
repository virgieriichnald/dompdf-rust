mod common;
use common::{pdf_rects};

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
    let raw = String::from_utf8_lossy(&pdf);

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
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/SMask"));
    assert!(raw.contains("/DeviceGray"));

    let options = html2pdf_rs::Options::default().pdf_a();
    let pdf_a = html2pdf_rs::render_html_with_options(&html, Path::new("."), &options);
    assert!(!String::from_utf8_lossy(&pdf_a).contains("/SMask"));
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
    let raw = String::from_utf8_lossy(&pdf);
    std::fs::remove_file(&path).unwrap();

    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("Im1 Do"));
}

#[test]
fn draws_background_and_border() {
    let pdf = html2pdf_rs::render_html(
        "<div style=\"background-color:#ff0000;border:2px solid blue\">Kotak</div>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("Kotak"));
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("0 0 1 rg"));
    assert!(raw.contains(" re"));
}

#[test]
fn embeds_inline_svg() {
    let pdf = html2pdf_rs::render_html(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\">\
         <rect width=\"20\" height=\"20\" fill=\"red\"/></svg>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    // Inline SVG is drawn as vector paths, not as the raster image XObject.
    assert!(raw.contains("/Subtype /Image"));
    assert!(!raw.contains("Im1 Do"));
    assert!(raw.contains("\nf\n"));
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
    let rejected = String::from_utf8_lossy(&rejected);
    let accepted = String::from_utf8_lossy(&accepted);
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

    assert!(String::from_utf8_lossy(&pdf).contains("/Subtype /Image"));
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
    let raw = String::from_utf8_lossy(&pdf);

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
        pdf_rects(&String::from_utf8_lossy(&pdf))[0]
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
        background_image_transforms(&String::from_utf8_lossy(&pdf))[0]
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
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("60 0 0 30 "), "raw={raw}");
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
    let raw = String::from_utf8_lossy(&pdf);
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
        String::from_utf8_lossy(&raw).into_owned()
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
        background_image_transforms(&String::from_utf8_lossy(&raw))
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
        background_image_transforms(&String::from_utf8_lossy(&raw))[0]
    };

    let width_only = render("20pt");
    assert!((width_only[0] - 20.0).abs() < 0.01);
    assert!((width_only[3] - 10.0).abs() < 0.01);

    let height_only = render("auto 10pt");
    assert!((height_only[0] - 20.0).abs() < 0.01);
    assert!((height_only[3] - 10.0).abs() < 0.01);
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
        let raw = String::from_utf8_lossy(&pdf);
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
