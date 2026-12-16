use super::*;
use scraper::Selector;

pub fn parse_css(input: &str, order: &mut usize, media: &MediaContext, origin: u32) -> Vec<Rule> {
    let clean = strip_comments(input);
    let mut rules = Vec::new();
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, body, end)) = find_block(rest, 0) else {
            break;
        };
        rest = &rest[end..];

        if let Some(query) = prelude.strip_prefix("@media") {
            if media_matches(query.trim(), media) {
                rules.extend(parse_css(&body, order, media, origin));
            }
            continue;
        }

        if prelude.is_empty() || prelude.starts_with('@') {
            continue;
        }

        let declarations = parse_declarations_detailed(&body);
        if declarations.is_empty() {
            continue;
        }

        for raw in split_top_level(&prelude, ',') {
            let (text, pseudo) = split_pseudo_element(raw.trim());
            if let Ok(selector) = Selector::parse(text) {
                rules.push(Rule {
                    selectors: vec![selector],
                    subject_tag: subject_tag(text),
                    declarations: declarations.clone(),
                    specificity: specificity(text),
                    order: *order,
                    origin,
                    pseudo,
                });
                *order += 1;
            }
        }
    }

    rules
}

pub(super) fn find_block(input: &str, start: usize) -> Option<(String, String, usize)> {
    let bytes = input.as_bytes();
    let mut open = start;
    while open < bytes.len() && bytes[open] != b'{' {
        open += 1;
    }
    if open == bytes.len() {
        return None;
    }

    let mut depth = 1usize;
    let mut cursor = open + 1;
    while cursor < bytes.len() && depth > 0 {
        match bytes[cursor] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    if depth != 0 {
        return None;
    }

    Some((
        input[start..open].trim().to_string(),
        input[open + 1..cursor - 1].to_string(),
        cursor,
    ))
}

pub fn parse_declarations(input: &str) -> Vec<(String, String)> {
    parse_declarations_detailed(input)
        .into_iter()
        .map(|declaration| (declaration.property, declaration.value))
        .collect()
}

pub(super) fn split_declarations(input: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0usize;
    let mut quote = None;
    let mut depth = 0i32;
    for (index, ch) in input.char_indices() {
        if let Some(marker) = quote {
            if ch == marker {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => depth -= 1,
            ';' if depth == 0 => {
                result.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    result.push(&input[start..]);
    result
}

pub fn parse_declarations_detailed(input: &str) -> Vec<Declaration> {
    split_declarations(input)
        .into_iter()
        .filter_map(|item| {
            let (property, value) = item.split_once(':')?;
            let property = property.trim().to_ascii_lowercase();
            let value = value.trim();
            let important = value.to_ascii_lowercase().ends_with("!important");
            let value = if important {
                value[..value.len() - "!important".len()].trim()
            } else {
                value
            };
            if property.is_empty() || value.is_empty() {
                None
            } else {
                Some(Declaration {
                    property,
                    value: value.to_string(),
                    important,
                })
            }
        })
        .collect()
}

