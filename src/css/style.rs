use super::*;

#[derive(Clone, Debug)]
pub struct Style {
    pub color: [f32; 3],
    pub color_alpha: f32,
    pub background_alpha: f32,
    pub font_family: String,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
    pub line_height: f32,
    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,
    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,
    pub width: Option<Length>,
    pub height: Option<Length>,
    pub box_sizing: BoxSizing,
    pub min_width: Option<Length>,
    pub max_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    pub background: Option<[f32; 3]>,
    pub background_image: Option<String>,
    pub background_repeat: BackgroundRepeat,
    pub background_size: BackgroundSize,
    pub background_attachment: BackgroundAttachment,
    pub background_clip: BackgroundBox,
    pub background_origin: BackgroundBox,
    pub background_position_x: f32,
    pub background_position_y: f32,
    pub background_position_x_is_length: bool,
    pub background_position_y_is_length: bool,
    pub border: Option<BorderSpec>,
    pub box_shadow: Vec<BoxShadow>,
    pub text_shadow: Vec<BoxShadow>,
    pub outline: Option<OutlineSpec>,
    pub opacity: f32,
    pub border_radius: [f32; 4],
    pub border_collapse: BorderCollapse,
    pub border_spacing: f32,
    pub table_layout: TableLayout,
    pub caption_side: CaptionSide,
    pub empty_cells: EmptyCells,
    pub vertical_align: VerticalAlign,
    /// Baseline shift in points (positive raises the text), resolved from `vertical_align`.
    pub baseline_shift: f32,
    pub visibility_hidden: bool,
    pub overflow_hidden: bool,
    pub transform: Vec<TransformOp>,
    pub transform_origin: [Length; 2],
    pub small_caps: bool,
    pub rtl: bool,
    pub text_align: TextAlign,
    pub display: Display,
    pub px_scale: f32,
    pub containing_width: f32,
    pub containing_height: f32,
    pub list_style: ListStyle,
    pub list_style_position: ListStylePosition,
    pub list_style_image: Option<String>,
    pub quotes: Vec<(String, String)>,
    pub quote_depth: usize,
    pub text_indent: Length,
    pub letter_spacing: Length,
    pub word_spacing: Length,
    pub text_transform: TextTransform,
    pub white_space: WhiteSpace,
    pub word_break: WordBreak,
    pub page_break_before: PageBreak,
    pub page_break_after: PageBreak,
    pub page_break_inside: BreakInside,
    pub orphans: u32,
    pub widows: u32,
    pub page_name: Option<String>,
    pub content: Option<String>,
    pub counter_reset: Vec<(String, i32)>,
    pub counter_set: Vec<(String, i32)>,
    pub counter_increment: Vec<(String, i32)>,
    pub position: Position,
    pub float: Float,
    pub clear: Clear,
    pub z_index: i32,
    pub offset_left: Option<Length>,
    pub offset_right: Option<Length>,
    pub offset_top: Option<Length>,
    pub offset_bottom: Option<Length>,
    pub variables: std::collections::HashMap<String, String>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: [0.0, 0.0, 0.0],
            color_alpha: 1.0,
            background_alpha: 1.0,
            font_family: "Helvetica".to_string(),
            font_size: 12.0,
            bold: false,
            italic: false,
            underline: false,
            overline: false,
            line_through: false,
            line_height: 1.2,
            margin_top: Length::default(),
            margin_right: Length::default(),
            margin_bottom: Length::default(),
            margin_left: Length::default(),
            padding_top: Length::default(),
            padding_right: Length::default(),
            padding_bottom: Length::default(),
            padding_left: Length::default(),
            width: None,
            height: None,
            box_sizing: BoxSizing::ContentBox,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            background: None,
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
            border: None,
            box_shadow: Vec::new(),
            text_shadow: Vec::new(),
            outline: None,
            opacity: 1.0,
            border_radius: [0.0; 4],
            border_collapse: BorderCollapse::Separate,
            border_spacing: 0.0,
            table_layout: TableLayout::Auto,
            caption_side: CaptionSide::Top,
            empty_cells: EmptyCells::Show,
            vertical_align: VerticalAlign::Baseline,
            baseline_shift: 0.0,
            visibility_hidden: false,
            overflow_hidden: false,
            transform: Vec::new(),
            transform_origin: [
                Length {
                    value: 50.0,
                    unit: Unit::Percent,
                },
                Length {
                    value: 50.0,
                    unit: Unit::Percent,
                },
            ],
            small_caps: false,
            rtl: false,
            text_align: TextAlign::Left,
            display: Display::Inline,
            px_scale: px_scale(DEFAULT_DPI),
            containing_width: 0.0,
            containing_height: 0.0,
            list_style: ListStyle::Disc,
            list_style_position: ListStylePosition::Outside,
            list_style_image: None,
            quotes: vec![
                ("“".to_string(), "”".to_string()),
                ("‘".to_string(), "’".to_string()),
            ],
            quote_depth: 0,
            text_indent: Length::default(),
            letter_spacing: Length::default(),
            word_spacing: Length::default(),
            text_transform: TextTransform::None,
            white_space: WhiteSpace::Normal,
            word_break: WordBreak::Normal,
            page_break_before: PageBreak::Auto,
            page_break_after: PageBreak::Auto,
            page_break_inside: BreakInside::Auto,
            orphans: 2,
            widows: 2,
            page_name: None,
            content: None,
            counter_reset: Vec::new(),
            counter_set: Vec::new(),
            counter_increment: Vec::new(),
            position: Position::Static,
            float: Float::None,
            clear: Clear::None,
            z_index: 0,
            offset_left: None,
            offset_right: None,
            offset_top: None,
            offset_bottom: None,
            variables: std::collections::HashMap::new(),
        }
    }
}

