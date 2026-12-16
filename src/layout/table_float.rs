use super::*;

pub(super) fn layout_float<'a>(
    element: &ElementRef<'a>,
    style: &Style,
    rules: &[Rule],
    collector: &mut Collector,
) {
    layout_overlay(element, style, rules, collector, Some(style.float));
}

pub(super) fn layout_overlay<'a>(
    element: &ElementRef<'a>,
    style: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    float: Option<Float>,
) {
    let saved_max = collector.max_width;
    let saved_page_height = collector.page_height;
    let saved_cursor = collector.cursor;
    let saved_align = collector.align;
    let saved_pending = collector.pending_before;
    let saved_pending_after = collector.pending_after;
    let saved_block = collector.block.clone();
    let saved_stack_len = collector.style_stack.len();
    let saved_pages = collector.pages.len();
    let saved_floats = collector.floats.clone();
    let saved_float_indent = collector.float_indent;
    let saved_line_max_width = collector.line_max_width;
    let saved_anchors = collector.anchors.len();
    let saved_bookmarks = collector.bookmarks.len();
    let saved_break_stack = collector.break_stack.clone();

    let content_width = collector.max_width.max(1.0);
    collector.page_height = f32::MAX;
    collector.cursor = 0.0;
    collector.new_page();
    // new_page resets max_width to the page width, so the box width is set after it.
    collector.max_width = content_width;
    collector.align = style.text_align;
    collector.pending_before = 0.0;
    collector.block = BlockStyle {
        background: style.background,
        background_alpha: style.background_alpha,
        background_image: style
            .background_image
            .as_deref()
            .and_then(|url| collector.load_image_index(url)),
        background_repeat: style.background_repeat,
        background_size: style.background_size,
        background_attachment: style.background_attachment,
        background_clip: style.background_clip,
        background_origin: style.background_origin,
        background_position_x: style.background_position_x,
        background_position_y: style.background_position_y,
        background_position_x_is_length: style.background_position_x_is_length,
        background_position_y_is_length: style.background_position_y_is_length,
        border: style.border,
        box_shadow: style.box_shadow.clone(),
        outline: style.outline,
        padding_top: style.padding_top_pt(),
        padding_right: style.padding_right_pt(),
        padding_bottom: style.padding_bottom_pt(),
        padding_left: style.padding_left_pt(),
        content_width: Some(style.width_pt().unwrap_or(content_width)),
        cursor_start: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        top_collapsible: false,
        bottom_collapsible: false,
        opacity: style.opacity,
        border_radius: style.border_radius,
        ..BlockStyle::default()
    };

    collector.suppress_breaks += 1;
    for child in element.children() {
        if let Some(child_element) = ElementRef::wrap(child) {
            walk(child_element, style, rules, collector, PageBreak::Auto);
        } else if let Some(text) = child.value().as_text() {
            collector.push_text(text, style);
        }
    }
    collector.flush_line();
    collector.suppress_breaks -= 1;

    let mut lines = collector.pages.pop().expect("overlay page").lines;
    for line in &mut lines {
        line.opacity *= style.opacity;
    }
    collector.pages.truncate(saved_pages);
    collector.anchors.truncate(saved_anchors);
    collector.bookmarks.truncate(saved_bookmarks);
    collector.style_stack.truncate(saved_stack_len);
    collector.break_stack = saved_break_stack;
    collector.max_width = saved_max;
    collector.page_height = saved_page_height;
    collector.floats = saved_floats;
    collector.float_indent = saved_float_indent;
    collector.line_max_width = saved_line_max_width;
    collector.cursor = saved_cursor;
    collector.align = saved_align;
    collector.pending_before = saved_pending;
    collector.pending_after = saved_pending_after;
    collector.block = saved_block;

    let margin_left = style.margin_left_pt();
    let margin_right = style.margin_right_pt();
    let margin_top = style.margin_top_pt();
    let margin_bottom = style.margin_bottom_pt();
    let padding_left = style.padding_left_pt();
    let padding_right = style.padding_right_pt();
    let padding_top = style.padding_top_pt();
    let padding_bottom = style.padding_bottom_pt();
    let text_width = lines.iter().map(|line| line.width).fold(0.0f32, f32::max);
    let content_height = lines
        .iter()
        .map(|line| line.space_before + line.height + line.space_after)
        .sum::<f32>();
    let available_width = (saved_max - margin_left - margin_right).max(1.0);
    let border_extra = |border: BorderSpec| {
        (border.side_width(3))
            + (border.side_width(1))
    };
    let border_width = style.border.map(border_extra).unwrap_or(0.0);
    let border_height = style
        .border
        .map(|border| {
            border.side_width(0) + border.side_width(2)
        })
        .unwrap_or(0.0);
    let box_width = style
        .width_pt()
        .map(|width| width + padding_left + padding_right + border_width)
        .unwrap_or((text_width + padding_left + padding_right).clamp(1.0, available_width));
    let box_height = style
        .height_pt()
        .map(|height| height + padding_top + padding_bottom + border_height)
        .unwrap_or((content_height + padding_top + padding_bottom).max(1.0));

    let resolve = |value: Option<Length>| {
        value
            .map(|length| length.resolve_with(style.font_size, style.px_scale))
            .unwrap_or(0.0)
    };
    let (x, y) = if let Some(side) = float {
        let stacked_top = collector
            .floats
            .iter()
            .filter(|existing| {
                existing.side == side
                    && saved_cursor + margin_top < existing.bottom + existing.margin_bottom
                    && saved_cursor + margin_top + box_height > existing.top - existing.margin_top
            })
            .map(|existing| existing.bottom + existing.margin_bottom)
            .fold(saved_cursor + margin_top, f32::max);
        (
            if side == Float::Left {
                margin_left
            } else {
                saved_max - margin_right - box_width
            },
            stacked_top,
        )
    } else {
        let x = if let Some(left) = style.offset_left {
            resolve(Some(left))
        } else if style.offset_right.is_some() {
            saved_max - box_width - resolve(style.offset_right)
        } else {
            0.0
        };
        let y = if let Some(top) = style.offset_top {
            resolve(Some(top))
        } else if style.offset_bottom.is_some() {
            saved_page_height - box_height - resolve(style.offset_bottom)
        } else {
            0.0
        };
        (x, y)
    };

    let background_image = style
        .background_image
        .as_deref()
        .and_then(|url| collector.load_image_index(url));

    let page_index = collector.pages.len() - 1;
    let first_new = collector.pages[page_index].overlays.len();
    let page = collector.pages.last_mut().expect("page exists");
    page.overlays.push(Overlay {
        z: style.z_index,
        line: Line {
            items: Vec::new(),
            width: box_width,
            height: box_height,
            space_before: 0.0,
            space_after: 0.0,
            top: y,
            left: x,
            align: TextAlign::Left,
            background: style.background,
            background_alpha: style.background_alpha,
            background_image,
            background_repeat: style.background_repeat,
            background_size: style.background_size,
            background_attachment: style.background_attachment,
            background_clip: style.background_clip,
            background_origin: style.background_origin,
            background_position_x: style.background_position_x,
            background_position_y: style.background_position_y,
            background_position_x_is_length: style.background_position_x_is_length,
            background_position_y_is_length: style.background_position_y_is_length,
            background_width: Some(box_width),
            border: style.border,
            box_shadow: style.box_shadow.clone(),
            outline: style.outline,
            padding_top,
            padding_right,
            padding_bottom,
            padding_left,
            opacity: style.opacity,
            border_radius: style.border_radius,
            links: Vec::new(),
            struct_role: StructureRole::Paragraph,
            text_inset: 0.0,
            align_width: None,
            visible: !style.visibility_hidden,
            effects: Vec::new(),
        },
    });

    let overlays = &mut collector.pages[page_index].overlays;
    for mut line in lines {
        line.top += y + padding_top;
        line.left += x + padding_left;
        line.visible &= !style.visibility_hidden;
        overlays.push(Overlay {
            z: style.z_index,
            line,
        });
    }
    if style.position == Position::Fixed {
        let repeated = overlays[first_new..].to_vec();
        collector.fixed_overlays.push((page_index, repeated));
    }

    if let Some(side) = float {
        let bottom = y + box_height;
        let occupied_bottom = bottom + margin_bottom;
        collector.floats.push(FloatRect {
            side,
            left: x,
            width: box_width,
            top: y,
            bottom,
            margin_left,
            margin_right,
            margin_top,
            margin_bottom,
        });
        match side {
            Float::Left => {
                collector.float_left_bottom = collector.float_left_bottom.max(occupied_bottom)
            }
            Float::Right => {
                collector.float_right_bottom = collector.float_right_bottom.max(occupied_bottom)
            }
            Float::None => {}
        }
    }
}
