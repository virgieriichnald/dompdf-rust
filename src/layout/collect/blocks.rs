use super::*;

impl Collector {
    pub(in crate::layout) fn start_block(&mut self, style: &Style, break_before: PageBreak) {
        // The enclosing block's content box is where this block's margin starts.
        let parent_inset = self.block.inset_left;
        let previous_bottom = if self.current.is_empty() {
            std::mem::replace(&mut self.pending_after, 0.0)
        } else {
            0.0
        };
        self.flush_line();
        let mut used_top = collapse_margin(previous_bottom, style.margin_top_pt());
        if self.block.top_collapsible {
            self.pending_before -= self.block.margin_top;
            used_top = collapse_margin(self.block.margin_top, used_top);
        }
        self.pending_before += used_top;
        let [border_top, border_right, _, border_left] = border_widths(style);
        let padding_top = style.padding_top_pt();
        let padding_left = style.padding_left_pt();
        let padding_right = style.padding_right_pt();
        self.pending_before += border_top + padding_top;
        self.block.top_collapsible = false;
        self.break_stack
            .push(BlockBreakState::from_style(style, break_before));
        self.style_stack.push(self.block.clone());
        self.block.cursor_start = self.cursor;
        self.block.content_width = style.width_pt();
        self.block.start = (
            self.pages.len().saturating_sub(1),
            self.pages.last().map_or(0, |page| page.lines.len()),
        );
        let mut reset_names = Vec::new();
        for (name, value) in &style.counter_reset {
            self.counters.entry(name.clone()).or_default().push(*value);
            if !reset_names.contains(name) {
                reset_names.push(name.clone());
            }
        }
        for (name, value) in &style.counter_set {
            let values = self.counters.entry(name.clone()).or_default();
            if let Some(last) = values.last_mut() {
                *last = *value;
            } else {
                values.push(*value);
            }
            if !reset_names.contains(name) {
                reset_names.push(name.clone());
            }
        }
        increment_counter(&mut self.counters, style);
        self.reset_stack.push(reset_names);
        self.offset_stack.push((self.offset_x, self.offset_y));
        self.offset_x += parent_inset + style.margin_left_pt();
        if style.position == Position::Relative {
            let dx = if let Some(left) = style.offset_left {
                left.resolve_with(style.font_size, style.px_scale)
            } else {
                style
                    .offset_right
                    .map(|right| -right.resolve_with(style.font_size, style.px_scale))
                    .unwrap_or(0.0)
            };
            let dy = if let Some(top) = style.offset_top {
                top.resolve_with(style.font_size, style.px_scale)
            } else {
                style
                    .offset_bottom
                    .map(|bottom| -bottom.resolve_with(style.font_size, style.px_scale))
                    .unwrap_or(0.0)
            };
            self.offset_x += dx;
            self.offset_y += dy;
        }
        // Background, border and outline belong to this block only: reset them
        // from the style so children do not inherit the parent's painting.
        self.block.background = style.background;
        self.block.background_alpha = style.background_alpha;
        self.block.background_image = style
            .background_image
            .as_deref()
            .and_then(|url| self.load_image_index(url));
        self.block.border = style.border;
        self.block.hidden = style.visibility_hidden;
        self.block.rtl = style.rtl;
        self.block.overflow_hidden = style.overflow_hidden;
        self.block.transform = style.transform.clone();
        self.block.transform_origin = style.transform_origin;
        self.block.font_size = style.font_size;
        self.block.px_scale = style.px_scale;
        self.block.inset_left = border_left + padding_left;
        self.block.box_left = self.offset_x;
        self.block.box_top =
            self.cursor + self.offset_y + self.pending_before - border_top - padding_top;
        self.block.saved_align = self.align;
        self.block.saved_max_width = self.max_width;
        let horizontal_extra = border_left + border_right + padding_left + padding_right;
        self.max_width = match style.width_pt() {
            Some(width) => width,
            None => (self.max_width
                - style.margin_left_pt()
                - style.margin_right_pt()
                - horizontal_extra)
                .max(1.0),
        };
        self.block.box_width = self.max_width + horizontal_extra;
        self.block.background_repeat = style.background_repeat;
        self.block.background_size = style.background_size;
        self.block.background_attachment = style.background_attachment;
        self.block.background_clip = style.background_clip;
        self.block.background_origin = style.background_origin;
        self.block.background_position_x = style.background_position_x;
        self.block.background_position_y = style.background_position_y;
        self.block.background_position_x_is_length = style.background_position_x_is_length;
        self.block.background_position_y_is_length = style.background_position_y_is_length;
        self.block.padding_top = style.padding_top_pt();
        self.block.padding_right = style.padding_right_pt();
        self.block.padding_bottom = style.padding_bottom_pt();
        self.block.padding_left = style.padding_left_pt();
        self.block.box_shadow = style.box_shadow.clone();
        self.block.outline = style.outline;
        self.block.opacity *= style.opacity;
        self.block.border_radius = style.border_radius;
        let in_flow = !matches!(style.position, Position::Absolute | Position::Fixed)
            && style.float == Float::None;
        let no_top_border = !style
            .border
            .as_ref()
            .is_some_and(|border| border.side_width(0) > 0.0);
        let no_bottom_border = !style
            .border
            .as_ref()
            .is_some_and(|border| border.side_width(2) > 0.0);
        self.block.margin_top = used_top;
        self.block.margin_bottom = 0.0;
        self.block.top_collapsible = in_flow && style.padding_top_pt() == 0.0 && no_top_border;
        self.block.bottom_collapsible =
            in_flow && style.padding_bottom_pt() == 0.0 && no_bottom_border;
        self.pending_indent = style.text_indent_pt();
        // With no `text-align`, right-to-left text starts on the right.
        self.align = if style.rtl && style.text_align == TextAlign::Left {
            TextAlign::Right
        } else {
            style.text_align
        };
    }

