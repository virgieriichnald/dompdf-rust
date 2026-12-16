use super::*;

#[derive(Clone)]
pub(super) struct TableCell<'a> {
    element: ElementRef<'a>,
    colspan: usize,
    rowspan: usize,
    /// Row the cell starts in; later rows of a rowspan only hold its place.
    row: usize,
}

#[derive(Clone)]
pub(super) struct PreparedCell {
    column: usize,
    colspan: usize,
    style: Style,
    lines: Vec<Line>,
    // Collapsed top and left border widths, which dompdf adds before the cell text.
    collapsed_top: f32,
    collapsed_left: f32,
}

#[derive(Clone)]
pub(super) struct PreparedRow {
    height: f32,
    cells: Vec<PreparedCell>,
}

pub(super) fn prepare_cell_style(
    cell: &TableCell<'_>,
    style: &Style,
    rules: &[Rule],
    background: Option<[f32; 3]>,
    border: Option<BorderSpec>,
    padding: [Length; 4],
    // Styles of cells and their rows/row groups by element address, so each is computed once per table.
    cache: &mut HashMap<usize, Style>,
) -> Style {
    let key = cell.element.value() as *const _ as usize;
    if let Some(cached) = cache.get(&key) {
        return cached.clone();
    }
    // Cells inherit through their row and row group (tbody carries vertical-align: middle).
    let groups = cell
        .element
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|ancestor| ancestor.value().name() != "table")
        .collect::<Vec<_>>();
    let mut parent = style.clone();
    for group in groups.iter().rev() {
        let group_key = group.value() as *const _ as usize;
        parent = match cache.get(&group_key) {
            Some(cached) => cached.clone(),
            None => {
                let group_style = style_for(group, &parent, rules);
                cache.insert(group_key, group_style.clone());
                group_style
            }
        };
    }
    let mut cell_style = style_for(&cell.element, &parent, rules);
    if cell_style.background.is_none() {
        cell_style.background = background;
    }
    if cell_style.border.is_none() {
        cell_style.border = border;
    }
    let cell_padding = [
        cell_style.padding_top,
        cell_style.padding_right,
        cell_style.padding_bottom,
        cell_style.padding_left,
    ];
    if cell_padding.iter().all(|length| length.value == 0.0) {
        cell_style.padding_top = padding[0];
        cell_style.padding_right = padding[1];
        cell_style.padding_bottom = padding[2];
        cell_style.padding_left = padding[3];
    }
    cache.insert(key, cell_style.clone());
    cell_style
}

pub(super) fn emit_table_caption(caption: &ElementRef<'_>, style: &Style, collector: &mut Collector) {
    if style.display == Display::None {
        return;
    }
    let text = caption.text().collect::<String>();
    if text.trim().is_empty() {
        return;
    }

    let saved_align = collector.align;
    let saved_indent = collector.pending_indent;
    collector.align = style.text_align;
    collector.pending_indent = style.text_indent_pt();
    collector.push_text(text.trim(), style);
    collector.flush_line();
    collector.align = saved_align;
    collector.pending_indent = saved_indent;
}

pub(super) fn column_offset(widths: &[f32], spacing: f32, column: usize) -> f32 {
    widths[..column].iter().copied().sum::<f32>() + spacing * column as f32
}

pub(super) fn cell_span_width(widths: &[f32], spacing: f32, column: usize, colspan: usize) -> f32 {
    widths[column..(column + colspan).min(widths.len())]
        .iter()
        .copied()
        .sum::<f32>()
        + spacing * colspan.saturating_sub(1) as f32
}

