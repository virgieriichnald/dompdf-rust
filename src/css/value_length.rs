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

pub(super) fn eval_length_expression(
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

pub(super) fn unit_to_points(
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
