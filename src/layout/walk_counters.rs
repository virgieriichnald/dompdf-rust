use super::*;

/// Greek letter for `lower-greek`/`upper-greek`. Values past the 24th letter fall back to digits.
pub(super) fn greek_letter(value: i64, upper: bool) -> String {
    const LOWER: &str = "αβγδεζηθικλμνξοπρστυφχψω";
    const UPPER: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ";
    let letters = if upper { UPPER } else { LOWER };
    match usize::try_from(value)
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|i| letters.chars().nth(i))
    {
        Some(letter) => letter.to_string(),
        None => value.to_string(),
    }
}

pub(super) fn list_marker(
    style: &ListStyle,
    value: i64,
    styles: &[CounterStyle],
) -> Option<String> {
    let marker = match style {
        ListStyle::Disc => "• ".to_string(),
        ListStyle::Circle => "○ ".to_string(),
        ListStyle::Square => "▪ ".to_string(),
        ListStyle::None => return None,
        ListStyle::Decimal => format!("{value}. "),
        ListStyle::LowerAlpha => format!("{}. ", dec2base26(value, true)),
        ListStyle::UpperAlpha => format!("{}. ", dec2base26(value, false)),
        ListStyle::LowerRoman => format!("{}. ", dec2roman(value).to_ascii_lowercase()),
        ListStyle::UpperRoman => format!("{}. ", dec2roman(value)),
        ListStyle::DecimalLeadingZero => format!("{value:02}. "),
        ListStyle::LowerGreek => format!("{}. ", greek_letter(value, false)),
        ListStyle::UpperGreek => format!("{}. ", greek_letter(value, true)),
        ListStyle::Custom(name) => format_counter_value(value as i32, name, styles),
    };

    (!marker.is_empty()).then_some(marker)
}

pub(super) fn dec2base26(value: i64, lowercase: bool) -> String {
    let mut letters = Vec::new();
    let mut number = value.max(1) as u64;
    while number > 0 {
        let digit = ((number - 1) % 26) as u8;
        letters.push(if lowercase {
            b'a' + digit
        } else {
            b'A' + digit
        });
        number = (number - 1) / 26;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

pub(super) fn dec2roman(value: i64) -> String {
    const NUMERALS: [(i64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];

    let mut remaining = value.max(1);
    let mut roman = String::new();
    for (amount, numeral) in NUMERALS {
        while remaining >= amount {
            roman.push_str(numeral);
            remaining -= amount;
        }
    }

    roman
}

pub(super) fn custom_counter_symbol(value: i32, style: &CounterStyle) -> String {
    let base = style.symbols.len().max(1);
    let index = |value: i32| ((value - 1).rem_euclid(base as i32)) as usize;
    match style.system {
        CounterSystem::Cyclic | CounterSystem::Symbolic => style
            .symbols
            .get(index(value.max(1)))
            .cloned()
            .unwrap_or_default(),
        CounterSystem::Fixed => {
            if value >= 1 {
                style
                    .symbols
                    .get((value - 1) as usize)
                    .cloned()
                    .unwrap_or_else(|| value.to_string())
            } else {
                value.to_string()
            }
        }
        CounterSystem::Numeric => positional_symbol(value, base, &style.symbols, false),
        CounterSystem::Alphabetic => positional_symbol(value, base, &style.symbols, true),
    }
}

pub(super) fn positional_symbol(
    value: i32,
    base: usize,
    symbols: &[String],
    bijective: bool,
) -> String {
    if value <= 0 || base <= 1 {
        return value.to_string();
    }
    let mut digits = Vec::new();
    let mut remaining = value as usize;
    while remaining > 0 {
        if bijective {
            remaining -= 1;
            digits.push(symbols[remaining % base].clone());
            remaining /= base;
        } else {
            digits.push(symbols[remaining % base].clone());
            remaining /= base;
        }
    }
    digits.reverse();
    digits.concat()
}

pub(super) fn format_counter_value(value: i32, name: &str, styles: &[CounterStyle]) -> String {
    let name = name.trim().trim_matches(['"', '\'']);
    if let Some(style) = styles.iter().find(|style| style.name == name) {
        return format!(
            "{}{}{}",
            style.prefix,
            custom_counter_symbol(value, style),
            style.suffix
        );
    }

    match name {
        "disc" => "•".to_string(),
        "circle" => "○".to_string(),
        "square" => "▪".to_string(),
        "none" => String::new(),
        "lower-alpha" | "lower-latin" => dec2base26(value as i64, true),
        "upper-alpha" | "upper-latin" => dec2base26(value as i64, false),
        "lower-roman" => dec2roman(value as i64).to_ascii_lowercase(),
        "upper-roman" => dec2roman(value as i64),
        _ => value.to_string(),
    }
}

pub(super) fn increment_counter(counters: &mut HashMap<String, Vec<i32>>, style: &Style) {
    for (name, delta) in &style.counter_increment {
        let values = counters.entry(name.clone()).or_insert_with(|| vec![0]);
        if let Some(last) = values.last_mut() {
            *last += delta;
        } else {
            values.push(*delta);
        }
    }
}

pub(super) fn apply_counter_style(counters: &mut HashMap<String, Vec<i32>>, style: &Style) {
    for (name, value) in &style.counter_reset {
        if let Some(values) = counters.get_mut(name) {
            values.push(*value);
        } else {
            counters.insert(name.clone(), vec![*value]);
        }
    }
    for (name, value) in &style.counter_set {
        let values = counters.entry(name.clone()).or_default();
        if let Some(last) = values.last_mut() {
            *last = *value;
        } else {
            values.push(*value);
        }
    }
    increment_counter(counters, style);
}

pub(super) fn format_counter(
    counters: &HashMap<String, Vec<i32>>,
    name: &str,
    style_name: &str,
    styles: &[CounterStyle],
) -> String {
    let value = counters
        .get(name)
        .and_then(|values| values.last())
        .copied()
        .unwrap_or(0);
    format_counter_value(value, style_name, styles)
}

pub(super) fn format_counters(
    counters: &HashMap<String, Vec<i32>>,
    name: &str,
    separator: &str,
    style_name: &str,
    styles: &[CounterStyle],
) -> String {
    counters
        .get(name)
        .map(|values| {
            values
                .iter()
                .map(|value| format_counter_value(*value, style_name, styles))
                .collect::<Vec<_>>()
                .join(separator)
        })
        .unwrap_or_else(|| format_counter_value(0, style_name, styles))
}
