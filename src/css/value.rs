use super::*;

/// Expands 1 to 4 CSS box values to top, right, bottom, left.
pub(super) fn expand_box_values<T: Copy>(values: &[T]) -> Option<[T; 4]> {
    Some(match values {
        [a] => [*a; 4],
        [a, b] => [*a, *b, *a, *b],
        [a, b, c] => [*a, *b, *c, *b],
        [a, b, c, d] => [*a, *b, *c, *d],
        _ => return None,
    })
}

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
pub(super) fn set_edge_colors(border: &mut BorderSpec, sides: [Option<[f32; 3]>; 4], alphas: [f32; 4]) {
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

pub(super) fn parse_box_shorthand(input: &str) -> Option<[Length; 4]> {
    let values = input
        .split_whitespace()
        .map(parse_length)
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
}

pub(super) fn parse_font_size(input: &str, parent_size: f32, scale: f32) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    if text.starts_with("calc(") && text.ends_with(')') {
        return eval_length_expression(&text[5..text.len() - 1], parent_size, parent_size, scale)
            .map(|value| value.max(0.0));
    }
    let scale = match text.as_str() {
        "xx-small" => 0.6,
        "x-small" => 0.75,
        "small" => 0.89,
        "medium" => 1.0,
        "large" => 1.2,
        "x-large" => 1.5,
        "xx-large" => 2.0,
        "xxx-large" => 3.0,
        "smaller" => 1.0 / 1.2,
        "larger" => 1.2,
        "inherit" => return None,
        _ => {
            let length = parse_length(&text)?;
            return Some(length.resolve_font(parent_size, scale).max(0.0));
        }
    };

    Some(parent_size * scale)
}

pub(super) fn parse_line_height(input: &str, font_size: f32, scale: f32) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    if text.starts_with("calc(") && text.ends_with(')') {
        let height = eval_length_expression(&text[5..text.len() - 1], font_size, font_size, scale)?
            / font_size;
        return (height.is_finite() && height > 0.0).then_some(height);
    }
    if text == "normal" {
        return Some(1.2);
    }
    if let Ok(factor) = text.parse::<f32>() {
        return (factor > 0.0).then_some(factor);
    }

    let length = parse_length(&text)?;
    let height = length.resolve_font(font_size, scale) / font_size;
    (height.is_finite() && height > 0.0).then_some(height)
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

fn parse_angle(input: &str) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    let (number, factor) = if let Some(value) = text.strip_suffix("deg") {
        (value, std::f32::consts::PI / 180.0)
    } else if let Some(value) = text.strip_suffix("grad") {
        (value, std::f32::consts::PI / 200.0)
    } else if let Some(value) = text.strip_suffix("turn") {
        (value, std::f32::consts::TAU)
    } else if let Some(value) = text.strip_suffix("rad") {
        (value, 1.0)
    } else {
        // Unitless angles are not valid CSS except zero; treat them as degrees.
        (text.as_str(), std::f32::consts::PI / 180.0)
    };
    number.trim().parse::<f32>().ok().map(|value| value * factor)
}

fn parse_transform_function(name: &str, args: &[&str]) -> Option<TransformOp> {
    let number = |index: usize| args.get(index)?.parse::<f32>().ok();
    let zero = Length {
        value: 0.0,
        unit: Unit::Pt,
    };
    match name {
        "matrix" if args.len() == 6 => {
            let mut matrix = [0.0; 6];
            for (index, slot) in matrix.iter_mut().enumerate() {
                *slot = number(index)?;
            }
            Some(TransformOp::Matrix(matrix))
        }
        "translate" => {
            let x = parse_length(args.first()?)?;
            let y = match args.get(1) {
                Some(value) => parse_length(value)?,
                None => zero,
            };
            Some(TransformOp::Translate(x, y))
        }
        "translatex" => Some(TransformOp::Translate(
            parse_length(args.first()?)?,
            zero,
        )),
        "translatey" => Some(TransformOp::Translate(
            zero,
            parse_length(args.first()?)?,
        )),
        "scale" => {
            let x = number(0)?;
            let y = if args.len() > 1 { number(1)? } else { x };
            Some(TransformOp::Scale(x, y))
        }
        "scalex" => Some(TransformOp::Scale(number(0)?, 1.0)),
        "scaley" => Some(TransformOp::Scale(1.0, number(0)?)),
        "rotate" => Some(TransformOp::Rotate(parse_angle(args.first()?)?)),
        "skew" => {
            let x = parse_angle(args.first()?)?;
            let y = match args.get(1) {
                Some(value) => parse_angle(value)?,
                None => 0.0,
            };
            Some(TransformOp::Skew(x, y))
        }
        "skewx" => Some(TransformOp::Skew(parse_angle(args.first()?)?, 0.0)),
        "skewy" => Some(TransformOp::Skew(0.0, parse_angle(args.first()?)?)),
        _ => None,
    }
}

