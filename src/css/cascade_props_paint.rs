use super::*;

pub(super) fn apply_paint_declaration(
    style: &mut Style,
    property: &str,
    value: &str,
    parent_size: f32,
    containing_width: f32,
    containing_height: f32,
) {
    match property {
        "counter-reset" => style.counter_reset = parse_counters(value, 0),
        "counter-set" => style.counter_set = parse_counters(value, 0),
        "counter-increment" => style.counter_increment = parse_counters(value, 1),
        "font-family" => {
            if let Some(family) = clean_family(value) {
                style.font_family = family;
            }
        }
        "text-decoration" | "text-decoration-line" => {
            let decoration = value.to_ascii_lowercase();
            style.underline = decoration.contains("underline");
            style.overline = decoration.contains("overline");
            style.line_through = decoration.contains("line-through");
        }
        "background-color" => {
            style.background = parse_color(value);
            style.background_alpha = parse_color_alpha(value).unwrap_or(1.0);
        }
        "background-image" => {
            style.background_image = if value.trim().eq_ignore_ascii_case("none") {
                None
            } else {
                extract_url(value)
            };
        }
        "background-repeat" => {
            style.background_repeat = parse_background_repeat(value);
        }
        "background-size" => {
            if let Some(size) =
                parse_background_size(value, style.font_size, containing_width, style.px_scale)
            {
                style.background_size = size;
            }
        }
        "background-attachment" => {
            if let Some(attachment) = parse_background_attachment(value) {
                style.background_attachment = attachment;
            }
        }
        "background-clip" => {
            if let Some(background_box) = parse_background_box(value) {
                style.background_clip = background_box;
            }
        }
        "background-origin" => {
            if let Some(background_box) = parse_background_box(value) {
                style.background_origin = background_box;
            }
        }
        "background-position" => {
            let tokens: Vec<_> = value.split_whitespace().collect();
            let resolve = |token: &str, basis: f32| match token.to_ascii_lowercase().as_str() {
                "left" | "top" => Some((0.0, false)),
                "center" => Some((0.5, false)),
                "right" | "bottom" => Some((1.0, false)),
                _ => parse_length_resolved(token, style.font_size, basis, style.px_scale).map(
                    |length| {
                        let resolved =
                            length.resolve_with_size(style.font_size, basis, style.px_scale);
                        if length.unit == Unit::Percent {
                            (resolved / basis.max(1.0), false)
                        } else {
                            (resolved, true)
                        }
                    },
                ),
            };
            if let Some((x, is_length)) = tokens
                .first()
                .and_then(|token| resolve(token, containing_width))
            {
                style.background_position_x = x;
                style.background_position_x_is_length = is_length;
                if tokens.len() == 1 {
                    style.background_position_y = 0.5;
                    style.background_position_y_is_length = false;
                }
            }
            if let Some((y, is_length)) = tokens
                .get(1)
                .and_then(|token| resolve(token, containing_height))
            {
                style.background_position_y = y;
                style.background_position_y_is_length = is_length;
            }
        }
        "opacity" => {
            if let Ok(alpha) = value.trim().parse::<f32>() {
                style.opacity = alpha.clamp(0.0, 1.0);
            }
        }
        "border-top-left-radius"
        | "border-top-right-radius"
        | "border-bottom-right-radius"
        | "border-bottom-left-radius" => {
            let index = match property {
                "border-top-left-radius" => 0,
                "border-top-right-radius" => 1,
                "border-bottom-right-radius" => 2,
                _ => 3,
            };
            if let Some(length) =
                parse_length_resolved(value, style.font_size, containing_width, style.px_scale)
            {
                style.border_radius[index] = length
                    .resolve_with_size(style.font_size, containing_width, style.px_scale)
                    .max(0.0);
            }
        }
        "inset" => {
            let parsed: Vec<Option<Length>> = tokenize_lengths(value)
                .iter()
                .map(|token| {
                    parse_length_resolved(token, parent_size, containing_width, style.px_scale)
                })
                .collect();
            if let Some([top, right, bottom, left]) = expand_box_values(&parsed) {
                style.offset_top = top;
                style.offset_right = right;
                style.offset_bottom = bottom;
                style.offset_left = left;
            }
        }
        "border-radius" => {
            if let Some(radii) =
                parse_border_radius(value, style.font_size, containing_width, style.px_scale)
            {
                style.border_radius = radii;
            }
        }
        "border-collapse" => {
            style.border_collapse = if value.trim().eq_ignore_ascii_case("collapse") {
                BorderCollapse::Collapse
            } else {
                BorderCollapse::Separate
            };
        }
        "border-spacing" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.border_spacing = length.resolve_with(style.font_size, style.px_scale);
            }
        }
        "table-layout" => {
            style.table_layout = if value.trim().eq_ignore_ascii_case("fixed") {
                TableLayout::Fixed
            } else {
                TableLayout::Auto
            };
        }
        "caption-side" => {
            style.caption_side = if value.trim().eq_ignore_ascii_case("bottom") {
                CaptionSide::Bottom
            } else {
                CaptionSide::Top
            };
        }
        "empty-cells" => {
            style.empty_cells = if value.trim().eq_ignore_ascii_case("hide") {
                EmptyCells::Hide
            } else {
                EmptyCells::Show
            };
        }
        "vertical-align" => {
            style.vertical_align = parse_vertical_align(value).unwrap_or(VerticalAlign::Baseline);
        }
        "visibility" => match value.trim().to_ascii_lowercase().as_str() {
            "hidden" | "collapse" => style.visibility_hidden = true,
            "visible" => style.visibility_hidden = false,
            _ => {}
        },
        "overflow" => {
            let lower = value.trim().to_ascii_lowercase();
            style.overflow_hidden = matches!(lower.as_str(), "hidden" | "clip");
        }
        "transform" => {
            if let Some(ops) = parse_transform(value) {
                style.transform = ops;
            }
        }
        "transform-origin" => {
            if let Some(origin) = parse_transform_origin(value) {
                style.transform_origin = origin;
            }
        }
        "direction" => {
            style.rtl = value.trim().eq_ignore_ascii_case("rtl");
        }
        "font-variant" => {
            style.small_caps = value.trim().eq_ignore_ascii_case("small-caps");
        }
        _ => {}
    }
}