impl Style {
    pub fn inherited(parent: &Style) -> Self {
        Self {
            color: parent.color,
            color_alpha: parent.color_alpha,
            font_family: parent.font_family.clone(),
            font_size: parent.font_size,
            bold: parent.bold,
            italic: parent.italic,
            underline: parent.underline,
            overline: parent.overline,
            line_through: parent.line_through,
            line_height: parent.line_height,
            px_scale: parent.px_scale,
            containing_width: parent.containing_width,
            containing_height: parent.containing_height,
            list_style: parent.list_style.clone(),
            list_style_position: parent.list_style_position,
            list_style_image: parent.list_style_image.clone(),
            quotes: parent.quotes.clone(),
            quote_depth: parent.quote_depth,
            text_shadow: parent.text_shadow.clone(),
            visibility_hidden: parent.visibility_hidden,
            small_caps: parent.small_caps,
            rtl: parent.rtl,
            caption_side: parent.caption_side,
            empty_cells: parent.empty_cells,
            text_indent: parent.text_indent,
            letter_spacing: parent.letter_spacing,
            word_spacing: parent.word_spacing,
            text_transform: parent.text_transform,
            white_space: parent.white_space,
            word_break: parent.word_break,
            orphans: parent.orphans,
            widows: parent.widows,
            page_name: parent.page_name.clone(),
            variables: parent.variables.clone(),
            ..Self::default()
        }
    }

    pub fn margin_top_pt(&self) -> f32 {
        self.margin_top
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn margin_right_pt(&self) -> f32 {
        self.margin_right
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn margin_bottom_pt(&self) -> f32 {
        self.margin_bottom
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn margin_left_pt(&self) -> f32 {
        self.margin_left
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn padding_top_pt(&self) -> f32 {
        self.padding_top
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn padding_right_pt(&self) -> f32 {
        self.padding_right
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn padding_bottom_pt(&self) -> f32 {
        self.padding_bottom
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn padding_left_pt(&self) -> f32 {
        self.padding_left
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn text_indent_pt(&self) -> f32 {
        self.text_indent
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn letter_spacing_pt(&self) -> f32 {
        self.letter_spacing
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn word_spacing_pt(&self) -> f32 {
        self.word_spacing
            .resolve_with_size(self.font_size, self.containing_width, self.px_scale)
    }

    pub fn width_pt(&self) -> Option<f32> {
        let extra = if self.box_sizing == BoxSizing::BorderBox {
            self.horizontal_box_extra()
        } else {
            0.0
        };
        self.resolve_dimension(
            self.width,
            self.min_width,
            self.max_width,
            self.containing_width,
            extra,
        )
    }

    pub fn height_pt(&self) -> Option<f32> {
        let extra = if self.box_sizing == BoxSizing::BorderBox {
            self.vertical_box_extra()
        } else {
            0.0
        };
        self.resolve_dimension(
            self.height,
            self.min_height,
            self.max_height,
            self.containing_height,
            extra,
        )
    }

    fn resolve_dimension(
        &self,
        primary: Option<Length>,
        min: Option<Length>,
        max: Option<Length>,
        basis: f32,
        extra: f32,
    ) -> Option<f32> {
        let resolve =
            |length: Length| length.resolve_with_size(self.font_size, basis, self.px_scale);
        let mut value = primary.map(resolve);
        if let Some(min) = min {
            let min = resolve(min);
            value = Some(value.unwrap_or(min).max(min));
        }
        if let Some(max) = max {
            let max = resolve(max);
            value = Some(value.unwrap_or(max).min(max));
        }
        value.map(|value| (value - extra).max(0.0))
    }

    fn horizontal_box_extra(&self) -> f32 {
        let border = self
            .border
            .map(|border| {
                border.side_width(3) + border.side_width(1)
            })
            .unwrap_or(0.0);
        self.padding_left_pt() + self.padding_right_pt() + border
    }

    fn vertical_box_extra(&self) -> f32 {
        let border = self
            .border
            .map(|border| {
                border.side_width(0) + border.side_width(2)
            })
            .unwrap_or(0.0);
        self.padding_top_pt() + self.padding_bottom_pt() + border
    }
}

impl Length {
    pub(super) fn resolve_font(self, parent_size: f32, scale: f32) -> f32 {
        self.resolve_with_size(parent_size, parent_size, scale)
    }

    pub fn resolve_with_size(self, font_size: f32, containing_width: f32, scale: f32) -> f32 {
        match self.unit {
            Unit::Pt => self.value,
            Unit::Px => self.value * scale,
            Unit::Em => self.value * font_size,
            Unit::In => self.value * 72.0,
            Unit::Cm => self.value * 72.0 / 2.54,
            Unit::Mm => self.value * 72.0 / 25.4,
            Unit::Percent => containing_width * self.value / 100.0,
        }
    }
}