pub(super) fn emit_prepared_row(
    collector: &mut Collector,
    row: &PreparedRow,
    top: f32,
    widths: &[f32],
    spacing: f32,
) {
    for cell in &row.cells {
        let x = column_offset(widths, spacing, cell.column);
        let cell_width = cell_span_width(widths, spacing, cell.column, cell.colspan);
        if cell.lines.is_empty() && cell.style.empty_cells == EmptyCells::Hide {
            continue;
        }
        let padding_left = cell.style.padding_left_pt();
        let padding_right = cell.style.padding_right_pt();
        let padding_top = cell.style.padding_top_pt();
        let padding_bottom = cell.style.padding_bottom_pt();
        let content_height = cell
            .lines
            .iter()
            .map(|line| line.space_before + line.height + line.space_after)
            .sum::<f32>();
        let free =
            (row.height - content_height - padding_top - padding_bottom - cell.collapsed_top).max(0.0);
        let content_offset = match cell.style.vertical_align {
            VerticalAlign::Top => 0.0,
            VerticalAlign::Middle => free * 0.5,
            VerticalAlign::Bottom => free,
            _ => 0.0,
        };

        // Cells are placed inside the table's container, whose content box is the
        // offset plus its own inset.
        let base = collector.offset_x + collector.block.inset_left;
        let box_line = Line {
            items: Vec::new(),
            width: cell_width,
            height: row.height,
            space_before: 0.0,
            space_after: 0.0,
            top,
            left: base + x,
            align: TextAlign::Left,
            background: cell.style.background,
            background_alpha: cell.style.background_alpha,
            background_image: cell
                .style
                .background_image
                .as_deref()
                .and_then(|url| collector.load_image_index(url)),
            background_repeat: cell.style.background_repeat,
            background_size: cell.style.background_size,
            background_attachment: cell.style.background_attachment,
            background_clip: cell.style.background_clip,
            background_origin: cell.style.background_origin,
            background_position_x: cell.style.background_position_x,
            background_position_y: cell.style.background_position_y,
            background_position_x_is_length: cell.style.background_position_x_is_length,
            background_position_y_is_length: cell.style.background_position_y_is_length,
            background_width: Some(cell_width),
            border: cell.style.border,
            box_shadow: cell.style.box_shadow.clone(),
            outline: cell.style.outline,
            padding_top,
            padding_right,
            padding_bottom,
            padding_left,
            opacity: cell.style.opacity,
            border_radius: cell.style.border_radius,
            links: Vec::new(),
            struct_role: StructureRole::Paragraph,
            text_inset: 0.0,
            align_width: None,
            visible: !collector.block.hidden,
            effects: Vec::new(),
        };
        collector.push_line(box_line);

        for line in &cell.lines {
            let mut line = line.clone();
            line.top += top + padding_top + cell.collapsed_top + content_offset;
            line.left += base + x + padding_left + cell.collapsed_left;
            collector.push_line(line);
        }
    }
}

/// Width of a `<col>` or `<colgroup>` from CSS or its `width` attribute, if any.
pub(super) fn column_element_width(element: &ElementRef, style: &Style, rules: &[Rule]) -> Option<f32> {
    let element_style = style_for(element, style, rules);
    element_style.width_pt().or_else(|| {
        element
            .attr("width")
            .and_then(|value| parse_dimension(value, element_style.px_scale))
    })
}

/// One entry per table column from `<col>` and `<colgroup>`. A `span` repeats the
/// width for each column it covers. `None` means the column has no `<col>` width.
pub(super) fn column_specifications(table: &ElementRef, style: &Style, rules: &[Rule]) -> Vec<Option<f32>> {
    let mut specs = Vec::new();
    for child in table.children().filter_map(ElementRef::wrap) {
        match child.value().name() {
            "col" => {
                let span = parse_positive_attr(child.attr("span")).unwrap_or(1);
                let width = column_element_width(&child, style, rules);
                specs.extend(std::iter::repeat_n(width, span));
            }
            "colgroup" => {
                let columns = child
                    .children()
                    .filter_map(ElementRef::wrap)
                    .filter(|column| column.value().name() == "col")
                    .collect::<Vec<_>>();
                if columns.is_empty() {
                    let span = parse_positive_attr(child.attr("span")).unwrap_or(1);
                    let width = column_element_width(&child, style, rules);
                    specs.extend(std::iter::repeat_n(width, span));
                }
                for column in columns {
                    let span = parse_positive_attr(column.attr("span")).unwrap_or(1);
                    let width = column_element_width(&column, style, rules);
                    specs.extend(std::iter::repeat_n(width, span));
                }
            }
            _ => {}
        }
    }
    specs
}

