use super::*;
use scraper::ElementRef;

/// Gives a bare number from an HTML size attribute the `px` unit. Other values,
/// such as `50%` or `2em`, are returned unchanged.
pub(super) fn html_pixel_value(value: &str) -> String {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        format!("{trimmed}px")
    } else {
        trimmed.to_string()
    }
}

pub(super) fn find_matching_paren(input: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(index),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

pub(super) fn presentational_declarations(element: &ElementRef) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    let tag = element.value().name();

    for (attribute, property) in [("bgcolor", "background-color"), ("color", "color")] {
        if let Some(value) = element.attr(attribute) {
            push_declaration(&mut declarations, property, value);
        }
    }
    if let Some(value) = element.attr("background") {
        push_declaration(
            &mut declarations,
            "background-image",
            format!("url(\"{}\")", value.replace('"', "%22")),
        );
    }
    if let Some(value) = element.attr("align") {
        let lower = value.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "top" | "middle" | "bottom" | "baseline") {
            push_declaration(&mut declarations, "vertical-align", lower);
        } else if let Some(align) = parse_align(value) {
            push_declaration(&mut declarations, "text-align", align_name(align));
        }
    }
    if let Some(value) = element.attr("valign") {
        push_declaration(&mut declarations, "vertical-align", value);
    }
    if element.attr("nowrap").is_some() {
        push_declaration(&mut declarations, "white-space", "nowrap");
    }
    if let Some(value) = element.attr("clear") {
        let value = if value.trim().eq_ignore_ascii_case("all") {
            "both"
        } else {
            value
        };
        push_declaration(&mut declarations, "clear", value);
    }
    if let Some(value) = element.attr("type")
        && let Some(list) = list_style_from_html_type(value)
    {
        push_declaration(&mut declarations, "list-style-type", list_style_name(list));
    }
    for (attribute, property) in [
        ("width", "width"),
        ("height", "height"),
        ("cellpadding", "padding"),
        ("cellspacing", "border-spacing"),
        ("hspace", "margin-left"),
        ("vspace", "margin-top"),
    ] {
        if let Some(value) = element.attr(attribute) {
            // HTML sizes given as bare numbers are pixels, not points.
            let value = html_pixel_value(value);
            push_declaration(&mut declarations, property, value.clone());
            if attribute == "hspace" {
                push_declaration(&mut declarations, "margin-right", value);
            } else if attribute == "vspace" {
                push_declaration(&mut declarations, "margin-bottom", value);
            }
        }
    }
    if let Some(value) = element.attr("border") {
        if value.trim() == "0" {
            push_declaration(&mut declarations, "border", "none");
        } else {
            push_declaration(&mut declarations, "border", format!("{value} solid"));
        }
    }
    if let Some(value) = element.attr("bordercolor") {
        push_declaration(&mut declarations, "border-color", value);
    }
    if tag == "font" {
        if let Some(value) = element.attr("face") {
            push_declaration(&mut declarations, "font-family", value);
        }
        if let Some(value) = element.attr("size")
            && let Some(size) = html_font_size(value)
        {
            push_declaration(&mut declarations, "font-size", size);
        }
    }

    declarations
}

pub(super) fn html_font_size(value: &str) -> Option<&'static str> {
    match value.trim().parse::<i32>().ok()? {
        1 => Some("x-small"),
        2 => Some("small"),
        3 => Some("medium"),
        4 => Some("large"),
        5 => Some("x-large"),
        6 => Some("xx-large"),
        7 => Some("xxx-large"),
        _ => None,
    }
}

pub(super) fn css_list_style_type(value: &str) -> Option<ListStyle> {
    match value.trim().to_ascii_lowercase().as_str() {
        "disc" => Some(ListStyle::Disc),
        "circle" => Some(ListStyle::Circle),
        "square" => Some(ListStyle::Square),
        "decimal" => Some(ListStyle::Decimal),
        "lower-alpha" | "lower-latin" => Some(ListStyle::LowerAlpha),
        "upper-alpha" | "upper-latin" => Some(ListStyle::UpperAlpha),
        "lower-roman" => Some(ListStyle::LowerRoman),
        "upper-roman" => Some(ListStyle::UpperRoman),
        "decimal-leading-zero" => Some(ListStyle::DecimalLeadingZero),
        "lower-greek" => Some(ListStyle::LowerGreek),
        "upper-greek" => Some(ListStyle::UpperGreek),
        "none" => Some(ListStyle::None),
        _ => None,
    }
}

pub fn list_style_from_html_type(value: &str) -> Option<ListStyle> {
    let value = value.trim();
    match value {
        "a" => Some(ListStyle::LowerAlpha),
        "A" => Some(ListStyle::UpperAlpha),
        "i" => Some(ListStyle::LowerRoman),
        "I" => Some(ListStyle::UpperRoman),
        _ => match value.to_ascii_lowercase().as_str() {
            "1" | "decimal" => Some(ListStyle::Decimal),
            "disc" => Some(ListStyle::Disc),
            "circle" => Some(ListStyle::Circle),
            "square" => Some(ListStyle::Square),
            _ => None,
        },
    }
}

pub(super) fn list_style_name(style: ListStyle) -> &'static str {
    match style {
        ListStyle::Disc => "disc",
        ListStyle::Circle => "circle",
        ListStyle::Square => "square",
        ListStyle::Decimal => "decimal",
        ListStyle::LowerAlpha => "lower-alpha",
        ListStyle::UpperAlpha => "upper-alpha",
        ListStyle::LowerRoman => "lower-roman",
        ListStyle::UpperRoman => "upper-roman",
        ListStyle::DecimalLeadingZero => "decimal-leading-zero",
        ListStyle::LowerGreek => "lower-greek",
        ListStyle::UpperGreek => "upper-greek",
        ListStyle::None => "none",
        ListStyle::Custom(_) => "disc",
    }
}

pub(super) fn align_name(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "justify",
    }
}

