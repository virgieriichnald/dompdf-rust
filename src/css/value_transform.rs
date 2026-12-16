use super::*;

pub(super) fn parse_angle(input: &str) -> Option<f32> {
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

pub(super) fn parse_transform_function(name: &str, args: &[&str]) -> Option<TransformOp> {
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

pub(super) fn origin_component(token: &str, vertical: bool) -> Option<Length> {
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
