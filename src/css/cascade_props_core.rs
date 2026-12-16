use super::*;

pub(super) fn apply_core_declaration(style: &mut Style, property: &str, value: &str, parent_size: f32, containing_width: f32, containing_height: f32, line_height_value: &mut Option<String>) {
    match property {
        "color" => {
            if let Some(color) = parse_color(value) {
                style.color = color;
                style.color_alpha = parse_color_alpha(value).unwrap_or(1.0);
            }
        }
        "font" => {
            if let Some(height) = apply_font_shorthand(style, value, parent_size) {
                *line_height_value = Some(height);
            }
        }
        "font-size" => {
            if let Some(size) = parse_font_size(value, parent_size, style.px_scale) {
                style.font_size = size;
            }
        }
        "font-weight" => {
            style.bold = matches!(value.to_ascii_lowercase().as_str(), "bold" | "bolder")
                || value.parse::<u32>().is_ok_and(|weight| weight >= 600);
        }
        "font-style" => {
            let lower = value.to_ascii_lowercase();
            style.italic = lower == "italic" || lower == "oblique";
        }
        "line-height" => *line_height_value = Some(value.to_string()),
        "width" => {
            style.width =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "height" => {
            style.height =
                parse_length_resolved(value, parent_size, containing_height, style.px_scale);
        }
        "min-width" => {
            style.min_width =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "max-width" => {
            style.max_width =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "min-height" => {
            style.min_height =
                parse_length_resolved(value, parent_size, containing_height, style.px_scale);
        }
        "max-height" => {
            style.max_height =
                parse_length_resolved(value, parent_size, containing_height, style.px_scale);
        }
        "margin" => {
            if let Some([top, right, bottom, left]) = parse_box_shorthand_resolved(
                value,
                parent_size,
                containing_width,
                style.px_scale,
            ) {
                style.margin_top = top;
                style.margin_right = right;
                style.margin_bottom = bottom;
                style.margin_left = left;
            }
        }
        "margin-top" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.margin_top = length;
            }
        }
        "margin-right" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.margin_right = length;
            }
        }
        "margin-bottom" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.margin_bottom = length;
            }
        }
        "margin-left" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.margin_left = length;
            }
        }
        "page" => {
            let name = value.trim().trim_matches(['"', '\'']).to_string();
            if !name.is_empty() {
                style.page_name = Some(name);
            }
        }
        "page-break-before" | "break-before" => {
            if let Some(value) = parse_page_break(value) {
                style.page_break_before = value;
            }
        }
        "page-break-after" | "break-after" => {
            if let Some(value) = parse_page_break(value) {
                style.page_break_after = value;
            }
        }
        "page-break-inside" | "break-inside" => {
            if let Some(value) = parse_break_inside(value) {
                style.page_break_inside = value;
            }
        }
        "orphans" => {
            if let Some(value) = parse_positive_u32(value) {
                style.orphans = value;
            }
        }
        "widows" => {
            if let Some(value) = parse_positive_u32(value) {
                style.widows = value;
            }
        }
        "position" => {
            style.position = match value.trim().to_ascii_lowercase().as_str() {
                "relative" => Position::Relative,
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                _ => Position::Static,
            };
        }
        "float" => {
            style.float = match value.trim().to_ascii_lowercase().as_str() {
                "left" => Float::Left,
                "right" => Float::Right,
                _ => Float::None,
            };
        }
        "clear" => {
            style.clear = match value.trim().to_ascii_lowercase().as_str() {
                "left" => Clear::Left,
                "right" => Clear::Right,
                "left right" | "right left" | "both" => Clear::Both,
                _ => Clear::None,
            };
        }
        "z-index" => {
            if let Ok(value) = value.trim().parse::<i32>() {
                style.z_index = value;
            }
        }
        "left" => {
            style.offset_left =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "right" => {
            style.offset_right =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "top" => {
            style.offset_top =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "bottom" => {
            style.offset_bottom =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale);
        }
        "quotes" => {
            if value.trim().eq_ignore_ascii_case("none") {
                style.quotes = Vec::new();
            } else {
                let tokens = split_css_tokens(value);
                let quotes = tokens
                    .chunks(2)
                    .filter(|pair| pair.len() == 2)
                    .map(|pair| (pair[0].clone(), pair[1].clone()))
                    .collect::<Vec<_>>();
                if !quotes.is_empty() {
                    style.quotes = quotes;
                }
            }
        }
        "content" => {
            if value.trim().eq_ignore_ascii_case("none")
                || value.trim().eq_ignore_ascii_case("normal")
            {
                style.content = None;
            } else {
                style.content = Some(value.trim().to_string());
            }
        }
        _ => {}
    }
}