/// Parses a `transform` value such as `rotate(45deg) translate(10px, 0)`.
/// Returns `None` when the value is not a valid transform list.
pub(super) fn parse_transform(input: &str) -> Option<Vec<TransformOp>> {
    let mut rest = input.trim();
    if rest.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut ops = Vec::new();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest[open..].find(')')? + open;
        let name = rest[..open].trim().to_ascii_lowercase();
        let args = rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>();
        ops.push(parse_transform_function(&name, &args)?);
        rest = rest[close + 1..].trim_start();
    }
    Some(ops)
}

fn origin_component(token: &str, vertical: bool) -> Option<Length> {
    let percent = |value: f32| Length {
        value,
        unit: Unit::Percent,
    };
    Some(match token {
        "left" if !vertical => percent(0.0),
        "right" if !vertical => percent(100.0),
        "top" if vertical => percent(0.0),
        "bottom" if vertical => percent(100.0),
        "center" => percent(50.0),
        _ => parse_length(token)?,
    })
}

/// Parses `transform-origin`, returning the x and y components.
pub(super) fn parse_transform_origin(input: &str) -> Option<[Length; 2]> {
    let lower = input.trim().to_ascii_lowercase();
    let tokens = lower.split_whitespace().collect::<Vec<_>>();
    let (first, second) = match tokens.as_slice() {
        [single] => {
            if matches!(*single, "top" | "bottom") {
                ("center", *single)
            } else {
                (*single, "center")
            }
        }
        [a, b] => {
            // `top left` is valid CSS too: put the vertical keyword second.
            if matches!(*a, "top" | "bottom") || matches!(*b, "left" | "right") {
                (*b, *a)
            } else {
                (*a, *b)
            }
        }
        _ => return None,
    };
    Some([
        origin_component(first, false)?,
        origin_component(second, true)?,
    ])
}

pub fn parse_length(input: &str) -> Option<Length> {
    let text = input.trim().to_ascii_lowercase();
    let (value, unit) = if let Some(value) = text.strip_suffix("px") {
        (value, Unit::Px)
    } else if let Some(value) = text.strip_suffix("pt") {
        (value, Unit::Pt)
    } else if let Some(value) = text.strip_suffix("em") {
        (value, Unit::Em)
    } else if let Some(value) = text.strip_suffix("in") {
        (value, Unit::In)
    } else if let Some(value) = text.strip_suffix("cm") {
        (value, Unit::Cm)
    } else if let Some(value) = text.strip_suffix("mm") {
        (value, Unit::Mm)
    } else if let Some(value) = text.strip_suffix('%') {
        (value, Unit::Percent)
    } else {
        (text.as_str(), Unit::Pt)
    };

    value
        .trim()
        .parse::<f32>()
        .ok()
        .map(|value| Length { value, unit })
}

