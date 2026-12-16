use super::*;

pub(super) fn collect_links(items: &[InlineItem]) -> Vec<LinkRect> {
    let mut links = Vec::new();
    let mut cursor = 0.0;
    let mut active: Option<(String, f32, f32)> = None;

    for item in items {
        let (width, link) = match item {
            InlineItem::Text(run) => (run.width, run.link.as_ref()),
            InlineItem::Image(image) => (image.width, image.link.as_ref()),
            InlineItem::Form(form) => (form.width, None),
        };

        match (link, active.as_mut()) {
            (Some(uri), Some((current_uri, _, current_width))) if uri == current_uri => {
                *current_width += width;
            }
            (Some(uri), _) => {
                if let Some((old_uri, x, old_width)) = active.take() {
                    links.push(LinkRect {
                        x,
                        width: old_width,
                        uri: old_uri,
                    });
                }
                active = Some((uri.clone(), cursor, width));
            }
            (None, _) => {
                if let Some((old_uri, x, old_width)) = active.take() {
                    links.push(LinkRect {
                        x,
                        width: old_width,
                        uri: old_uri,
                    });
                }
            }
        }
        cursor += width;
    }

    if let Some((uri, x, width)) = active {
        links.push(LinkRect { x, width, uri });
    }

    links
}

/// Greek letter for `lower-greek`/`upper-greek`. Values past the 24th letter fall back to digits.
pub(super) fn greek_letter(value: i64, upper: bool) -> String {
    const LOWER: &str = "αβγδεζηθικλμνξοπρστυφχψω";
    const UPPER: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ";
    let letters = if upper { UPPER } else { LOWER };
    match usize::try_from(value).ok().and_then(|n| n.checked_sub(1)).and_then(|i| letters.chars().nth(i)) {
        Some(letter) => letter.to_string(),
        None => value.to_string(),
    }
}

pub(super) fn list_marker(style: &ListStyle, value: i64, styles: &[CounterStyle]) -> Option<String> {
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

pub(super) fn positional_symbol(value: i32, base: usize, symbols: &[String], bijective: bool) -> String {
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

pub(super) fn resolve_generated_content(
    input: &str,
    element: &ElementRef,
    counters: &HashMap<String, Vec<i32>>,
    styles: &[CounterStyle],
    quotes: &[(String, String)],
    quote_depth: &mut usize,
) -> Option<String> {
    let mut output = String::new();
    let mut rest = input.trim();

    while !rest.is_empty() {
        let quote = rest.chars().next()?;
        if let Some(after) = rest.strip_prefix("counters(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let mut args = after[..end].split(',');
            let name = args.next().unwrap_or("").trim().trim_matches(['"', '\'']);
            let separator = args.next().unwrap_or(".").trim().trim_matches(['"', '\'']);
            let style_name = args.next().unwrap_or("decimal").trim();
            output.push_str(&format_counters(
                counters, name, separator, style_name, styles,
            ));
            rest = after[end + 1..].trim_start();
        } else if let Some(after) = rest.strip_prefix("counter(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let mut args = after[..end].split(',');
            let name = args.next().unwrap_or("").trim().trim_matches(['"', '\'']);
            let style_name = args.next().unwrap_or("decimal").trim();
            output.push_str(&format_counter(counters, name, style_name, styles));
            rest = after[end + 1..].trim_start();
        } else if quote == '"' || quote == '\'' {
            let Some(end) = rest[1..].find(quote) else {
                break;
            };
            output.push_str(&rest[1..end + 1]);
            rest = rest[end + 2..].trim_start();
        } else if let Some(after) = rest.strip_prefix("attr(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let name = after[..end].trim().trim_matches(['"', '\'']);
            if let Some(value) = element.attr(name) {
                output.push_str(value);
            }
            rest = after[end + 1..].trim_start();
        } else if let Some(after) = rest.strip_prefix("no-open-quote") {
            // Emits nothing and leaves the nesting depth alone, as dompdf does.
            rest = after.trim_start();
        } else if let Some(after) = rest.strip_prefix("no-close-quote") {
            rest = after.trim_start();
        } else if rest.starts_with("open-quote") {
            if let Some((open, _)) = quotes.get(*quote_depth).or_else(|| quotes.last()) {
                output.push_str(open);
                *quote_depth += 1;
            }
            rest = rest["open-quote".len()..].trim_start();
        } else if rest.starts_with("close-quote") {
            let next_depth = quote_depth.saturating_sub(1);
            if let Some((_, close)) = quotes.get(next_depth).or_else(|| quotes.last()) {
                output.push_str(close);
                *quote_depth = next_depth;
            }
            rest = rest["close-quote".len()..].trim_start();
        } else {
            output.push(quote);
            rest = rest[quote.len_utf8()..].trim_start();
        }
    }

    (!output.is_empty()).then_some(output)
}

