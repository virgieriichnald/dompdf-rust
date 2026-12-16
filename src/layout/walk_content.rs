use super::*;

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
