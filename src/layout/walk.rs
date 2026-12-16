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
