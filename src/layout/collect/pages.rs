use super::*;

impl Collector {
    pub(in crate::layout) fn new(
        geometry: PageGeometry,
        base: &Path,
        px_scale: f32,
        image_byte_limit: Option<usize>,
        policy: ResourcePolicy,
        page_rules: PageRules,
        counter_styles: Vec<CounterStyle>,
    ) -> Self {
        let content_width = geometry.content_width();
        let content_height = geometry.content_height();
        Self {
            pages: vec![Page {
                lines: Vec::new(),
                overlays: Vec::new(),
                geometry,
            }],
            fixed_overlays: Vec::new(),
            font_height_ratio: 1.1,
            depth: 0,
            anchors: Vec::new(),
            bookmarks: Vec::new(),
            current: Vec::new(),
            width: 0.0,
            height: 0.0,
            default_geometry: geometry,
            page_rules,
            page_name: None,
            pending_before: 0.0,
            pending_after: 0.0,
            pending_indent: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            offset_stack: Vec::new(),
            float_left_bottom: 0.0,
            float_right_bottom: 0.0,
            floats: Vec::new(),
            float_indent: 0.0,
            line_max_width: content_width,
            align: TextAlign::Left,
            max_width: content_width,
            page_height: content_height,
            cursor: 0.0,
            base: base.to_path_buf(),
            images: Vec::new(),
            image_cache: HashMap::new(),
            fonts: Vec::new(),
            font_cache: HashMap::new(),
            counter_styles,
            block: BlockStyle::default(),
            style_stack: Vec::new(),
            link: None,
            lists: Vec::new(),
            struct_role: StructureRole::Paragraph,
            form_count: 0,
            counters: HashMap::new(),
            reset_stack: Vec::new(),
            break_stack: Vec::new(),
            page_full: false,
            suppress_breaks: 0,
            px_scale,
            image_byte_limit,
            policy,
            pdf_a: false,
        }
    }

    pub(in crate::layout) fn geometry_for(&self, index: usize) -> PageGeometry {
        let rule = self.page_rules.for_index(index, self.page_name.as_deref());
        let margins = rule.margins(self.default_geometry.margin_top);
        PageGeometry {
            width: rule.width.unwrap_or(self.default_geometry.width),
            height: rule.height.unwrap_or(self.default_geometry.height),
            margin_top: margins[0],
            margin_right: margins[1],
            margin_bottom: margins[2],
            margin_left: margins[3],
        }
    }

    pub(in crate::layout) fn apply_geometry(&mut self, geometry: PageGeometry) {
        self.max_width = geometry.content_width();
        self.page_height = geometry.content_height();
        if self.current.is_empty() {
            self.line_max_width = self.max_width;
        }
    }

    pub(in crate::layout) fn flush_pending_after(&mut self) {
        let margin = self.pending_after;
        if margin == 0.0 {
            return;
        }
        self.pending_after = 0.0;
        self.cursor += margin;
        if let Some(last) = self.pages.last_mut().and_then(|page| page.lines.last_mut()) {
            last.space_after += margin;
        }
    }

    pub(in crate::layout) fn new_page(&mut self) {
        let index = self.pages.len();
        let geometry = self.geometry_for(index);
        self.pages.push(Page {
            lines: Vec::new(),
            overlays: Vec::new(),
            geometry,
        });
        self.apply_geometry(geometry);
        self.cursor = 0.0;
        self.float_left_bottom = 0.0;
        self.float_right_bottom = 0.0;
        self.floats.clear();
        self.line_max_width = self.max_width;
        for state in &mut self.break_stack {
            state.lines_on_page = 0;
            state.widows_remaining = 0;
        }
    }

    pub(in crate::layout) fn page_is_empty(&self) -> bool {
        self.pages.last().is_some_and(|page| page.lines.is_empty())
    }

    pub(in crate::layout) fn break_for_overflow(&mut self) {
        let widows = self
            .break_stack
            .iter()
            .map(|state| state.widows)
            .collect::<Vec<_>>();
        self.new_page();
        for (state, widows) in self.break_stack.iter_mut().zip(widows) {
            state.widows_remaining = widows;
        }
    }

    pub(in crate::layout) fn force_page_break(&mut self) {
        self.pending_after = 0.0;
        self.flush_line();
        if !self.page_is_empty() {
            self.new_page();
            self.pending_before = 0.0;
            self.page_full = true;
        }
    }

    pub(in crate::layout) fn check_forced_page_break(
        &mut self,
        tag: &str,
        break_before: PageBreak,
    ) {
        if self.page_full || self.suppress_breaks > 0 || tag == "body" || !break_before.is_forced()
        {
            return;
        }
        self.force_page_break();
    }

    pub(in crate::layout) fn page_break_allowed(&self) -> bool {
        if self.suppress_breaks > 0 {
            return true;
        }
        let Some(top) = self.break_stack.last() else {
            return true;
        };
        if top.widows_remaining > 0 {
            return false;
        }
        if top.before.is_avoid() && top.lines_on_page == 0 {
            return false;
        }
        for state in &self.break_stack {
            if state.lines_on_page > 0 && state.lines_on_page < state.orphans as usize {
                return false;
            }
            if state.inside.is_avoid()
                && state.lines_on_page > 0
                && state.lines_on_page < state.orphans as usize
            {
                return false;
            }
        }
        true
    }
}
