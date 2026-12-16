use super::*;

/// Tag name required by the last compound of `selector`, or `None` when it does not fix one
/// (universal, class/id/attribute/pseudo only, namespaced or escaped).
pub(super) fn subject_tag(selector: &str) -> Option<String> {
    let mut depth = 0usize;
    let mut start = 0;
    for (index, ch) in selector.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '>' | '+' | '~' | ' ' | '\t' | '\n' | '\r' | '\x0c' if depth == 0 => {
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    let compound = &selector[start..];
    let end = compound
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
        .unwrap_or(compound.len());
    let tag = &compound[..end];
    let starts_with_letter = tag.starts_with(|ch: char| ch.is_ascii_alphabetic());
    let namespaced_or_escaped = matches!(compound[end..].chars().next(), Some('|' | '\\'));
    (starts_with_letter && !namespaced_or_escaped).then(|| tag.to_ascii_lowercase())
}

pub(super) fn split_pseudo_element(selector: &str) -> (&str, PseudoElement) {
    for (suffix, pseudo) in [
        ("::before", PseudoElement::Before),
        (":before", PseudoElement::Before),
        ("::after", PseudoElement::After),
        (":after", PseudoElement::After),
    ] {
        if let Some(base) = selector.strip_suffix(suffix) {
            return (base.trim(), pseudo);
        }
    }
    (selector, PseudoElement::None)
}

pub(super) fn media_matches(query: &str, context: &MediaContext) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    query
        .split(',')
        .any(|part| media_query_matches(part, context))
}

fn media_query_matches(query: &str, context: &MediaContext) -> bool {
    let tokens = tokenize_media_query(query);
    if tokens.is_empty() {
        return false;
    }

    let (negated, tokens) = match tokens.first().map(String::as_str) {
        Some("not") => (true, &tokens[1..]),
        _ => (false, tokens.as_slice()),
    };
    let tokens = tokens
        .first()
        .filter(|token| token.as_str() == "only")
        .map_or(tokens, |_| &tokens[1..]);
    if tokens.is_empty() {
        return false;
    }

    let type_matches = matches!(tokens[0].as_str(), "all") || tokens[0] == context.media_type;
    let features_match = tokens[1..]
        .iter()
        .filter(|token| token.as_str() != "and")
        .all(|token| media_feature_matches(token, context));

    if type_matches && features_match {
        !negated
    } else {
        negated
    }
}

fn tokenize_media_query(query: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in query.chars() {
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

fn media_feature_matches(feature: &str, context: &MediaContext) -> bool {
    let inner = feature.trim().trim_start_matches('(').trim_end_matches(')');
    let Some((name, value)) = inner.split_once(':') else {
        return false;
    };
    let name = name.trim().to_ascii_lowercase();
    let value = value.trim().to_ascii_lowercase();

    if name == "orientation" {
        let landscape = context.width > context.height;
        return match value.as_str() {
            "landscape" => landscape,
            "portrait" => !landscape,
            _ => false,
        };
    }

    let Some(length) = parse_length(&value) else {
        return false;
    };
    let points = length.resolve_with(12.0, px_scale(DEFAULT_DPI));
    let pixels = points * DEFAULT_DPI / 72.0;

    match name.as_str() {
        "min-width" => context.width >= pixels,
        "max-width" => context.width <= pixels,
        "min-height" => context.height >= pixels,
        "max-height" => context.height <= pixels,
        "width" => (context.width - pixels).abs() < 0.5,
        "height" => (context.height - pixels).abs() < 0.5,
        _ => false,
    }
}

pub(super) fn specificity(selector: &str) -> u32 {
    fn ident(ch: char) -> bool {
        ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
    }

    let mut ids = 0u32;
    let mut classes = 0u32;
    let mut tags = 0u32;
    let mut chars = selector.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '#' => {
                ids += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            '.' | ':' => {
                classes += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            '[' => {
                classes += 1;
                for next in chars.by_ref() {
                    if next == ']' {
                        break;
                    }
                }
            }
            c if ident(c) => {
                tags += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            _ => {}
        }
    }

    ids * 100 + classes * 10 + tags
}

#[cfg(test)]
mod subject_tag_tests {
    use super::subject_tag;

    #[test]
    fn finds_the_tag_of_the_last_compound_only() {
        assert_eq!(subject_tag("td").as_deref(), Some("td"));
        assert_eq!(subject_tag("table > TR").as_deref(), Some("tr"));
        assert_eq!(subject_tag("ul li.item:first-child").as_deref(), Some("li"));
        assert_eq!(subject_tag("div+p").as_deref(), Some("p"));
        assert_eq!(subject_tag("h1 ~ h2-x").as_deref(), Some("h2-x"));
        assert_eq!(subject_tag("a[title='x > y']").as_deref(), Some("a"));
        assert_eq!(subject_tag("p:not(div span)").as_deref(), Some("p"));
        for none in [
            "*", ".a", "#id", "div .a", "[href]", ":root", "svg|rect", "div *", "a\\:b",
        ] {
            assert_eq!(subject_tag(none), None, "{none}");
        }
    }
}
