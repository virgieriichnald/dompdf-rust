use super::*;
use scraper::ElementRef;

type CascadedDeclaration = (bool, u32, u32, usize, Declaration);

pub fn style_for(element: &ElementRef, parent: &Style, rules: &[Rule]) -> Style {
    let tag = element.value().name();
    let mut style = style_for_tag(tag, parent);
    let mut declarations = collect_matching_declarations(element, rules, PseudoElement::None);

    if let Some(inline) = element.attr("style") {
        for declaration in parse_declarations_detailed(inline) {
            declarations.push((declaration.important, 2u32, 0, 0, declaration));
        }
    }

    for attribute in presentational_declarations(element) {
        declarations.push((false, 1u32, 0, 0, attribute));
    }

    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

pub fn pseudo_style_for(
    element: &ElementRef,
    parent: &Style,
    rules: &[Rule],
    pseudo: PseudoElement,
) -> Style {
    let mut style = Style::inherited(parent);
    let declarations = collect_matching_declarations(element, rules, pseudo);
    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

fn collect_matching_declarations(
    element: &ElementRef,
    rules: &[Rule],
    pseudo: PseudoElement,
) -> Vec<CascadedDeclaration> {
    let mut declarations = Vec::new();
    let tag = element.value().name();
    for rule in rules
        .iter()
        .filter(|rule| rule.pseudo == pseudo)
        .filter(|rule| {
            rule.subject_tag
                .as_deref()
                .is_none_or(|subject| subject.eq_ignore_ascii_case(tag))
        })
        .filter(|rule| {
            rule.selectors
                .iter()
                .any(|selector| selector.matches(element))
        })
    {
        for declaration in &rule.declarations {
            declarations.push((
                declaration.important,
                rule.origin,
                rule.specificity,
                rule.order,
                declaration.clone(),
            ));
        }
    }
    declarations
}

fn apply_cascaded(style: &mut Style, parent: &Style, mut declarations: Vec<CascadedDeclaration>) {
    declarations.sort_by_key(|(important, origin, specificity, order, _)| {
        (*important, *origin, *specificity, *order)
    });

    let values = declarations
        .into_iter()
        .map(|(_, _, _, _, declaration)| declaration)
        .collect::<Vec<_>>();

    let mut variables = parent.variables.clone();
    for declaration in &values {
        if let Some(name) = declaration.property.strip_prefix("--") {
            let name = name.trim().to_ascii_lowercase();
            let value = resolve_value(&declaration.value, &variables, 0);
            variables.insert(name, value);
        }
    }

    let resolved = values
        .into_iter()
        .map(|mut declaration| {
            declaration.value = resolve_value(&declaration.value, &variables, 0);
            declaration
        })
        .collect::<Vec<_>>();
    style.variables = variables;
    apply_style_declarations(
        style,
        &resolved,
        parent.font_size,
        parent.containing_width,
        parent.containing_height,
    );
    // `vertical-align: inherit` (dompdf's UA sheet sets it on td/th, middle on tr).
    if resolved
        .iter()
        .rev()
        .find(|declaration| declaration.property == "vertical-align")
        .is_some_and(|declaration| declaration.value.trim().eq_ignore_ascii_case("inherit"))
    {
        style.vertical_align = parent.vertical_align;
        style.baseline_shift = parent.baseline_shift;
    }
}

fn resolve_value(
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

/// Gives a bare number from an HTML size attribute the `px` unit. Other values,
/// such as `50%` or `2em`, are returned unchanged.
fn html_pixel_value(value: &str) -> String {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        format!("{trimmed}px")
    } else {
        trimmed.to_string()
    }
}

fn find_matching_paren(input: &str) -> Option<usize> {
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

fn presentational_declarations(element: &ElementRef) -> Vec<Declaration> {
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

fn push_declaration(declarations: &mut Vec<Declaration>, property: &str, value: impl Into<String>) {
    declarations.push(Declaration {
        property: property.to_string(),
        value: value.into(),
        important: false,
    });
}

fn apply_font_shorthand(style: &mut Style, value: &str, parent_size: f32) -> Option<String> {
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

fn html_font_size(value: &str) -> Option<&'static str> {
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

fn css_list_style_type(value: &str) -> Option<ListStyle> {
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

fn list_style_name(style: ListStyle) -> &'static str {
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

fn align_name(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "justify",
    }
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

fn apply_style_declarations(
    style: &mut Style,
    declarations: &[Declaration],
    parent_size: f32,
    containing_width: f32,
    containing_height: f32,
) {
    let mut line_height_value = None;

    for declaration in declarations {
        let (property, value) = (declaration.property.as_str(), declaration.value.as_str());
        match property {
            "color" => {
                if let Some(color) = parse_color(value) {
                    style.color = color;
                    style.color_alpha = parse_color_alpha(value).unwrap_or(1.0);
                }
            }
            "font" => {
                if let Some(height) = apply_font_shorthand(style, value, parent_size) {
                    line_height_value = Some(height);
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
            "line-height" => line_height_value = Some(value.to_string()),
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
                style.vertical_align =
                    parse_vertical_align(value).unwrap_or(VerticalAlign::Baseline);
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
                if let Some([top, right, bottom, left]) = parse_box_shorthand_resolved(
                    value,
                    parent_size,
                    containing_width,
                    style.px_scale,
                ) {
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
                    if value.split_whitespace().any(|token| token.eq_ignore_ascii_case("currentcolor")) {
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
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
                let sides = match property {
                    "border-top" => [true, false, false, false],
                    "border-right" => [false, true, false, false],
                    "border-bottom" => [false, false, true, false],
                    "border-left" => [false, false, false, true],
                    _ => [true, true, true, true],
                };

                let lower = value.to_ascii_lowercase();
                if lower.contains("none") || lower.contains("hidden") || value.trim() == "0" {
                    if let Some(existing) = style.border.as_mut() {
                        for (side, enabled) in sides.iter().enumerate() {
                            if *enabled {
                                match side {
                                    0 => existing.top = false,
                                    1 => existing.right = false,
                                    2 => existing.bottom = false,
                                    3 => existing.left = false,
                                    _ => {}
                                }
                            }
                        }
                    }
                } else if let Some(spec) = parse_border(
                    value,
                    sides,
                    style.font_size,
                    containing_width,
                    style.px_scale,
                ) {
                    style.border = Some(spec);
                }
            }
            "text-align" => {
                if let Some(align) = parse_align(value) {
                    style.text_align = align;
                }
            }
            "box-sizing" => {
                style.box_sizing = if value.trim().eq_ignore_ascii_case("border-box") {
                    BoxSizing::BorderBox
                } else {
                    BoxSizing::ContentBox
                };
            }
            "list-style" => {
                let lower = value.to_ascii_lowercase();
                if lower.contains("inside") {
                    style.list_style_position = ListStylePosition::Inside;
                } else if lower.contains("outside") {
                    style.list_style_position = ListStylePosition::Outside;
                }
                if let Some(url) = extract_url(value) {
                    style.list_style_image = Some(url);
                } else if lower.split_whitespace().any(|token| token == "none") {
                    style.list_style_image = None;
                }
                for token in split_css_tokens(value) {
                    if let Some(list_style) = css_list_style_type(&token) {
                        style.list_style = list_style;
                    }
                }
            }
            "list-style-position" => {
                style.list_style_position = if value.trim().eq_ignore_ascii_case("inside") {
                    ListStylePosition::Inside
                } else {
                    ListStylePosition::Outside
                };
            }
            "list-style-image" => {
                style.list_style_image = if value.trim().eq_ignore_ascii_case("none") {
                    None
                } else {
                    extract_url(value)
                };
            }
            "list-style-type" => {
                let raw = value.trim();
                style.list_style = css_list_style_type(raw).unwrap_or_else(|| {
                    ListStyle::Custom(raw.trim_matches(['"', '\'']).to_string())
                });
            }
            "text-indent" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.text_indent = length;
                }
            }
            "letter-spacing" => {
                if matches!(value.trim().to_ascii_lowercase().as_str(), "normal") {
                    style.letter_spacing = Length::default();
                } else if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.letter_spacing = length;
                }
            }
            "word-spacing" => {
                if matches!(value.trim().to_ascii_lowercase().as_str(), "normal") {
                    style.word_spacing = Length::default();
                } else if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.word_spacing = length;
                }
            }
            "text-transform" => {
                style.text_transform = match value.trim().to_ascii_lowercase().as_str() {
                    "uppercase" => TextTransform::Uppercase,
                    "lowercase" => TextTransform::Lowercase,
                    "capitalize" => TextTransform::Capitalize,
                    _ => TextTransform::None,
                };
            }
            "overflow-wrap" | "word-wrap" => {
                style.word_break = match value.trim().to_ascii_lowercase().as_str() {
                    "break-word" => WordBreak::BreakWord,
                    "anywhere" => WordBreak::Anywhere,
                    _ => WordBreak::Normal,
                };
            }
            "word-break" => {
                style.word_break = match value.trim().to_ascii_lowercase().as_str() {
                    "break-all" => WordBreak::BreakAll,
                    "keep-all" => WordBreak::KeepAll,
                    _ => WordBreak::Normal,
                };
            }
            "white-space" => {
                style.white_space = match value.trim().to_ascii_lowercase().as_str() {
                    "pre" => WhiteSpace::Pre,
                    "pre-wrap" | "break-spaces" => WhiteSpace::PreWrap,
                    "pre-line" => WhiteSpace::PreLine,
                    "nowrap" => WhiteSpace::Nowrap,
                    _ => WhiteSpace::Normal,
                };
            }
            "display" => {
                style.display = match value.trim().to_ascii_lowercase().as_str() {
                    "none" => Display::None,
                    "block" => Display::Block,
                    "inline-block" => Display::InlineBlock,
                    "table" => Display::Table,
                    "table-row" => Display::TableRow,
                    "table-cell" => Display::TableCell,
                    "table-header-group" => Display::TableHeaderGroup,
                    "list-item" => Display::ListItem,
                    _ => Display::Inline,
                };
            }
            _ => {}
        }
    }

    if let Some(value) = line_height_value
        && let Some(height) = parse_line_height(&value, style.font_size, style.px_scale)
    {
        style.line_height = height;
    }
}
