use super::*;

enum PageTarget {
    Default,
    First,
    Left,
    Right,
    Named(String),
}

pub(super) fn collect_page_rules(
    input: &str,
    media: &MediaContext,
    scale: f32,
    rules: &mut PageRules,
) {
    let clean = strip_comments(input);
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, body, end)) = find_block(rest, 0) else {
            break;
        };
        rest = &rest[end..];

        if let Some(query) = prelude.strip_prefix("@media") {
            if media_matches(query.trim(), media) {
                collect_page_rules(&body, media, scale, rules);
            }
            continue;
        }

        let Some(selector) = prelude.strip_prefix("@page") else {
            continue;
        };

        for raw in selector.split(',') {
            for target in parse_page_selector(raw.trim()) {
                let page = match target {
                    PageTarget::Default => &mut rules.default,
                    PageTarget::First => &mut rules.first,
                    PageTarget::Left => &mut rules.left,
                    PageTarget::Right => &mut rules.right,
                    PageTarget::Named(name) => rules.named.entry(name).or_default(),
                };
                apply_page_declarations(&body, scale, page);
            }
        }
    }
}

fn parse_page_selector(selector: &str) -> Vec<PageTarget> {
    if selector.is_empty() || selector.eq_ignore_ascii_case("auto") {
        return vec![PageTarget::Default];
    }

    let mut name = None;
    let mut pseudo = None;
    for part in selector.split(':') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.to_ascii_lowercase().as_str() {
            "first" => pseudo = Some(PageTarget::First),
            "left" => pseudo = Some(PageTarget::Left),
            "right" => pseudo = Some(PageTarget::Right),
            _ => name = Some(part.to_string()),
        }
    }

    let mut targets = Vec::new();
    if let Some(name) = name {
        targets.push(PageTarget::Named(name));
    }
    if let Some(pseudo) = pseudo {
        targets.push(pseudo);
    } else if targets.is_empty() {
        targets.push(PageTarget::Default);
    }
    targets
}

fn apply_page_declarations(body: &str, scale: f32, page: &mut PageRule) {
    for (property, value) in parse_declarations(body) {
        match property.as_str() {
            "size" => {
                let (dimensions, landscape) = parse_page_size(&value, scale);
                if let Some((mut width, mut height)) = dimensions {
                    if landscape {
                        std::mem::swap(&mut width, &mut height);
                    }
                    page.width = Some(width);
                    page.height = Some(height);
                }
            }
            "margin" => {
                if let Some(sides) = parse_box_shorthand(&value) {
                    let points = sides.map(|length| length.resolve_with(12.0, scale));
                    page.margin_top = Some(points[0]);
                    page.margin_right = Some(points[1]);
                    page.margin_bottom = Some(points[2]);
                    page.margin_left = Some(points[3]);
                    page.margin = Some((points[0] + points[1] + points[2] + points[3]) / 4.0);
                } else if let Some(length) = parse_length(&value) {
                    let points = length.resolve_with(12.0, scale);
                    page.margin_top = Some(points);
                    page.margin_right = Some(points);
                    page.margin_bottom = Some(points);
                    page.margin_left = Some(points);
                    page.margin = Some(points);
                }
            }
            "margin-top" => {
                page.margin_top = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-right" => {
                page.margin_right = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-bottom" => {
                page.margin_bottom = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-left" => {
                page.margin_left = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            _ => {}
        }
    }
}

fn parse_page_size(value: &str, scale: f32) -> (Option<(f32, f32)>, bool) {
    let mut named = None;
    let mut width = None;
    let mut height = None;
    let mut landscape = false;

    for token in value.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        match lower.as_str() {
            "landscape" => landscape = true,
            "portrait" => {}
            _ => {
                if let Some(size) = paper_size(&lower) {
                    named = Some(size);
                } else if let Some(length) = parse_length(token) {
                    let points = length.resolve_with(12.0, scale);
                    if width.is_none() {
                        width = Some(points);
                    } else {
                        height = Some(points);
                    }
                }
            }
        }
    }

    let dimensions = match (width, height) {
        (Some(width), Some(height)) => Some((width, height)),
        (Some(width), None) => Some((width, width)),
        (None, None) => named,
        (None, Some(height)) => Some((height, height)),
    };

    (dimensions, landscape)
}

pub fn paper_size(name: &str) -> Option<(f32, f32)> {
    let size = match name.to_ascii_lowercase().replace(' ', "").as_str() {
        "4a0" => (4767.87, 6740.79),
        "2a0" => (3370.39, 4767.87),
        "a0" => (2383.94, 3370.39),
        "a1" => (1683.78, 2383.94),
        "a2" => (1190.55, 1683.78),
        "a3" => (841.89, 1190.55),
        "a4" => (595.28, 841.89),
        "a5" => (419.53, 595.28),
        "a6" => (297.64, 419.53),
        "a7" => (209.76, 297.64),
        "a8" => (147.40, 209.76),
        "a9" => (104.88, 147.40),
        "a10" => (73.70, 104.88),
        "b0" => (2834.65, 4008.19),
        "b1" => (2004.09, 2834.65),
        "b2" => (1417.32, 2004.09),
        "b3" => (1000.63, 1417.32),
        "b4" => (708.66, 1000.63),
        "b5" => (498.90, 708.66),
        "b6" => (354.33, 498.90),
        "b7" => (249.45, 354.33),
        "b8" => (175.75, 249.45),
        "b9" => (124.72, 175.75),
        "b10" => (87.87, 124.72),
        "c0" => (2599.37, 3676.54),
        "c1" => (1836.85, 2599.37),
        "c2" => (1298.27, 1836.85),
        "c3" => (918.43, 1298.27),
        "c4" => (649.13, 918.43),
        "c5" => (459.21, 649.13),
        "c6" => (323.15, 459.21),
        "c7" => (229.61, 323.15),
        "c8" => (161.57, 229.61),
        "c9" => (113.39, 161.57),
        "c10" => (79.37, 113.39),
        "ra0" => (2437.80, 3458.27),
        "ra1" => (1729.13, 2437.80),
        "ra2" => (1218.90, 1729.13),
        "ra3" => (864.57, 1218.90),
        "ra4" => (609.45, 864.57),
        "sra0" => (2551.18, 3628.35),
        "sra1" => (1814.17, 2551.18),
        "sra2" => (1275.59, 1814.17),
        "sra3" => (907.09, 1275.59),
        "sra4" => (637.80, 907.09),
        "letter" => (612.0, 792.0),
        "half-letter" => (396.0, 612.0),
        "legal" => (612.0, 1008.0),
        "ledger" => (1224.0, 792.0),
        "tabloid" => (792.0, 1224.0),
        "executive" => (521.86, 756.0),
        "folio" => (612.0, 936.0),
        "commercial#10envelope" => (684.0, 297.0),
        "catalog#101/2envelope" => (648.0, 864.0),
        "8.5x11" => (612.0, 792.0),
        "8.5x14" => (612.0, 1008.0),
        "11x17" => (792.0, 1224.0),
        _ => return None,
    };

    Some(size)
}
