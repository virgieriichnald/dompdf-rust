use super::*;
use crate::{ResourcePolicy, read_text, resource_base};
use scraper::Selector;
use std::path::{Path, PathBuf};

const UA_CSS: &str = include_str!("../../assets/res/html.css");

pub fn parse_styles(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<Rule> {
    let sheets = stylesheets(html, base, media, policy);
    let mut rules = Vec::new();
    let mut order = 0usize;

    rules.extend(parse_css(&ua_stylesheet(), &mut order, media, 0));
    for (text, _) in &sheets {
        rules.extend(parse_css(text, &mut order, media, 1));
    }

    rules
}

pub(super) fn ua_stylesheet() -> String {
    let clean = strip_comments(UA_CSS);
    let mut output = String::new();
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, _, end)) = find_block(rest, 0) else {
            break;
        };
        if !prelude.starts_with("@page") {
            output.push_str(&rest[..end]);
        }
        rest = &rest[end..];
    }
    output.push_str(rest);
    output
}

pub fn parse_font_faces(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<FontFace> {
    let sheets = stylesheets(html, base, media, policy);
    let mut faces = Vec::new();

    for (text, sheet_base) in &sheets {
        faces.extend(parse_font_faces_css(text, sheet_base));
    }

    faces
}

pub fn parse_counter_styles(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<CounterStyle> {
    let sheets = stylesheets(html, base, media, policy);
    let mut styles = Vec::new();

    for (text, _) in &sheets {
        styles.extend(parse_counter_styles_css(text));
    }

    styles
}

pub fn parse_page_rules(
    html: &scraper::Html,
    base: &Path,
    dpi: f32,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> PageRules {
    let sheets = stylesheets(html, base, media, policy);
    let scale = px_scale(dpi);
    let mut rules = PageRules::default();

    for (text, _) in &sheets {
        collect_page_rules(text, media, scale, &mut rules);
    }

    rules
}

pub(super) fn stylesheets(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<(String, PathBuf)> {
    let selector = Selector::parse("style, link").expect("valid selector");
    let mut raw = Vec::new();

    for element in html.select(&selector) {
        let value = element.value();
        match value.name() {
            "style" => raw.push((element.text().collect::<String>(), base.to_path_buf())),
            "link" => {
                let is_stylesheet = value.attr("rel").is_some_and(|rel| {
                    rel.split_whitespace()
                        .any(|item| item.eq_ignore_ascii_case("stylesheet"))
                });
                let Some(href) = value.attr("href") else {
                    continue;
                };
                if !is_stylesheet {
                    continue;
                }
                if let Some(text) = read_text(href, base, policy) {
                    raw.push((text, resource_base(href, base)));
                }
            }
            _ => {}
        }
    }

    let mut expanded = Vec::new();
    for (text, sheet_base) in raw {
        expand_css(&text, &sheet_base, media, policy, &mut expanded, 0);
    }
    expanded
}

pub(super) fn expand_css(
    input: &str,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
    out: &mut Vec<(String, PathBuf)>,
    depth: usize,
) {
    let clean = strip_comments(input);
    let mut segments = Vec::new();
    let mut imports = Vec::new();
    let mut rest = clean.as_str();

    while let Some(position) = rest.find("@import") {
        segments.push((rest[..position].to_string(), base.to_path_buf()));
        let after = &rest[position + "@import".len()..];
        let Some(semicolon) = after.find(';') else {
            rest = &rest[position..];
            break;
        };
        let statement = &after[..semicolon];
        if let Some(url) = extract_url(statement).or_else(|| extract_quoted_value(statement))
            && media_matches(import_media(statement), media)
            // Stops import cycles (a.css importing itself or b.css importing a.css).
            && depth < 8
            && let Some(text) = read_text(&url, base, policy)
        {
            imports.push((text, resource_base(&url, base)));
        }
        rest = &after[semicolon + 1..];
    }
    segments.push((rest.to_string(), base.to_path_buf()));

    for (index, (text, segment_base)) in segments.into_iter().enumerate() {
        if !text.trim().is_empty() {
            out.push((text, segment_base));
        }
        if let Some((import, import_base)) = imports.get(index) {
            expand_css(import, import_base, media, policy, out, depth + 1);
        }
    }
}

pub(super) fn extract_quoted_value(input: &str) -> Option<String> {
    let text = input.trim();
    let quote = text.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = text[1..].find(quote)? + 1;
    Some(text[1..end].to_string())
}

pub(super) fn import_media(statement: &str) -> &str {
    if let Some(position) = statement.find(')') {
        return statement[position + 1..].trim();
    }

    let text = statement.trim();
    if let Some(quote @ ('"' | '\'')) = text.chars().next()
        && let Some(position) = text[1..].find(quote)
    {
        return text[position + 2..].trim();
    }

    ""
}

pub(super) fn parse_font_faces_css(input: &str, base: &Path) -> Vec<FontFace> {
    let text = strip_comments(input);
    let mut faces = Vec::new();
    let mut rest = text.as_str();

    while let Some(position) = rest.find("@font-face") {
        let after = &rest[position + "@font-face".len()..];
        let Some(open) = after.find('{') else {
            break;
        };
        let after_open = &after[open + 1..];
        let Some(close) = after_open.find('}') else {
            break;
        };
        let declarations = parse_declarations(&after_open[..close]);
        rest = &after_open[close + 1..];

        let family = declarations
            .iter()
            .find(|(property, _)| property == "font-family")
            .and_then(|(_, value)| clean_family(value));
        let source = declarations
            .iter()
            .find(|(property, _)| property == "src")
            .and_then(|(_, value)| extract_url(value));
        let bold = declarations
            .iter()
            .find(|(property, _)| property == "font-weight")
            .is_some_and(|(_, value)| {
                let value = value.trim().to_ascii_lowercase();
                value == "bold" || value == "bolder" || value.parse::<u32>().is_ok_and(|w| w >= 600)
            });
        let italic = declarations
            .iter()
            .find(|(property, _)| property == "font-style")
            .is_some_and(|(_, value)| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "italic" | "oblique"
                )
            });

        if let (Some(family), Some(src)) = (family, source) {
            faces.push(FontFace {
                family,
                src,
                base: base.to_path_buf(),
                bold,
                italic,
            });
        }
    }

    faces
}

pub(super) fn parse_counter_styles_css(input: &str) -> Vec<CounterStyle> {
    let clean = strip_comments(input);
    let mut styles = Vec::new();
    let mut rest = clean.as_str();

    while let Some((prelude, body, end)) = find_block(rest, 0) {
        rest = &rest[end..];
        let Some(name) = prelude.strip_prefix("@counter-style") else {
            continue;
        };
        let name = name.trim().trim_matches(['"', '\'']).to_string();
        if name.is_empty() {
            continue;
        }

        let mut system = CounterSystem::Symbolic;
        let mut symbols = Vec::new();
        let mut prefix = String::new();
        let mut suffix = None;
        for declaration in parse_declarations_detailed(&body) {
            match declaration.property.as_str() {
                "system" => {
                    system = match declaration.value.trim().to_ascii_lowercase().as_str() {
                        "cyclic" => CounterSystem::Cyclic,
                        "numeric" => CounterSystem::Numeric,
                        "alphabetic" => CounterSystem::Alphabetic,
                        "fixed" => CounterSystem::Fixed,
                        _ => CounterSystem::Symbolic,
                    };
                }
                "symbols" => symbols = split_css_tokens(&declaration.value),
                "prefix" => {
                    prefix = split_css_tokens(&declaration.value)
                        .first()
                        .cloned()
                        .unwrap_or_default();
                }
                "suffix" => {
                    suffix = Some(
                        split_css_tokens(&declaration.value)
                            .first()
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
                _ => {}
            }
        }

        if symbols.is_empty() {
            continue;
        }
        styles.push(CounterStyle {
            name,
            system,
            symbols,
            prefix,
            suffix: suffix.unwrap_or_else(|| ". ".to_string()),
        });
    }

    styles
}
