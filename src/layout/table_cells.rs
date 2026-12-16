use super::*;

#[derive(Clone)]
pub(super) struct TableCell<'a> {
    pub(super) element: ElementRef<'a>,
    pub(super) colspan: usize,
    pub(super) rowspan: usize,
    /// Row the cell starts in; later rows of a rowspan only hold its place.
    pub(super) row: usize,
}

#[derive(Clone)]
pub(super) struct PreparedCell {
    pub(super) column: usize,
    pub(super) colspan: usize,
    pub(super) style: Style,
    pub(super) lines: Vec<Line>,
    // Collapsed top and left border widths, which dompdf adds before the cell text.
    pub(super) collapsed_top: f32,
    pub(super) collapsed_left: f32,
}

#[derive(Clone)]
pub(super) struct PreparedRow {
    pub(super) height: f32,
    pub(super) cells: Vec<PreparedCell>,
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

pub(super) fn emit_table_caption(
    caption: &ElementRef<'_>,
    style: &Style,
    collector: &mut Collector,
) {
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
            (row.height - content_height - padding_top - padding_bottom - cell.collapsed_top)
                .max(0.0);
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
pub(super) fn column_element_width(
    element: &ElementRef,
    style: &Style,
    rules: &[Rule],
) -> Option<f32> {
    let element_style = style_for(element, style, rules);
    element_style.width_pt().or_else(|| {
        element
            .attr("width")
            .and_then(|value| parse_dimension(value, element_style.px_scale))
    })
}

/// One entry per table column from `<col>` and `<colgroup>`. A `span` repeats the
/// width for each column it covers. `None` means the column has no `<col>` width.
pub(super) fn column_specifications(
    table: &ElementRef,
    style: &Style,
    rules: &[Rule],
) -> Vec<Option<f32>> {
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
