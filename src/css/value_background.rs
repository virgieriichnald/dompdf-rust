use super::*;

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
