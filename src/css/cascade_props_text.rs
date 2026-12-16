use super::*;

pub(super) fn apply_text_declaration(
    style: &mut Style,
    property: &str,
    value: &str,
    parent_size: f32,
    containing_width: f32,
) {
    match property {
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
            style.list_style = css_list_style_type(raw)
                .unwrap_or_else(|| ListStyle::Custom(raw.trim_matches(['"', '\'']).to_string()));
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
