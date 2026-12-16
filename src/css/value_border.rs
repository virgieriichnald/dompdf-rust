use super::*;

/// A border colour token: `None` for `currentcolor`, otherwise the colour and alpha.
pub(super) fn parse_edge_color(token: &str) -> Option<(Option<[f32; 3]>, f32)> {
    if token.eq_ignore_ascii_case("currentcolor") {
        return Some((None, 1.0));
    }
    parse_color(token).map(|color| (Some(color), parse_color_alpha(token).unwrap_or(1.0)))
}

/// A border with every side off. Border properties alone do not draw a border.
pub(super) fn hidden_border() -> BorderSpec {
    BorderSpec {
        top: false,
        right: false,
        bottom: false,
        left: false,
        ..BorderSpec::default()
    }
}

/// Sets one side's style. `none` switches that side off; any other style switches it on.
pub(super) fn set_edge_style(border: &mut BorderSpec, index: usize, style: BorderStyle) {
    border.edges[index].style = Some(style);
    let enabled = style != BorderStyle::None;
    match index {
        0 => border.top = enabled,
        1 => border.right = enabled,
        2 => border.bottom = enabled,
        _ => border.left = enabled,
    }
}

/// Splits `border-top-color` and friends into a side index and the property kind.
pub(super) fn border_side_property(property: &str) -> Option<(usize, &'static str)> {
    let (side, kind) = property.strip_prefix("border-")?.split_once('-')?;
    let index = match side {
        "top" => 0,
        "right" => 1,
        "bottom" => 2,
        "left" => 3,
        _ => return None,
    };
    let kind = match kind {
        "color" => "color",
        "width" => "width",
        "style" => "style",
        _ => return None,
    };
    Some((index, kind))
}

/// Sets the colour of the sides in `sides`. `currentcolor` marks them for resolution.
pub(super) fn set_edge_colors(
    border: &mut BorderSpec,
    sides: [Option<[f32; 3]>; 4],
    alphas: [f32; 4],
) {
    for index in 0..4 {
        let edge = &mut border.edges[index];
        edge.current_color = sides[index].is_none();
        edge.color = sides[index];
        edge.alpha = sides[index].map(|_| alphas[index]);
    }
}

/// Resolves `currentcolor` borders against the element's text colour.
pub(super) fn resolve_current_color(style: &mut Style) {
    let text_color = style.color;
    if let Some(border) = style.border.as_mut() {
        for edge in border.edges.iter_mut().filter(|edge| edge.current_color) {
            edge.color = Some(text_color);
            edge.current_color = false;
        }
    }
}

pub(super) fn parse_box_shadow(
    value: &str,
    color: [f32; 3],
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Vec<BoxShadow> {
    split_comma_list(value)
        .into_iter()
        .filter_map(|part| {
            let mut lengths = Vec::new();
            let mut shadow_color = color;
            let mut alpha = 1.0;
            for token in split_css_tokens(&part) {
                if token.eq_ignore_ascii_case("inset") {
                    continue;
                }
                if let Some(length) = parse_length(&token) {
                    lengths.push(length.resolve_with_size(font_size, containing_width, scale));
                } else if let Some(parsed) = parse_color(&token) {
                    shadow_color = parsed;
                    if let Some(parsed_alpha) = parse_color_alpha(&token) {
                        alpha = parsed_alpha;
                    }
                }
            }
            if lengths.len() < 2 {
                return None;
            }
            Some(BoxShadow {
                color: shadow_color,
                alpha,
                offset_x: lengths[0],
                offset_y: lengths[1],
                blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
                spread: lengths.get(3).copied().unwrap_or(0.0),
            })
        })
        .collect()
}

pub(super) fn parse_border_radius(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<[f32; 4]> {
    let values = tokenize_lengths(input)
        .iter()
        .map(|token| {
            parse_length_resolved(token, font_size, containing_width, scale).map(|length| {
                length
                    .resolve_with_size(font_size, containing_width, scale)
                    .max(0.0)
            })
        })
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
}

pub(super) fn parse_border_style(input: &str) -> Option<BorderStyle> {
    match input.trim().to_ascii_lowercase().as_str() {
        "none" | "hidden" => Some(BorderStyle::None),
        "dotted" => Some(BorderStyle::Dotted),
        "dashed" => Some(BorderStyle::Dashed),
        "double" => Some(BorderStyle::Double),
        "solid" => Some(BorderStyle::Solid),
        _ => None,
    }
}

pub(super) fn parse_border(
    input: &str,
    sides: [bool; 4],
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<BorderSpec> {
    let mut width = None;
    let mut color = parse_color(input.trim());
    let mut alpha = parse_color_alpha(input.trim()).unwrap_or(1.0);
    let mut style = None;

    for token in input.split_whitespace() {
        if width.is_none()
            && let Some(length) = parse_length(token)
        {
            width = Some(length.resolve_with_size(font_size, containing_width, scale));
            continue;
        }
        if color.is_none()
            && let Some(parsed) = parse_color(token)
        {
            color = Some(parsed);
            alpha = parse_color_alpha(token).unwrap_or(1.0);
            continue;
        }
        if let Some(parsed) = parse_border_style(token) {
            style = Some(parsed);
        }
    }

    let current = input
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("currentcolor"));
    let mut edges = [BorderEdge::default(); 4];
    if current {
        for (edge, enabled) in edges.iter_mut().zip(sides) {
            edge.current_color = enabled;
        }
    }
    Some(BorderSpec {
        width: width.unwrap_or(1.0),
        color: color.unwrap_or([0.0, 0.0, 0.0]),
        alpha,
        style: style.unwrap_or(BorderStyle::Solid),
        top: sides[0],
        right: sides[1],
        bottom: sides[2],
        left: sides[3],
        edges,
    })
}

pub(super) fn parse_outline(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<OutlineSpec> {
    let border = parse_border(input, [true; 4], font_size, containing_width, scale)?;
    Some(OutlineSpec {
        width: border.width,
        color: border.color,
        alpha: border.alpha,
        style: border.style,
        offset: 0.0,
    })
}

/// A `border-width` token in pixels-or-points, resolved against the element's font.
pub(super) fn border_width_value(token: &str, style: &Style, containing_width: f32) -> Option<f32> {
    parse_length(token)
        .map(|length| length.resolve_with_size(style.font_size, containing_width, style.px_scale))
}
