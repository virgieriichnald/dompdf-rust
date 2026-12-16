use super::*;

/// Reorders a line's items from logical to visual order using the Unicode
/// bidirectional algorithm (rules L1-L2). Each item is a whole run, so text
/// inside one item keeps its characters in order. Lines with no right-to-left
/// content and a left-to-right base are returned unchanged.
pub(super) fn visual_order(items: Vec<InlineItem>, rtl: bool) -> Vec<InlineItem> {
    if items.len() < 2 {
        return items;
    }

    let mut text = String::new();
    let mut starts = Vec::with_capacity(items.len());
    for item in &items {
        starts.push(text.len());
        match item {
            InlineItem::Text(run) => text.push_str(&run.text),
            // Images and form controls behave as neutral characters.
            InlineItem::Image(_) | InlineItem::Form(_) => text.push('\u{FFFC}'),
        }
    }

    let base = if rtl { Level::rtl() } else { Level::ltr() };
    let info = BidiInfo::new(&text, Some(base));
    let levels: Vec<u8> = starts
        .iter()
        .map(|&start| {
            info.levels
                .get(start)
                .map_or(base.number(), |level| level.number())
        })
        .collect();

    let highest = levels.iter().copied().max().unwrap_or(0);
    let Some(lowest_odd) = levels.iter().copied().filter(|level| level % 2 == 1).min() else {
        return items;
    };

    let mut order: Vec<usize> = (0..items.len()).collect();
    for level in (lowest_odd..=highest).rev() {
        let mut index = 0;
        while index < order.len() {
            if levels[order[index]] >= level {
                let start = index;
                while index < order.len() && levels[order[index]] >= level {
                    index += 1;
                }
                order[start..index].reverse();
            } else {
                index += 1;
            }
        }
    }

    let mut slots: Vec<Option<InlineItem>> = items.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

/// Splits a word for `font-variant: small-caps`. Lowercase letters become
/// uppercase at a reduced size; other characters keep the original style.
/// Returns nothing when the word has no lowercase letters.
pub(super) fn small_caps_pieces(word: &str, style: &Style) -> Vec<(String, Style)> {
    if !word.chars().any(char::is_lowercase) {
        return Vec::new();
    }
    let mut small = style.clone();
    small.font_size = style.font_size * SMALL_CAPS_SCALE;

    let mut pieces: Vec<(String, bool)> = Vec::new();
    for ch in word.chars() {
        let lower = ch.is_lowercase();
        let text = if lower {
            ch.to_uppercase().collect::<String>()
        } else {
            ch.to_string()
        };
        match pieces.last_mut() {
            Some((last, last_lower)) if *last_lower == lower => last.push_str(&text),
            _ => pieces.push((text, lower)),
        }
    }
    pieces
        .into_iter()
        .map(|(text, lower)| {
            let piece_style = if lower { small.clone() } else { style.clone() };
            (text, piece_style)
        })
        .collect()
}

pub(super) fn parse_positive_attr(value: Option<&str>) -> Option<usize> {
    value?.parse::<usize>().ok().filter(|value| *value > 0)
}

/// Parses an HTML size attribute (`width`, `height`). Unitless values are pixels,
/// as in HTML, so they scale like `px`.
pub(super) fn parse_dimension(value: &str, px_scale: f32) -> Option<f32> {
    let text = value.trim().to_ascii_lowercase();
    let (number, scale) = if let Some(number) = text.strip_suffix("pt") {
        (number, 1.0)
    } else {
        (text.strip_suffix("px").unwrap_or(text.as_str()), px_scale)
    };

    number.trim().parse::<f32>().ok().map(|value| value * scale)
}

pub fn measure(text: &str, size: f32, font: FontId, fonts: &[EmbeddedFont]) -> f32 {
    let units = text
        .chars()
        .map(|ch| match font {
            FontId::Builtin(kind) => kind.char_width_units(ch),
            FontId::Embedded(index) => fonts
                .get(index)
                .and_then(|embedded| embedded.advance.get(&ch))
                .map(|advance| (advance * 1000.0).round() as u32)
                .unwrap_or(556),
        })
        .sum::<u32>();

    units as f32 / 1000.0 * size
}