pub(super) fn heading_level(tag: &str) -> Option<usize> {
    match tag {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

pub(super) fn collect_element_text(element: ElementRef, output: &mut String) {
    for child in element.children() {
        if let Some(child_element) = ElementRef::wrap(child) {
            collect_element_text(child_element, output);
        } else if let Some(text) = child.value().as_text() {
            output.push_str(text);
        }
    }
}

pub(super) fn normalize_title(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deeper elements are flattened to their text.
pub(super) const MAX_DEPTH: usize = 1000;

pub(super) fn walk(
    element: ElementRef,
    parent: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    previous_after: PageBreak,
) -> PageBreak {
    if collector.depth >= MAX_DEPTH {
        collector.push_text(&element.text().collect::<String>(), parent);
        return previous_after;
    }
    collector.depth += 1;
    let result = walk_element(element, parent, rules, collector, previous_after);
    collector.depth -= 1;
    result
}

pub(super) fn walk_element(
    element: ElementRef,
    parent: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    previous_after: PageBreak,
) -> PageBreak {
    let tag = element.value().name();

    if matches!(
        tag,
        "head" | "title" | "meta" | "link" | "script" | "style" | "noscript" | "template"
    ) {
        return previous_after;
    }

    let mut style = style_for(&element, parent, rules);
    let effective_after = if tag == "body" {
        PageBreak::Auto
    } else {
        style.page_break_after
    };

    if collector.page_name.is_none()
        && let Some(name) = &style.page_name
    {
        collector.page_name = Some(name.clone());
        let geometry = collector.geometry_for(0);
        collector.pages[0].geometry = geometry;
        collector.apply_geometry(geometry);
    }

    if tag == "table"
        && let Some(width) = element
            .attr("border")
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| *value > 0.0)
    {
        style.border = Some(BorderSpec {
            width,
            color: [0.0, 0.0, 0.0],
            alpha: 1.0,
            style: BorderStyle::Solid,
            top: true,
            right: true,
            bottom: true,
            left: true,
            edges: [BorderEdge::default(); 4],
        });
    }

    if let Some(name) = element
        .attr("id")
        .or_else(|| element.attr("name"))
        .filter(|name| !name.is_empty())
        && !collector.anchors.iter().any(|anchor| anchor.name == name)
    {
        collector.anchors.push(Anchor {
            name: name.to_string(),
            page: collector.pages.len() - 1,
            top: collector.cursor,
        });
    }

    if style.display == Display::None {
        return previous_after;
    }

    let break_before = if tag == "body"
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || style.float != Float::None
    {
        PageBreak::Auto
    } else {
        combined_page_break(previous_after, style.page_break_before)
    };
    collector.check_forced_page_break(tag, break_before);

    let previous_link = collector.link.clone();
    if tag == "a" {
        collector.link = element
            .attr("href")
            .map(|href| resolve_uri(href, &collector.base));
    }

    if style.clear != Clear::None {
        collector.flush_line();
        let cursor = collector.cursor;
        let matches = |float: &FloatRect| match style.clear {
            Clear::Left => float.side == Float::Left,
            Clear::Right => float.side == Float::Right,
            Clear::Both => float.side != Float::None,
            Clear::None => false,
        };
        let bottom = collector
            .floats
            .iter()
            .filter(|float| matches(float))
            .map(|float| float.bottom + float.margin_bottom)
            .fold(cursor, f32::max);
        collector.cursor = bottom;
        collector
            .floats
            .retain(|float| float.bottom + float.margin_bottom > collector.cursor);
    }

    if style.float != Float::None {
        layout_float(&element, &style, rules, collector);
        collector.link = previous_link;
        return effective_after;
    }

    if matches!(style.position, Position::Absolute | Position::Fixed) {
        layout_overlay(&element, &style, rules, collector, None);
        collector.link = previous_link;
        return effective_after;
    }

    if let Some(level) = heading_level(tag) {
        let mut text = String::new();
        collect_element_text(element, &mut text);
        let title = normalize_title(&text);
        if !title.is_empty() {
            collector.bookmarks.push(Bookmark {
                title,
                page: collector.pages.len() - 1,
                top: collector.cursor,
                level,
            });
        }
    }

    if tag == "br" {
        collector.flush_line();
        collector.link = previous_link;
        return effective_after;
    }

    if matches!(tag, "input" | "textarea" | "select" | "button") {
        let input_type = element.attr("type").unwrap_or("text").to_ascii_lowercase();
        if tag == "input" && input_type == "hidden" {
            collector.link = previous_link;
            return effective_after;
        }
        let mut width = 120.0;
        let mut height = 20.0;
        let control = form_control(&element, &style, collector, &mut width, &mut height);
        let width = style.width_pt().unwrap_or(width);
        let height = style.height_pt().unwrap_or(height);
        collector.form_count += 1;
        collector.push_form_item(control, width, height, &style);
        collector.link = previous_link;
        return effective_after;
    }

    if tag == "img" {
        let src = element.attr("src").unwrap_or_default();
        let alt = element.attr("alt").unwrap_or_default();
        let width = style.width_pt().or_else(|| {
            element
                .attr("width")
                .and_then(|value| parse_dimension(value, collector.px_scale))
        });
        let height = style.height_pt().or_else(|| {
            element
                .attr("height")
                .and_then(|value| parse_dimension(value, collector.px_scale))
        });
        collector.push_image(src, alt, width, height, &style);
        collector.link = previous_link;
        return effective_after;
    }

    if tag == "svg" {
        if let Some(asset) = render_svg(&element.html()) {
            collector.images.push(asset);
            let index = collector.images.len() - 1;
            let width = style.width_pt().or_else(|| {
                element
                    .attr("width")
                    .and_then(|value| parse_dimension(value, collector.px_scale))
            });
            let height = style.height_pt().or_else(|| {
                element
                    .attr("height")
                    .and_then(|value| parse_dimension(value, collector.px_scale))
            });
            collector.push_image_item(index, width, height, &style);
        }
        collector.link = previous_link;
        return effective_after;
    }

    if style.display == Display::Table {
        // The table branch returns before start_block, so the table's left margin is
        // applied here; cells are placed from offset_x.
        let margin_left = style.margin_left_pt();
        collector.offset_x += margin_left;
        layout_table(&element, &style, rules, collector, break_before);
        collector.offset_x -= margin_left;
        collector.link = previous_link;
        return effective_after;
    }

    let starts_list = matches!(tag, "ul" | "ol");
    if starts_list {
        let start = element
            .attr("start")
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(1);
        let step = if element.attr("reversed").is_some() {
            -1
        } else {
            1
        };
        collector.lists.push(ListState {
            style: style.list_style.clone(),
            counter: start,
            step,
        });
    }

    let is_block = matches!(
        style.display,
        Display::Block
            | Display::ListItem
            | Display::TableRow
            | Display::TableCell
            | Display::TableHeaderGroup
    );
    if is_block {
        collector.start_block(&style, break_before);
        if let Some(width) = collector.block.content_width {
            style.containing_width = width;
        }
    }
    let previous_struct_role = collector.struct_role;
    collector.struct_role = match heading_level(tag) {
        Some(1) => StructureRole::Heading1,
        Some(2) => StructureRole::Heading2,
        Some(3) => StructureRole::Heading3,
        Some(4) => StructureRole::Heading4,
        Some(5) => StructureRole::Heading5,
        Some(6) => StructureRole::Heading6,
        _ if style.display == Display::ListItem => StructureRole::ListItem,
        _ => collector.struct_role,
    };

    if style.display == Display::ListItem {
        let prefix = collector
            .lists
            .last_mut()
            .and_then(|state| {
                let value = element
                    .attr("value")
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(state.counter);
                state.counter = value + state.step;
                list_marker(&state.style, value, &collector.counter_styles)
            })
            .unwrap_or_else(|| "• ".to_string());
        if let Some(index) = style
            .list_style_image
            .as_deref()
            .and_then(|url| collector.load_image_index(url))
        {
            let size = style.font_size * 0.75;
            collector.push_image_item(index, Some(size), Some(size), &style);
            collector.push_text(" ", &style);
        } else {
            collector.push_text(&prefix, &style);
        }
    }

    let before_style = pseudo_style_for(&element, &style, rules, PseudoElement::Before);
    let after_style = pseudo_style_for(&element, &style, rules, PseudoElement::After);
    let mut before_counters = collector.counters.clone();
    apply_counter_style(&mut before_counters, &before_style);
    increment_counter(&mut collector.counters, &before_style);
    let mut after_counters = collector.counters.clone();
    apply_counter_style(&mut after_counters, &after_style);
    increment_counter(&mut collector.counters, &after_style);
    let mut quote_depth = style.quote_depth;
    let before_content = before_style.content.as_deref().and_then(|content| {
        resolve_generated_content(
            content,
            &element,
            &before_counters,
            &collector.counter_styles,
            &before_style.quotes,
            &mut quote_depth,
        )
    });
    let after_content = after_style.content.as_deref().and_then(|content| {
        resolve_generated_content(
            content,
            &element,
            &after_counters,
            &collector.counter_styles,
            &after_style.quotes,
            &mut quote_depth,
        )
    });
    style.quote_depth = quote_depth;

    if let Some(content) = &before_content {
        collector.push_text(content, &before_style);
    }

    let mut previous_child_after = PageBreak::Auto;
    for child in element.children() {
        if let Some(child_element) = ElementRef::wrap(child) {
            previous_child_after = walk(
                child_element,
                &style,
                rules,
                collector,
                previous_child_after,
            );
        } else if let Some(text) = child.value().as_text() {
            collector.push_text(text, &style);
        }
    }

    if let Some(content) = &after_content {
        collector.push_text(content, &after_style);
    }

    if is_block {
        collector.end_block(&style);
    }

    if starts_list {
        collector.lists.pop();
    }
    collector.struct_role = previous_struct_role;
    collector.link = previous_link;
    effective_after
}