pub(super) fn layout_table<'a>(
    table: &ElementRef<'a>,
    style: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    break_before: PageBreak,
) {
    // `display` of elements styled against the table, memoised: rows and their ancestors are asked often.
    let displays = std::cell::RefCell::new(HashMap::new());
    let display_of = |element: &ElementRef| {
        *displays
            .borrow_mut()
            .entry(element.value() as *const _ as usize)
            .or_insert_with(|| style_for(element, style, rules).display)
    };
    let mut cell_styles = HashMap::new();
    let rows = table
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|row| {
            display_of(row) == Display::TableRow
                && !row
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|ancestor| {
                        !std::ptr::eq(ancestor.value(), table.value())
                            && display_of(&ancestor) == Display::Table
                    })
        })
        .collect::<Vec<_>>();
    let row_styles = rows
        .iter()
        .map(|row| style_for(row, style, rules))
        .collect::<Vec<_>>();
    let caption = table
        .children()
        .filter_map(ElementRef::wrap)
        .find(|element| element.value().name() == "caption");
    let caption_style = caption
        .as_ref()
        .map(|element| style_for(element, style, rules));
    if let (Some(caption), Some(caption_style)) = (&caption, &caption_style)
        && caption_style.caption_side == CaptionSide::Top
    {
        emit_table_caption(caption, caption_style, collector);
    }
    if rows.is_empty() {
        if let (Some(caption), Some(caption_style)) = (&caption, &caption_style)
            && caption_style.caption_side == CaptionSide::Bottom
        {
            emit_table_caption(caption, caption_style, collector);
        }
        return;
    }

    collector
        .break_stack
        .push(BlockBreakState::from_style(style, break_before));

    let table_background = style.background;
    let table_border = style.border;
    let table_padding = [
        style.padding_top,
        style.padding_right,
        style.padding_bottom,
        style.padding_left,
    ];
    let table_width = style.width_pt().unwrap_or(
        (collector.max_width - style.margin_left_pt() - style.margin_right_pt()).max(1.0),
    );
    let spacing = if style.border_collapse == BorderCollapse::Collapse {
        0.0
    } else {
        style.border_spacing.max(0.0)
    };

    // Rows grow as cells are placed, so colspan and rowspan add the columns they need.
    let mut grid = vec![Vec::<Option<TableCell>>::new(); rows.len()];
    let mut cursors = vec![0usize; rows.len()];
    let mut column_count = 0usize;

    for (row_index, row) in rows.iter().enumerate() {
        // Same answer as styling the cell against its row: display only inherits via `inherit`, and neither
        // a row nor the table is a table-cell.
        for cell in row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|cell| display_of(cell) == Display::TableCell)
        {
            while grid[row_index]
                .get(cursors[row_index])
                .is_some_and(Option::is_some)
            {
                cursors[row_index] += 1;
            }

            let column = cursors[row_index];
            // HTML caps colspan at 1000.
            let colspan = parse_positive_attr(cell.attr("colspan")).unwrap_or(1).min(1000);
            let rowspan = parse_positive_attr(cell.attr("rowspan")).unwrap_or(1);
            let item = TableCell {
                element: cell,
                colspan,
                rowspan,
                row: row_index,
            };

            let row_end = (row_index + rowspan).min(grid.len());
            let column_end = column + colspan;
            column_count = column_count.max(column_end);
            for row in grid.iter_mut().take(row_end).skip(row_index) {
                if row.len() < column_end {
                    row.resize(column_end, None);
                }
                for slot in &mut row[column..column_end] {
                    *slot = Some(item.clone());
                }
            }
            cursors[row_index] = column_end;
        }
    }

    column_count = column_count.max(1);
    for row in &mut grid {
        row.resize(column_count, None);
    }

    let mut desired = vec![0.0f32; column_count];
    // Narrowest each column can be: its longest word plus padding (dompdf's min-width).
    let mut minimum = vec![0.0f32; column_count];
    // Half of the outer left and right collapsed borders, which dompdf keeps out of the columns.
    let mut collapsed_outer = [0.0f32; 2];
    let mut measured = HashSet::new();
    for row in &grid {
        for (column_index, cell) in row.iter().enumerate() {
            let Some(cell) = cell else { continue };
            if !measured.insert(cell.element.id()) {
                continue;
            }
            let cell_style = prepare_cell_style(
                cell,
                style,
                rules,
                table_background,
                table_border,
                table_padding,
                &mut cell_styles,
            );
            let text = cell.element.text().collect::<String>();
            let natural = cell_style
                .width_pt()
                .or_else(|| {
                    cell.element
                        .attr("width")
                        .and_then(parse_length)
                        .map(|length| {
                            length.resolve_with(cell_style.font_size, cell_style.px_scale)
                        })
                })
                .unwrap_or_else(|| collector.text_width(text.trim(), &cell_style));
            // Collapsed borders are shared, so each cell owns half of its left and right edge.
            let border_share = if spacing == 0.0 && style.border_collapse == BorderCollapse::Collapse { 0.5 } else { 1.0 };
            if let (Some(border), 0.5) = (&cell_style.border, border_share) {
                if column_index == 0 {
                    collapsed_outer[0] = collapsed_outer[0].max(border.side_width(3) / 2.0);
                }
                if column_index + cell.colspan >= column_count {
                    collapsed_outer[1] = collapsed_outer[1].max(border.side_width(1) / 2.0);
                }
            }
            let padding = cell_style.padding_left_pt() + cell_style.padding_right_pt()
                + border_share * cell_style.border.as_ref().map_or(0.0, |b| b.side_width(1) + b.side_width(3));
            let needed = natural + padding;
            if cell.colspan == 1 {
                let longest_word = text
                    .split_whitespace()
                    .map(|word| collector.text_width(word, &cell_style))
                    .fold(0.0f32, f32::max);
                desired[column_index] = desired[column_index].max(needed);
                minimum[column_index] = minimum[column_index].max(longest_word + padding);
            } else {
                // dompdf Cellmap: a spanning cell widens its columns evenly, only when together they are too narrow.
                let span = column_index..(column_index + cell.colspan).min(column_count);
                let current: f32 = desired[span.clone()].iter().sum();
                if needed > current {
                    let increment = (needed - current) / span.len() as f32;
                    for column in span {
                        desired[column] += increment;
                    }
                }
            }
        }
    }

    let column_specs = column_specifications(table, style, rules);
    for (column, spec) in column_specs.iter().enumerate().take(column_count) {
        if let Some(width) = spec {
            desired[column] = desired[column].max(*width);
        }
    }

    let available = (table_width
        - spacing * column_count.saturating_sub(1) as f32
        - collapsed_outer[0]
        - collapsed_outer[1])
        .max(1.0);
    let column_widths = if style.table_layout == TableLayout::Fixed {
        let mut widths = vec![0.0f32; column_count];
        for (column, cell) in grid.first().into_iter().flatten().flatten().enumerate() {
            let cell_style = prepare_cell_style(
                cell,
                style,
                rules,
                table_background,
                table_border,
                table_padding,
                &mut cell_styles,
            );
            let width = cell_style.width_pt().or_else(|| {
                cell.element
                    .attr("width")
                    .and_then(parse_length)
                    .map(|length| length.resolve_with(cell_style.font_size, cell_style.px_scale))
            });
            if let Some(width) = width {
                widths[column] = width.max(1.0);
            }
        }
        // In fixed layout a column's `<col>` width wins over the first row's cells.
        for (column, spec) in column_specs.iter().enumerate().take(column_count) {
            if let Some(width) = spec {
                widths[column] = width.max(1.0);
            }
        }
        let specified_total: f32 = widths.iter().sum();
        let remaining = (available - specified_total).max(0.0);
        let unspecified = widths.iter().filter(|width| **width == 0.0).count().max(1);
        widths
            .iter()
            .map(|width| {
                if *width > 0.0 {
                    *width
                } else {
                    (remaining / unspecified as f32).max(1.0)
                }
            })
            .collect::<Vec<_>>()
    } else {
        let desired_total: f32 = desired.iter().sum();
        let minimum_total: f32 = minimum.iter().sum();
        if desired_total <= 0.0 {
            vec![available / column_count as f32; column_count]
        } else if available < desired_total && available > minimum_total {
            // dompdf Table.php case 1: share the slack between min and max widths.
            let increment = available - minimum_total;
            let table_delta = desired_total - minimum_total;
            desired
                .iter()
                .zip(&minimum)
                .map(|(max, min)| min + increment * (max - min) / table_delta)
                .collect::<Vec<_>>()
        } else {
            desired
                .iter()
                .map(|width| (width / desired_total * available).max(1.0))
                .collect::<Vec<_>>()
        }
    };
    let table_space = style.margin_top_pt();
    let header_ptrs = rows
        .iter()
        .filter(|row| {
            row.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|ancestor| display_of(&ancestor) == Display::TableHeaderGroup)
                || display_of(row) == Display::TableHeaderGroup
        })
        .map(|row| row.value() as *const _ as usize)
        .collect::<HashSet<_>>();
    let mut header_row: Option<PreparedRow> = None;

    let mut previous_row_after = PageBreak::Auto;
    let mut pending_spans: Vec<(PreparedCell, usize, f32, usize)> = Vec::new();
    for row_index in 0..grid.len() {
        let row_style = &row_styles[row_index];
        let row_before = combined_page_break(previous_row_after, row_style.page_break_before);
        collector.check_forced_page_break("tr", row_before);
        collector
            .break_stack
            .push(BlockBreakState::from_style(&row_style, row_before));
        let mut prepared = PreparedRow {
            height: 0.0,
            cells: Vec::new(),
        };
        let mut visited = HashSet::new();
        let mut spanning = Vec::new();

        for column_index in 0..column_count {
            let Some(cell) = grid[row_index][column_index].clone() else {
                continue;
            };
            if cell.row != row_index || visited.contains(&(row_index, column_index)) {
                continue;
            }
            for target_row in row_index..(row_index + cell.rowspan).min(grid.len()) {
                for target_column in column_index..(column_index + cell.colspan).min(column_count) {
                    visited.insert((target_row, target_column));
                }
            }

            let cell_style = prepare_cell_style(
                &cell,
                style,
                rules,
                table_background,
                table_border,
                table_padding,
                &mut cell_styles,
            );
            let padding_left = cell_style.padding_left_pt();
            let padding_right = cell_style.padding_right_pt();
            let padding_top = cell_style.padding_top_pt();
            let padding_bottom = cell_style.padding_bottom_pt();
            let cell_width = cell_span_width(&column_widths, spacing, column_index, cell.colspan);
            // A collapsed cell's content box loses half of its left and right borders.
            let collapsed_sides = match (&cell_style.border, style.border_collapse) {
                (Some(border), BorderCollapse::Collapse) => (border.side_width(1) + border.side_width(3)) / 2.0,
                _ => 0.0,
            };
            let content_width = (cell_width - padding_left - padding_right - collapsed_sides).max(1.0);

            let saved_max = collector.max_width;
            let saved_page_height = collector.page_height;
            let saved_cursor = collector.cursor;
            let saved_align = collector.align;
            let saved_pending = collector.pending_before;
            let saved_pending_after = collector.pending_after;
            let saved_block = collector.block.clone();
            let saved_stack_len = collector.style_stack.len();
            let saved_pages = collector.pages.len();
            let saved_anchors = collector.anchors.len();
            let saved_bookmarks = collector.bookmarks.len();
            let saved_break_stack = collector.break_stack.clone();

            collector.page_height = f32::MAX;
            collector.cursor = 0.0;
            // Cell lines are laid out from zero and moved to the cell box later, which
            // already includes the table's offset.
            let saved_offset_x = std::mem::replace(&mut collector.offset_x, 0.0);
            collector.new_page();
            // new_page resets max_width to the page width, so the cell width is set after it.
            collector.max_width = content_width;
            collector.align = cell_style.text_align;
            collector.pending_before = 0.0;
            // The margin before the table belongs to the table, not to the cell text.
            collector.pending_after = 0.0;
            collector.block = BlockStyle::default();

            collector.suppress_breaks += 1;
            for child in cell.element.children() {
                if let Some(child_element) = ElementRef::wrap(child) {
                    walk(
                        child_element,
                        &cell_style,
                        rules,
                        collector,
                        PageBreak::Auto,
                    );
                } else if let Some(text) = child.value().as_text() {
                    collector.push_text(text, &cell_style);
                }
            }
            collector.flush_line();
            collector.suppress_breaks -= 1;
            collector.offset_x = saved_offset_x;

            let mut lines = collector.pages.pop().expect("cell page").lines;
            for line in &mut lines {
                line.background = None;
                line.background_image = None;
                line.border = None;
                line.outline = None;
                line.background_width = None;
                line.opacity *= cell_style.opacity;
                line.border_radius = cell_style.border_radius;
            }
            collector.pages.truncate(saved_pages);
            collector.anchors.truncate(saved_anchors);
            collector.bookmarks.truncate(saved_bookmarks);
            collector.style_stack.truncate(saved_stack_len);
            collector.break_stack = saved_break_stack;
            collector.max_width = saved_max;
            collector.page_height = saved_page_height;
            collector.cursor = saved_cursor;
            collector.align = saved_align;
            collector.pending_before = saved_pending;
            collector.pending_after = saved_pending_after;
            collector.block = saved_block;

            let content_height = lines
                .iter()
                .map(|line| line.space_before + line.height + line.space_after)
                .sum::<f32>();
            // dompdf places collapsed cell text one top border below the row top, and that border adds to the row height.
            let (collapsed_top, collapsed_left) = match (&cell_style.border, style.border_collapse) {
                (Some(border), BorderCollapse::Collapse) => (border.side_width(0), border.side_width(3)),
                _ => (0.0, 0.0),
            };
            let prepared_cell = PreparedCell {
                column: column_index,
                colspan: cell.colspan,
                style: cell_style,
                lines,
                collapsed_top,
                collapsed_left,
            };
            let last_row = (row_index + cell.rowspan).min(grid.len()) - 1;
            if last_row > row_index {
                // shortcut: a rowspan cell taller than its rows overflows them, instead of growing the last row.
                spanning.push((prepared_cell, last_row));
            } else {
                prepared.height = prepared
                    .height
                    .max(content_height + padding_top + padding_bottom + collapsed_top);
                prepared.cells.push(prepared_cell);
            }
        }

        let is_header = header_ptrs.contains(&(rows[row_index].value() as *const _ as usize));
        let space_before = if row_index == 0 { table_space } else { 0.0 };
        if let Some(header) = &header_row
            && !is_header
            && !collector.page_is_empty()
            && collector.cursor + space_before + prepared.height > collector.page_height
            && collector.page_break_allowed()
        {
            // The row moves to a new page; the header repeats at the top of that page.
            collector.break_for_overflow();
            let header_top = collector.reserve(header.height, 0.0);
            emit_prepared_row(collector, header, header_top, &column_widths, spacing);
        }

        let row_top = collector.reserve(prepared.height, space_before);
        emit_prepared_row(collector, &prepared, row_top, &column_widths, spacing);
        // Rowspan cells are drawn once, over all their rows, when the last one is placed.
        let page = collector.pages.len();
        for (cell, last_row) in spanning {
            pending_spans.push((cell, last_row, row_top, page));
        }
        for span in &mut pending_spans {
            if span.3 != page {
                // shortcut: a rowspan cut by a page break restarts on the new page, its earlier part stays empty.
                (span.2, span.3) = (row_top, page);
            }
        }
        let (finished, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut pending_spans)
            .into_iter()
            .partition(|span| span.1 <= row_index);
        pending_spans = waiting;
        for (cell, _, top, _) in finished {
            let span_row = PreparedRow {
                height: row_top + prepared.height - top,
                cells: vec![cell],
            };
            emit_prepared_row(collector, &span_row, top, &column_widths, spacing);
        }
        if spacing > 0.0 {
            collector.cursor += spacing;
        }
        if is_header && header_row.is_none() {
            header_row = Some(prepared);
        }
        collector.break_stack.pop();
        previous_row_after = row_style.page_break_after;
    }
    collector.break_stack.pop();
    if let (Some(caption), Some(caption_style)) = (&caption, &caption_style)
        && caption_style.caption_side == CaptionSide::Bottom
    {
        emit_table_caption(caption, caption_style, collector);
    }
}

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
