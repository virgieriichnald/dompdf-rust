use super::*;

impl Collector {
    pub(in crate::layout) fn font_id(&self, style: &Style) -> FontId {
        let family = style
            .font_family
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches(|ch| ch == '"' || ch == '\'')
            .to_ascii_lowercase();

        let kind = FontKind::from_style(style);
        let bold = style.bold;
        let italic = style.italic;

        self.fonts
            .iter()
            .position(|font| {
                font.family.eq_ignore_ascii_case(&family)
                    && font.bold == bold
                    && font.italic == italic
            })
            .or_else(|| {
                self.fonts
                    .iter()
                    .position(|font| font.family.eq_ignore_ascii_case(&family))
            })
            .or_else(|| {
                if self.pdf_a {
                    self.fonts
                        .iter()
                        .position(|font| font.bold == bold && font.italic == italic)
                } else {
                    None
                }
            })
            .map(FontId::Embedded)
            .unwrap_or(FontId::Builtin(kind))
    }

    pub(in crate::layout) fn transform_text(&self, text: &str, style: &Style) -> String {
        match style.text_transform {
            TextTransform::None => text.to_string(),
            TextTransform::Uppercase => text.chars().flat_map(char::to_uppercase).collect(),
            TextTransform::Lowercase => text.chars().flat_map(char::to_lowercase).collect(),
            TextTransform::Capitalize => {
                let mut output = String::new();
                let mut start = true;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        output.push(ch);
                        start = true;
                    } else if start {
                        output.extend(ch.to_uppercase());
                        start = false;
                    } else {
                        output.extend(ch.to_lowercase());
                    }
                }
                output
            }
        }
    }

    /// (ascent, descent) in em for the font `style` resolves to. Descent is negative.
    pub(in crate::layout) fn font_vertical_metrics(&self, style: &Style) -> (f32, f32) {
        match self.font_id(style) {
            FontId::Builtin(kind) => builtin_vertical_metrics(kind),
            FontId::Embedded(index) => {
                let font = &self.fonts[index];
                (font.ascent, font.descent)
            }
        }
    }

    /// dompdf line box height for text: line-height * fontHeightRatio * (ascent - descent) * size.
    pub(in crate::layout) fn text_line_height(&self, style: &Style) -> f32 {
        let (ascent, descent) = self.font_vertical_metrics(style);
        style.line_height * self.font_height_ratio * (ascent - descent) * style.font_size
    }

    /// Distance from the baseline to the bottom of the line box, in points.
    pub(in crate::layout) fn text_descent(&self, style: &Style) -> f32 {
        let (_, descent) = self.font_vertical_metrics(style);
        -descent * self.font_height_ratio * style.font_size
    }

    pub(in crate::layout) fn text_width(&self, text: &str, style: &Style) -> f32 {
        let spacing = style.letter_spacing_pt();
        measure(text, style.font_size, self.font_id(style), &self.fonts)
            + spacing * text.chars().count() as f32
    }

    pub(in crate::layout) fn space_width(&self, style: &Style) -> f32 {
        self.text_width(" ", style) + style.word_spacing_pt()
    }

    pub(in crate::layout) fn prepare_line(&mut self, line_height: f32) {
        if !self.current.is_empty() {
            return;
        }
        let top = self.cursor + self.offset_y + self.pending_before;
        let base_left = self.pending_indent + self.offset_x;
        let mut left = 0.0f32;
        let mut right = self.block.content_width.unwrap_or(self.max_width);
        for float in &self.floats {
            if top < float.bottom + float.margin_bottom
                && top + line_height > float.top - float.margin_top
            {
                match float.side {
                    Float::Left => {
                        left = left.max(float.left + float.width + float.margin_right - base_left);
                    }
                    Float::Right => {
                        right = right.min(float.left - float.margin_left - base_left);
                    }
                    Float::None => {}
                }
            }
        }
        self.float_indent = left.max(0.0);
        self.line_max_width = (right - left).max(self.max_width * 0.2).max(1.0);
    }

    pub(in crate::layout) fn push_text(&mut self, text: &str, style: &Style) {
        self.ensure_bundled_font(&style.font_family);
        let transformed = self.transform_text(text, style);
        let text = transformed.as_str();
        match style.white_space {
            WhiteSpace::Pre => self.push_text_pre(text, style),
            WhiteSpace::PreWrap => self.push_text_pre_wrap(text, style),
            WhiteSpace::PreLine => {
                // Newlines break the line; spaces collapse as in normal text.
                for (index, segment) in text.split('\n').enumerate() {
                    if index > 0 {
                        self.flush_line();
                    }
                    self.push_text_words(segment, style);
                }
            }
            WhiteSpace::Normal | WhiteSpace::Nowrap => self.push_text_words(text, style),
        }
    }

    pub(in crate::layout) fn push_text_words(&mut self, text: &str, style: &Style) {
        let space_width = self.space_width(style);
        let wrap = style.white_space != WhiteSpace::Nowrap;

        let line_height = self.text_line_height(style);
        for word in text.split_whitespace() {
            self.prepare_line(line_height);
            if word.contains(SOFT_HYPHEN) {
                self.push_soft_hyphen_word(word, style, line_height, wrap, space_width);
                self.height = self.height.max(self.text_line_height(style));
                continue;
            }
            let pieces = if style.small_caps {
                small_caps_pieces(word, style)
            } else {
                Vec::new()
            };
            let word_width = if pieces.is_empty() {
                self.text_width(word, style)
            } else {
                pieces
                    .iter()
                    .map(|(piece, piece_style)| self.text_width(piece, piece_style))
                    .sum()
            };
            let extra = if self.current.is_empty() {
                0.0
            } else {
                space_width
            };

            if wrap
                && !self.current.is_empty()
                && self.width + extra + word_width > self.line_max_width
            {
                self.flush_line();
                self.prepare_line(line_height);
            }

            if !self.current.is_empty() {
                self.push_run(" ", style, space_width);
            }

            let breakable = matches!(
                style.word_break,
                WordBreak::BreakWord | WordBreak::Anywhere | WordBreak::BreakAll
            );
            if wrap && breakable && self.width + word_width > self.line_max_width {
                self.push_wrapped_word(word, style, line_height);
            } else if pieces.is_empty() {
                self.push_run(word, style, word_width);
            } else {
                for (piece, piece_style) in &pieces {
                    let width = self.text_width(piece, piece_style);
                    self.push_run(piece, piece_style, width);
                }
            }
            self.height = self.height.max(self.text_line_height(style));
        }
    }

    /// Lays out a word containing soft hyphens. The hyphens render as nothing
    /// unless the word breaks at one, in which case the part before it ends the
    /// line with a visible `-`.
    pub(in crate::layout) fn push_soft_hyphen_word(
        &mut self,
        word: &str,
        style: &Style,
        line_height: f32,
        wrap: bool,
        space_width: f32,
    ) {
        let mut rest = word.to_string();
        let mut needs_space = !self.current.is_empty();
        loop {
            let visible = rest.replace(SOFT_HYPHEN, "");
            let space = if needs_space { space_width } else { 0.0 };
            let fits = !wrap
                || self.width + space + self.text_width(&visible, style) <= self.line_max_width;
            if fits {
                if needs_space {
                    self.push_run(" ", style, space_width);
                }
                let width = self.text_width(&visible, style);
                self.push_run(&visible, style, width);
                return;
            }

            let mut best: Option<(usize, String)> = None;
            for (index, _) in rest.match_indices(SOFT_HYPHEN) {
                let candidate = format!("{}-", rest[..index].replace(SOFT_HYPHEN, ""));
                let candidate_width = self.text_width(&candidate, style);
                if self.width + space + candidate_width <= self.line_max_width {
                    best = Some((index + SOFT_HYPHEN.len_utf8(), candidate));
                }
            }

            if best.is_none() {
                if !self.current.is_empty() {
                    // No break fits after the existing text: start a new line and retry.
                    self.flush_line();
                    self.prepare_line(line_height);
                    needs_space = false;
                    continue;
                }
                // Nothing fits even on an empty line: break at the first hyphenation point.
                if let Some(index) = rest.find(SOFT_HYPHEN) {
                    let head = rest[..index].replace(SOFT_HYPHEN, "");
                    best = Some((index + SOFT_HYPHEN.len_utf8(), format!("{head}-")));
                }
            }

            match best {
                Some((after, candidate)) => {
                    if needs_space {
                        self.push_run(" ", style, space_width);
                    }
                    let width = self.text_width(&candidate, style);
                    self.push_run(&candidate, style, width);
                    self.flush_line();
                    self.prepare_line(line_height);
                    rest = rest[after..].to_string();
                    needs_space = false;
                    if rest.is_empty() {
                        return;
                    }
                }
                None => {
                    let width = self.text_width(&visible, style);
                    self.push_run(&visible, style, width);
                    return;
                }
            }
        }
    }

    pub(in crate::layout) fn push_wrapped_word(
        &mut self,
        word: &str,
        style: &Style,
        line_height: f32,
    ) {
        let mut chunk = String::new();
        for ch in word.chars() {
            chunk.push(ch);
            let width = self.text_width(&chunk, style);
            if self.width + width > self.line_max_width && chunk.chars().count() > 1 {
                chunk.pop();
                let width = self.text_width(&chunk, style);
                self.push_run(&chunk, style, width);
                self.flush_line();
                self.prepare_line(line_height);
                chunk.clear();
                chunk.push(ch);
            }
        }
        if !chunk.is_empty() {
            let width = self.text_width(&chunk, style);
            self.push_run(&chunk, style, width);
        }
    }

    /// `white-space: pre-wrap`: spaces and newlines are kept, and lines wrap at word ends.
    pub(in crate::layout) fn push_text_pre_wrap(&mut self, text: &str, style: &Style) {
        let space_width = self.space_width(style);
        let line_height = self.text_line_height(style);
        for (index, segment) in text.split('\n').enumerate() {
            if index > 0 {
                self.flush_line();
            }
            let segment = segment.replace('\t', " ");
            for (word_index, word) in segment.split(' ').enumerate() {
                if word_index > 0 {
                    self.prepare_line(line_height);
                    self.push_run(" ", style, space_width);
                }
                if word.is_empty() {
                    continue;
                }
                let width = self.text_width(word, style);
                self.prepare_line(line_height);
                if !self.current.is_empty() && self.width + width > self.line_max_width {
                    self.flush_line();
                    self.prepare_line(line_height);
                }
                self.push_run(word, style, width);
            }
        }
        self.height = self.height.max(line_height);
    }

    pub(in crate::layout) fn push_text_pre(&mut self, text: &str, style: &Style) {
        let transformed = self.transform_text(text, style);
        let text = transformed.as_str();
        let space_width = self.space_width(style);
        let mut word = String::new();

        for ch in text.chars() {
            if ch == '\n' {
                self.push_pre_word(&word, style);
                word.clear();
                self.flush_line();
                continue;
            }
            if ch.is_whitespace() {
                self.push_pre_word(&word, style);
                word.clear();
                self.push_run(" ", style, space_width);
            } else {
                word.push(ch);
            }
        }
        self.push_pre_word(&word, style);
        self.height = self.height.max(self.text_line_height(style));
    }

    pub(in crate::layout) fn push_pre_word(&mut self, word: &str, style: &Style) {
        if !word.is_empty() {
            let width = self.text_width(word, style);
            self.push_run(word, style, width);
        }
    }

    pub(in crate::layout) fn push_run(&mut self, text: &str, style: &Style, width: f32) {
        self.current.push(InlineItem::Text(Run {
            text: text.to_string(),
            font: self.font_id(style),
            size: style.font_size,
            color: style.color,
            alpha: style.color_alpha,
            text_shadow: style.text_shadow.clone(),
            underline: style.underline,
            overline: style.overline,
            line_through: style.line_through,
            link: self.link.clone(),
            spacing: style.letter_spacing_pt(),
            width,
            rise: style.baseline_shift,
            descent: self.text_descent(style),
            visible: !style.visibility_hidden,
        }));
        // A raised or lowered run needs room, so the line grows by its rise.
        self.height = self
            .height
            .max(self.text_line_height(style) + style.baseline_shift.abs());
        self.width += width;
    }
}
