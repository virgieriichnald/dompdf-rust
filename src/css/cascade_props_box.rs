use super::*;

pub(super) fn apply_box_declaration(
    style: &mut Style,
    property: &str,
    value: &str,
    parent_size: f32,
    containing_width: f32,
) {
    match property {
        "background" => {
            if parse_color(value).is_none() {
                for token in value.split_whitespace() {
                    if let Some(color) = parse_color(token) {
                        style.background = Some(color);
                        break;
                    }
                }
            } else {
                style.background = parse_color(value);
            }
            if style.background.is_some() {
                style.background_alpha = parse_color_alpha(value).unwrap_or(1.0);
            }
            style.background_image = extract_url(value);
            let mut boxes = Vec::new();
            for token in value.split_whitespace() {
                if let Some(background_box) = parse_background_box(token) {
                    boxes.push(background_box);
                } else if let Some(attachment) = parse_background_attachment(token) {
                    style.background_attachment = attachment;
                } else {
                    match token.to_ascii_lowercase().as_str() {
                        "repeat" | "repeat-x" | "repeat-y" | "no-repeat" => {
                            style.background_repeat = parse_background_repeat(token);
                        }
                        _ => {}
                    }
                }
            }
            match boxes.as_slice() {
                [background_box] => {
                    style.background_origin = *background_box;
                    style.background_clip = *background_box;
                }
                [origin, clip] => {
                    style.background_origin = *origin;
                    style.background_clip = *clip;
                }
                _ => {}
            }
            if value.contains("cover") {
                style.background_size = BackgroundSize::Cover;
            } else if value.contains("contain") {
                style.background_size = BackgroundSize::Contain;
            }
        }
        "padding" => {
            if let Some([top, right, bottom, left]) =
                parse_box_shorthand_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.padding_top = top;
                style.padding_right = right;
                style.padding_bottom = bottom;
                style.padding_left = left;
            }
        }
        "padding-top" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.padding_top = length;
            }
        }
        "padding-right" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.padding_right = length;
            }
        }
        "padding-bottom" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.padding_bottom = length;
            }
        }
        "padding-left" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                style.padding_left = length;
            }
        }
        "border-color" => {
            let tokens: Vec<&str> = value.split_whitespace().collect();
            if let Some(colors) = tokens
                .iter()
                .map(|token| parse_edge_color(token))
                .collect::<Option<Vec<_>>>()
                && let Some(sides) = expand_box_values(&colors)
            {
                let border = style.border.get_or_insert_with(BorderSpec::default);
                if let [(Some(color), alpha)] = colors.as_slice() {
                    border.color = *color;
                    border.alpha = *alpha;
                }
                set_edge_colors(
                    border,
                    sides.map(|(color, _)| color),
                    sides.map(|(_, alpha)| alpha),
                );
            }
        }
        "border-width" => {
            let widths: Option<Vec<f32>> = value
                .split_whitespace()
                .map(|token| border_width_value(token, style, containing_width))
                .collect();
            if let Some(sides) = widths.as_deref().and_then(expand_box_values) {
                let border = style.border.get_or_insert_with(hidden_border);
                if let [width] = widths.as_deref().unwrap_or_default() {
                    border.width = *width;
                }
                for (edge, width) in border.edges.iter_mut().zip(sides) {
                    edge.width = Some(width);
                }
            }
        }
        "outline" => {
            let lower = value.to_ascii_lowercase();
            if lower.contains("none") || lower.contains("hidden") {
                style.outline = None;
            } else if let Some(mut parsed) =
                parse_outline(value, style.font_size, containing_width, style.px_scale)
            {
                if value
                    .split_whitespace()
                    .any(|token| token.eq_ignore_ascii_case("currentcolor"))
                {
                    parsed.color = style.color;
                }
                style.outline = Some(parsed);
            }
        }
        "outline-width" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                outline.width = length.resolve_with_size(
                    style.font_size,
                    style.containing_width,
                    style.px_scale,
                );
            }
        }
        "outline-style" => {
            if let Some(parsed) = parse_border_style(value) {
                if parsed == BorderStyle::None {
                    style.outline = None;
                } else {
                    style.outline.get_or_insert_with(OutlineSpec::default).style = parsed;
                }
            }
        }
        "outline-color" => {
            if let Some(color) = parse_color(value) {
                let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                outline.color = color;
                outline.alpha = parse_color_alpha(value).unwrap_or(1.0);
            }
        }
        "outline-offset" => {
            if let Some(length) =
                parse_length_resolved(value, parent_size, containing_width, style.px_scale)
            {
                let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                outline.offset = length.resolve_with_size(
                    style.font_size,
                    style.containing_width,
                    style.px_scale,
                );
            }
        }
        "border-style" => {
            let styles: Option<Vec<BorderStyle>> =
                value.split_whitespace().map(parse_border_style).collect();
            if let Some(styles) = styles
                && let Some(sides) = expand_box_values(&styles)
            {
                let border = style.border.get_or_insert_with(hidden_border);
                if let [single] = styles.as_slice() {
                    border.style = *single;
                }
                for (index, side) in sides.iter().enumerate() {
                    set_edge_style(border, index, *side);
                }
            }
        }
        _ if border_side_property(property).is_some() => {
            if let Some((index, kind)) = border_side_property(property) {
                let width = border_width_value(value, style, containing_width);
                let border = style.border.get_or_insert_with(hidden_border);
                match kind {
                    "color" => {
                        if let Some((color, alpha)) = parse_edge_color(value) {
                            let edge = &mut border.edges[index];
                            edge.color = color;
                            edge.alpha = color.map(|_| alpha);
                            edge.current_color = color.is_none();
                        }
                    }
                    "width" => {
                        if let Some(width) = width {
                            border.edges[index].width = Some(width);
                        }
                    }
                    _ => {
                        if let Some(parsed) = parse_border_style(value) {
                            set_edge_style(border, index, parsed);
                        }
                    }
                }
            }
        }
        "box-shadow" => {
            style.box_shadow = parse_box_shadow(
                value,
                style.color,
                style.font_size,
                containing_width,
                style.px_scale,
            );
        }
        "text-shadow" => {
            style.text_shadow = parse_box_shadow(
                value,
                style.color,
                style.font_size,
                containing_width,
                style.px_scale,
            )
            .into_iter()
            .map(|shadow| BoxShadow {
                spread: 0.0,
                ..shadow
            })
            .collect();
        }
        _ => {}
    }
}