pub(super) fn parse_length_resolved(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<Length> {
    let text = input.trim();
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("calc(") && lower.ends_with(')') {
        let expression = text.get(5..text.len() - 1)?;
        return eval_length_expression(expression, font_size, containing_width, scale).map(
            |value| Length {
                value,
                unit: Unit::Pt,
            },
        );
    }
    parse_length(text)
}

pub(super) fn parse_box_shorthand_resolved(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<[Length; 4]> {
    let values = tokenize_lengths(input)
        .iter()
        .map(|token| parse_length_resolved(token, font_size, containing_width, scale))
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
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

pub(super) fn parse_background_box(input: &str) -> Option<BackgroundBox> {
    match input.trim().to_ascii_lowercase().as_str() {
        "border-box" => Some(BackgroundBox::BorderBox),
        "padding-box" => Some(BackgroundBox::PaddingBox),
        "content-box" => Some(BackgroundBox::ContentBox),
        _ => None,
    }
}

pub(super) fn parse_background_attachment(input: &str) -> Option<BackgroundAttachment> {
    match input.trim().to_ascii_lowercase().as_str() {
        "fixed" => Some(BackgroundAttachment::Fixed),
        "local" => Some(BackgroundAttachment::Local),
        "scroll" => Some(BackgroundAttachment::Scroll),
        _ => None,
    }
}

pub(super) fn parse_background_repeat(input: &str) -> BackgroundRepeat {
    match input.trim().to_ascii_lowercase().replace(' ', "-").as_str() {
        "no-repeat" => BackgroundRepeat::NoRepeat,
        "repeat-x" => BackgroundRepeat::RepeatX,
        "repeat-y" => BackgroundRepeat::RepeatY,
        _ => BackgroundRepeat::Repeat,
    }
}

pub(super) fn parse_background_size(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<BackgroundSize> {
    let lower = input.trim().to_ascii_lowercase();
    if lower == "auto" {
        return Some(BackgroundSize::Auto);
    }
    if lower == "cover" {
        return Some(BackgroundSize::Cover);
    }
    if lower == "contain" {
        return Some(BackgroundSize::Contain);
    }

    let tokens: Vec<_> = input.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let parse_dimension = |token: &str| {
        if token.eq_ignore_ascii_case("auto") {
            return Some(None);
        }
        parse_length_resolved(token, font_size, containing_width, scale)
            .map(|length| {
                length
                    .resolve_with_size(font_size, containing_width, scale)
                    .max(0.0)
            })
            .map(Some)
    };
    let width = parse_dimension(tokens[0])?;
    let height = if let Some(token) = tokens.get(1) {
        parse_dimension(token)?
    } else {
        None
    };
    Some(BackgroundSize::Dimensions(width, height))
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

pub(super) fn tokenize_lengths(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in input.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ch if ch.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn eval_length_expression(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<f32> {
    let mut parser = CalcParser {
        input: input.chars().peekable(),
        font_size,
        containing_width,
        scale,
    };
    let value = parser.expression()?;
    parser.skip_whitespace();
    if parser.input.peek().is_some() {
        return None;
    }
    value.is_finite().then_some(value)
}

struct CalcParser<'a> {
    input: std::iter::Peekable<std::str::Chars<'a>>,
    font_size: f32,
    containing_width: f32,
    scale: f32,
}

impl CalcParser<'_> {
    fn skip_whitespace(&mut self) {
        while self.input.peek().is_some_and(|ch| ch.is_whitespace()) {
            self.input.next();
        }
    }

    fn expression(&mut self) -> Option<f32> {
        let mut value = self.term()?;
        loop {
            self.skip_whitespace();
            match self.input.peek() {
                Some('+') => {
                    self.input.next();
                    value += self.term()?;
                }
                Some('-') => {
                    self.input.next();
                    value -= self.term()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn term(&mut self) -> Option<f32> {
        let mut value = self.factor()?;
        loop {
            self.skip_whitespace();
            match self.input.peek() {
                Some('*') => {
                    self.input.next();
                    value *= self.factor()?;
                }
                Some('/') => {
                    self.input.next();
                    let divisor = self.factor()?;
                    if divisor == 0.0 {
                        return None;
                    }
                    value /= divisor;
                }
                _ => return Some(value),
            }
        }
    }

    fn factor(&mut self) -> Option<f32> {
        self.skip_whitespace();
        match self.input.peek()? {
            '+' => {
                self.input.next();
                self.factor()
            }
            '-' => {
                self.input.next();
                Some(-self.factor()?)
            }
            '(' => {
                self.input.next();
                let value = self.expression()?;
                self.skip_whitespace();
                if self.input.next() == Some(')') {
                    Some(value)
                } else {
                    None
                }
            }
            _ => self.number_with_unit(),
        }
    }

    fn number_with_unit(&mut self) -> Option<f32> {
        let mut number = String::new();
        while self
            .input
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || *ch == '.')
        {
            number.push(self.input.next()?);
        }
        let value = number.parse::<f32>().ok()?;

        let mut unit = String::new();
        while self
            .input
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || *ch == '%')
        {
            unit.push(self.input.next()?);
        }

        Some(unit_to_points(
            value,
            &unit,
            self.font_size,
            self.containing_width,
            self.scale,
        ))
    }
}

fn unit_to_points(
    value: f32,
    unit: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> f32 {
    match unit.to_ascii_lowercase().as_str() {
        "px" => value * scale,
        "pt" => value,
        "in" => value * 72.0,
        "cm" => value * 72.0 / 2.54,
        "mm" => value * 72.0 / 25.4,
        "pc" => value * 12.0,
        "em" | "rem" => value * font_size,
        "%" => value * containing_width / 100.0,
        _ => value,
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

    let current = input.split_whitespace().any(|token| token.eq_ignore_ascii_case("currentcolor"));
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

pub(super) fn parse_align(input: &str) -> Option<TextAlign> {
    match input.trim().to_ascii_lowercase().as_str() {
        "left" => Some(TextAlign::Left),
        "center" => Some(TextAlign::Center),
        "right" => Some(TextAlign::Right),
        "justify" => Some(TextAlign::Justify),
        _ => None,
    }
}

/// A `border-width` token in pixels-or-points, resolved against the element's font.
pub(super) fn border_width_value(token: &str, style: &Style, containing_width: f32) -> Option<f32> {
    parse_length(token).map(|length| {
        length.resolve_with_size(style.font_size, containing_width, style.px_scale)
    })
}
