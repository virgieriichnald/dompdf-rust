use super::*;

impl Collector {
    pub(in crate::layout) fn push_line(&mut self, mut line: Line) {
        self.flush_pending_after();
        if line.background.is_none() {
            line.background = self.block.background;
            line.background_alpha = self.block.background_alpha;
        }
        if line.background_image.is_none() {
            line.background_image = self.block.background_image;
            line.background_repeat = self.block.background_repeat;
            line.background_size = self.block.background_size;
            line.background_attachment = self.block.background_attachment;
            line.background_clip = self.block.background_clip;
            line.background_origin = self.block.background_origin;
            line.background_position_x = self.block.background_position_x;
            line.background_position_y = self.block.background_position_y;
            line.background_position_x_is_length = self.block.background_position_x_is_length;
            line.background_position_y_is_length = self.block.background_position_y_is_length;
            line.padding_top = self.block.padding_top;
            line.padding_right = self.block.padding_right;
            line.padding_bottom = self.block.padding_bottom;
            line.padding_left = self.block.padding_left;
        }
        if line.border.is_none() {
            line.border = self.block.border;
        }
        if line.box_shadow.is_empty() {
            line.box_shadow = self.block.box_shadow.clone();
        }
        if line.outline.is_none() {
            line.outline = self.block.outline;
        }
        line.opacity *= self.block.opacity;
        if line.border_radius.iter().all(|radius| *radius == 0.0) {
            line.border_radius = self.block.border_radius;
        }
        if self.block.hidden {
            line.visible = false;
        }
        if line.background_width.is_none()
            && (self.block.background.is_some()
                || self.block.background_image.is_some()
                || self.block.border.is_some())
        {
            let border_extra = self
                .block
                .border
                .map(|border| {
                    (border.side_width(3))
                        + (border.side_width(1))
                })
                .unwrap_or(0.0);
            let padding_extra = self.block.padding_left + self.block.padding_right + border_extra;
            // `max_width` already excludes margins, border and padding, so an
            // auto-width block's border box is the content plus those sides.
            let width = self
                .block
                .content_width
                .map(|width| width + padding_extra)
                .unwrap_or(self.max_width + padding_extra);
            line.background_width = Some(width);
        }
        if line.links.is_empty() {
            line.links = collect_links(&line.items);
        }
        self.pages.last_mut().expect("page exists").lines.push(line);
        for state in &mut self.break_stack {
            state.lines_on_page += 1;
            state.widows_remaining = state.widows_remaining.saturating_sub(1);
        }
        self.page_full = false;
    }

    pub(in crate::layout) fn emit_line(&mut self, mut line: Line) {
        self.flush_pending_after();
        let needed = line.space_before + line.height + line.space_after;
        if self.cursor + needed > self.page_height
            && !self.page_is_empty()
            && self.page_break_allowed()
        {
            self.break_for_overflow();
            line.space_before = 0.0;
        }

        self.cursor += line.space_before;
        line.top = self.cursor + self.offset_y;
        line.left = self.pending_indent + self.offset_x + self.float_indent;
        self.pending_indent = 0.0;
        self.float_indent = 0.0;
        self.line_max_width = self.max_width;
        self.cursor += line.height + line.space_after;
        self.push_line(line);
    }

    pub(in crate::layout) fn reserve(&mut self, height: f32, space_before: f32) -> f32 {
        self.flush_pending_after();
        if self.cursor + space_before + height > self.page_height
            && !self.page_is_empty()
            && self.page_break_allowed()
        {
            self.break_for_overflow();
        }
        self.cursor += space_before;
        let top = self.cursor;
        self.cursor += height;
        top
    }

    pub(in crate::layout) fn flush_line(&mut self) {
        if self.current.is_empty() {
            return;
        }

        let line = Line {
            items: visual_order(std::mem::take(&mut self.current), self.block.rtl),
            width: self.width,
            height: self.height,
            space_before: self.pending_before,
            space_after: 0.0,
            top: 0.0,
            left: 0.0,
            align: self.align,
            background: None,
            background_alpha: 1.0,
            background_image: None,
            background_repeat: BackgroundRepeat::Repeat,
            background_size: BackgroundSize::Auto,
            background_attachment: BackgroundAttachment::Scroll,
            background_clip: BackgroundBox::BorderBox,
            background_origin: BackgroundBox::PaddingBox,
            background_position_x: 0.0,
            background_position_y: 0.0,
            background_position_x_is_length: false,
            background_position_y_is_length: false,
            background_width: None,
            border: None,
            box_shadow: Vec::new(),
            outline: None,
            padding_top: 0.0,
            padding_right: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            opacity: 1.0,
            border_radius: [0.0; 4],
            links: Vec::new(),
            struct_role: self.struct_role,
            text_inset: self.block.inset_left,
            align_width: Some(self.block.content_width.unwrap_or(self.max_width)),
            visible: !self.block.hidden,
            effects: Vec::new(),
        };

        self.width = 0.0;
        self.height = 0.0;
        self.pending_before = 0.0;
        self.emit_line(line);
    }
}