    pub(in crate::layout) fn end_block(&mut self, style: &Style) {
        self.flush_line();
        if let Some(target) = style.height_pt() {
            let used = (self.cursor - self.block.cursor_start).max(0.0);
            if target > used {
                let extra = target - used;
                if let Some(last) = self.pages.last_mut().and_then(|page| page.lines.last_mut()) {
                    last.space_after = last.space_after.max(extra);
                }
                self.cursor += extra;
            }
        }
        let [_, _, border_bottom, _] = border_widths(style);
        let padding_bottom = style.padding_bottom_pt();
        let bottom_extra = border_bottom + padding_bottom;
        if bottom_extra > 0.0 {
            self.cursor += bottom_extra;
        }
        self.trim_block_border_edges(style);
        self.apply_block_effects(style);
        let margin = style.margin_bottom_pt();
        if self.block.bottom_collapsible {
            self.pending_after = collapse_margin(self.pending_after, margin);
        } else {
            self.flush_pending_after();
            self.pending_after = margin;
        }
        self.break_stack.pop();
        self.align = self.block.saved_align;
        self.max_width = self.block.saved_max_width;
        if let Some(block) = self.style_stack.pop() {
            self.block = block;
        }
        if let Some(names) = self.reset_stack.pop() {
            for name in names {
                if let Some(values) = self.counters.get_mut(&name) {
                    values.pop();
                    if values.is_empty() {
                        self.counters.remove(&name);
                    }
                }
            }
        }
        if let Some((x, y)) = self.offset_stack.pop() {
            self.offset_x = x;
            self.offset_y = y;
        }
    }

    /// A block border is one box, so only the block's first line draws its top edge and
    /// only its last line draws its bottom edge. Lines in between keep the side borders.
    pub(in crate::layout) fn trim_block_border_edges(&mut self, style: &Style) {
        let Some(border) = style.border else {
            return;
        };
        let (start_page, start_line) = self.block.start;
        let mut bordered: Vec<(usize, usize)> = Vec::new();
        for (page_index, page) in self.pages.iter().enumerate().skip(start_page) {
            let skip = if page_index == start_page {
                start_line
            } else {
                0
            };
            for (line_index, line) in page.lines.iter().enumerate().skip(skip) {
                if line.border == Some(border) {
                    bordered.push((page_index, line_index));
                }
            }
        }
        let count = bordered.len();
        for (index, (page_index, line_index)) in bordered.into_iter().enumerate() {
            let line = &mut self.pages[page_index].lines[line_index];
            if let Some(line_border) = line.border.as_mut() {
                if index != 0 {
                    line_border.top = false;
                }
                if index + 1 != count {
                    line_border.bottom = false;
                }
            }
        }
    }

    /// Attaches `transform` and `overflow: hidden` to every line emitted since the
    /// block started. Called before the block's state is popped.
    pub(in crate::layout) fn apply_block_effects(&mut self, style: &Style) {
        let has_transform = !self.block.transform.is_empty();
        let clips = self.block.overflow_hidden;
        if !has_transform && !clips {
            return;
        }

        let left = self.block.box_left;
        let top = self.block.box_top;
        let width = self.block.box_width;
        let height = match style.height_pt() {
            Some(content) => {
                let [border_top, _, border_bottom, _] = border_widths(style);
                content
                    + border_top
                    + border_bottom
                    + style.padding_top_pt()
                    + style.padding_bottom_pt()
            }
            None => (self.cursor + self.offset_y - top).max(0.0),
        };

        let font_size = self.block.font_size;
        let px_scale = self.block.px_scale;
        let mut prefix = Vec::new();
        if has_transform {
            let matrix =
                transform_matrix(&self.block.transform, width, height, font_size, px_scale);
            let origin = self.block.transform_origin;
            let origin_x = origin[0].resolve_with_size(font_size, width, px_scale);
            let origin_y = origin[1].resolve_with_size(font_size, height, px_scale);
            prefix.push(Effect::Transform {
                origin: [left + origin_x, top + origin_y],
                matrix,
            });
        }
        if clips {
            prefix.push(Effect::Clip {
                left,
                top,
                width,
                height,
            });
        }

        let (start_page, start_line) = self.block.start;
        for (index, page) in self.pages.iter_mut().enumerate().skip(start_page) {
            let skip = if index == start_page { start_line } else { 0 };
            for line in page.lines.iter_mut().skip(skip) {
                line.effects.splice(0..0, prefix.iter().cloned());
            }
        }
    }
}
