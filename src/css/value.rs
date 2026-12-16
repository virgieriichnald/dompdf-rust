use super::*;

pub(super) fn clean_family(value: &str) -> Option<String> {
    let first = value.split(',').next()?.trim();
    let unquoted = first.trim_matches(['"', '\'']);

    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

pub(super) fn parse_counters(value: &str, default: i32) -> Vec<(String, i32)> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    let tokens: Vec<_> = value
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .collect();
    let mut counters = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let name = tokens[index].trim_matches(['"', '\'']);
        if name.is_empty() {
            index += 1;
            continue;
        }
        let mut amount = default;
        if let Some(next) = tokens.get(index + 1)
            && let Ok(parsed) = next.parse::<i32>()
        {
            amount = parsed;
            index += 2;
        } else {
            index += 1;
        }
        counters.push((name.to_string(), amount));
    }
    counters
}

pub(super) fn extract_url(value: &str) -> Option<String> {
    let start = value.find("url(")? + 4;
    let end = value[start..].find(')')? + start;
    let raw = value[start..end].trim();
    let unquoted = raw
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            raw.strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(raw);

    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

pub(super) fn style_for_tag(tag: &str, parent: &Style) -> Style {
    let mut style = Style::inherited(parent);

    match tag {
        "html" | "body" | "div" | "section" | "article" | "header" | "footer" | "main"
        | "tbody" | "tfoot" => {
            style.display = Display::Block;
        }
        "table" => {
            style.display = Display::Table;
        }
        "thead" => {
            style.display = Display::TableHeaderGroup;
        }
        "tr" => {
            style.display = Display::TableRow;
        }
        "td" | "th" => {
            style.display = Display::TableCell;
        }
        "li" => {
            style.display = Display::ListItem;
        }
        "ul" => {
            style.display = Display::Block;
            style.list_style = ListStyle::Disc;
        }
        "ol" => {
            style.display = Display::Block;
            style.list_style = ListStyle::Decimal;
        }
        "p" => {
            style.display = Display::Block;
            style.margin_top = Length {
                value: 1.0,
                unit: Unit::Em,
            };
            style.margin_bottom = Length {
                value: 1.0,
                unit: Unit::Em,
            };
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = tag.as_bytes()[1] - b'0';
            let scale = match level {
                1 => 2.0,
                2 => 1.5,
                3 => 1.17,
                4 => 1.0,
                5 => 0.83,
                _ => 0.67,
            };
            style.display = Display::Block;
            style.font_size = parent.font_size * scale;
            style.bold = true;
            style.margin_top = Length {
                value: 0.67,
                unit: Unit::Em,
            };
            style.margin_bottom = Length {
                value: 0.67,
                unit: Unit::Em,
            };
        }
        "b" | "strong" => style.bold = true,
        "i" | "em" => style.italic = true,
        _ => {}
    }

    style
}

/// Converts `vertical-align` into a baseline shift in points. The ratios follow
/// the usual font-metric approximations (subscript ~0.2em down, superscript
/// ~0.33em up) since the fonts' own OS/2 offsets are not consulted here.
pub(super) fn resolve_baseline_shift(style: &mut Style, parent_size: f32) {
    style.baseline_shift = match style.vertical_align {
        VerticalAlign::Sub => -0.2 * parent_size,
        VerticalAlign::Super => 0.33 * parent_size,
        VerticalAlign::TextTop => 0.8 * (parent_size - style.font_size),
        VerticalAlign::TextBottom => -0.2 * (parent_size - style.font_size),
        VerticalAlign::Shift(length) => length.resolve_with_size(
            style.font_size,
            style.font_size * style.line_height,
            style.px_scale,
        ),
        _ => 0.0,
    };
}

pub(super) fn parse_vertical_align(value: &str) -> Option<VerticalAlign> {
    let lower = value.trim().to_ascii_lowercase();
    Some(match lower.as_str() {
        "baseline" => VerticalAlign::Baseline,
        "top" => VerticalAlign::Top,
        "middle" => VerticalAlign::Middle,
        "bottom" => VerticalAlign::Bottom,
        "sub" => VerticalAlign::Sub,
        "super" => VerticalAlign::Super,
        "text-top" => VerticalAlign::TextTop,
        "text-bottom" => VerticalAlign::TextBottom,
        _ => VerticalAlign::Shift(parse_length(&lower)?),
    })
}

pub(super) fn parse_page_break(input: &str) -> Option<PageBreak> {
    match input.trim().to_ascii_lowercase().as_str() {
        "always" | "page" | "left" | "right" => Some(PageBreak::Always),
        "avoid" | "avoid-page" => Some(PageBreak::Avoid),
        "auto" => Some(PageBreak::Auto),
        _ => None,
    }
}

pub(super) fn parse_break_inside(input: &str) -> Option<BreakInside> {
    match input.trim().to_ascii_lowercase().as_str() {
        "avoid" | "avoid-page" => Some(BreakInside::Avoid),
        "auto" | "page" => Some(BreakInside::Auto),
        _ => None,
    }
}

pub(super) fn parse_positive_u32(input: &str) -> Option<u32> {
    input.trim().parse::<u32>().ok().filter(|value| *value > 0)
}

pub(super) fn parse_align(input: &str) -> Option<TextAlign> {
    match input.trim().to_ascii_lowercase().as_str() {
        "left" => Some(TextAlign::Left),
        "center" => Some(TextAlign::Center),
        "right" => Some(TextAlign::Right),
        "justify" => Some(TextAlign::Justify),
        _ => None,
    }
}
