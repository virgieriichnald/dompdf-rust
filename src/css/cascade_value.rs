use super::*;

pub(super) fn resolve_value(
    input: &str,
    variables: &std::collections::HashMap<String, String>,
    depth: usize,
) -> String {
    if depth > 8 {
        return input.to_string();
    }

    let mut output = String::new();
    let mut rest = input;

    while let Some(position) = rest.find("var(") {
        output.push_str(&rest[..position]);
        let after = &rest[position + 4..];
        let Some(end) = find_matching_paren(after) else {
            output.push_str(&rest[position..]);
            return output;
        };
        let arguments = &after[..end];
        let (name, fallback) = arguments
            .split_once(',')
            .map_or((arguments, None), |(name, fallback)| (name, Some(fallback)));
        let name = name.trim().trim_start_matches("--").to_ascii_lowercase();
        let replacement = variables
            .get(&name)
            .cloned()
            .or_else(|| fallback.map(|value| resolve_value(value, variables, depth + 1)))
            .unwrap_or_default();
        output.push_str(&replacement);
        rest = &after[end + 1..];
    }

    output.push_str(rest);
    output
}

pub(super) fn push_declaration(
    declarations: &mut Vec<Declaration>,
    property: &str,
    value: impl Into<String>,
) {
    declarations.push(Declaration {
        property: property.to_string(),
        value: value.into(),
        important: false,
    });
}

pub(super) fn apply_font_shorthand(
    style: &mut Style,
    value: &str,
    parent_size: f32,
) -> Option<String> {
    let tokens = split_css_tokens(value);
    let mut bold = false;
    let mut italic = false;
    let mut family_start = tokens.len();
    let mut line_height = "normal".to_string();

    for (index, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();
        if matches!(lower.as_str(), "italic" | "oblique") {
            italic = true;
            family_start = index + 1;
            continue;
        }
        if matches!(lower.as_str(), "normal" | "lighter") {
            family_start = index + 1;
            continue;
        }
        if lower == "bold"
            || lower == "bolder"
            || lower.parse::<u32>().is_ok_and(|weight| weight >= 600)
        {
            bold = true;
            family_start = index + 1;
            continue;
        }
        if lower == "small-caps" || lower.starts_with("font-stretch") {
            style.small_caps = lower == "small-caps";
            family_start = index + 1;
            continue;
        }

        let (size, explicit_line_height) = token
            .split_once('/')
            .map(|(size, line_height)| (size, Some(line_height)))
            .unwrap_or((token.as_str(), None));
        if parse_font_size(size, parent_size, style.px_scale).is_some() {
            style.font_size = parse_font_size(size, parent_size, style.px_scale)?;
            line_height = explicit_line_height
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "normal".to_string());
            family_start = index + 1;
            break;
        }
    }

    let family = tokens.get(family_start..)?.join(" ");
    style.font_family = clean_family(&family)?;
    style.bold = bold;
    style.italic = italic;
    Some(line_height)
}

pub fn apply_declarations(style: &mut Style, declarations: &[(String, String)], parent_size: f32) {
    let detailed = declarations
        .iter()
        .map(|(property, value)| Declaration {
            property: property.clone(),
            value: value.clone(),
            important: false,
        })
        .collect::<Vec<_>>();
    apply_style_declarations(style, &detailed, parent_size, parent_size, parent_size);
}

pub(super) fn apply_style_declarations(
    style: &mut Style,
    declarations: &[Declaration],
    parent_size: f32,
    containing_width: f32,
    containing_height: f32,
) {
    let mut line_height_value = None;

    for declaration in declarations {
        let (property, value) = (declaration.property.as_str(), declaration.value.as_str());
        apply_core_declaration(
            style,
            property,
            value,
            parent_size,
            containing_width,
            containing_height,
            &mut line_height_value,
        );
        apply_paint_declaration(
            style,
            property,
            value,
            parent_size,
            containing_width,
            containing_height,
        );
        apply_box_declaration(style, property, value, parent_size, containing_width);
        apply_text_declaration(style, property, value, parent_size, containing_width);
    }

    if let Some(value) = line_height_value
        && let Some(height) = parse_line_height(&value, style.font_size, style.px_scale)
    {
        style.line_height = height;
    }
}
