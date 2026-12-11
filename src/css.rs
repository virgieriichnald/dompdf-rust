use std::path::{Path, PathBuf};

use scraper::{ElementRef, Selector};

use crate::{ResourcePolicy, read_text, resource_base};

pub const DEFAULT_DPI: f32 = 96.0;

#[derive(Clone, Debug, PartialEq)]
pub struct MediaContext {
    pub media_type: String,
    pub width: f32,
    pub height: f32,
}

impl Default for MediaContext {
    fn default() -> Self {
        Self {
            media_type: "print".to_string(),
            width: 595.28 * DEFAULT_DPI / 72.0,
            height: 841.89 * DEFAULT_DPI / 72.0,
        }
    }
}

pub fn px_scale(dpi: f32) -> f32 {
    72.0 / dpi.max(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    Table,
    TableRow,
    TableCell,
    TableHeaderGroup,
    ListItem,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordBreak {
    #[default]
    Normal,
    BreakWord,
    Anywhere,
    BreakAll,
    KeepAll,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextTransform {
    #[default]
    None,
    Capitalize,
    Uppercase,
    Lowercase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableLayout {
    #[default]
    Auto,
    Fixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptionSide {
    #[default]
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmptyCells {
    #[default]
    Show,
    Hide,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ListStyle {
    #[default]
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    DecimalLeadingZero,
    LowerGreek,
    UpperGreek,
    None,
    Custom(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CounterSystem {
    #[default]
    Symbolic,
    Cyclic,
    Numeric,
    Alphabetic,
    Fixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CounterStyle {
    pub name: String,
    pub system: CounterSystem,
    pub symbols: Vec<String>,
    pub prefix: String,
    pub suffix: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhiteSpace {
    #[default]
    Normal,
    Pre,
    PreWrap,
    PreLine,
    Nowrap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageBreak {
    #[default]
    Auto,
    Always,
    Avoid,
}

impl PageBreak {
    pub fn is_forced(self) -> bool {
        matches!(self, Self::Always)
    }

    pub fn is_avoid(self) -> bool {
        matches!(self, Self::Avoid)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BreakInside {
    #[default]
    Auto,
    Avoid,
}

impl BreakInside {
    pub fn is_avoid(self) -> bool {
        matches!(self, Self::Avoid)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderStyle {
    None,
    #[default]
    Solid,
    Dotted,
    Dashed,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderSpec {
    pub width: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub style: BorderStyle,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
    /// Per-side overrides in top, right, bottom, left order. A `None` field uses the
    /// shorthand value above.
    pub edges: [BorderEdge; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BorderEdge {
    pub width: Option<f32>,
    pub color: Option<[f32; 3]>,
    pub alpha: Option<f32>,
    pub style: Option<BorderStyle>,
    /// `currentcolor` on this side; resolved to the text colour after the cascade.
    pub current_color: bool,
}

impl BorderSpec {
    /// Whether side `index` (0 top, 1 right, 2 bottom, 3 left) is drawn.
    pub fn side_enabled(&self, index: usize) -> bool {
        [self.top, self.right, self.bottom, self.left][index]
    }

    /// Width of side `index`, or 0 when the side is off.
    pub fn side_width(&self, index: usize) -> f32 {
        if self.side_enabled(index) {
            self.edges[index].width.unwrap_or(self.width)
        } else {
            0.0
        }
    }

    pub fn side_color(&self, index: usize) -> [f32; 3] {
        self.edges[index].color.unwrap_or(self.color)
    }

    pub fn side_alpha(&self, index: usize) -> f32 {
        self.edges[index].alpha.unwrap_or(self.alpha)
    }

    pub fn side_style(&self, index: usize) -> BorderStyle {
        self.edges[index].style.unwrap_or(self.style)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoxShadow {
    pub color: [f32; 3],
    pub alpha: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
}

impl Default for BorderSpec {
    fn default() -> Self {
        Self {
            width: 1.0,
            color: [0.0, 0.0, 0.0],
            alpha: 1.0,
            style: BorderStyle::Solid,
            top: true,
            right: true,
            bottom: true,
            left: true,
            edges: [BorderEdge::default(); 4],
        }
    }
}

/// Expands 1 to 4 CSS box values to top, right, bottom, left.
fn expand_box_values<T: Copy>(values: &[T]) -> Option<[T; 4]> {
    Some(match values {
        [a] => [*a; 4],
        [a, b] => [*a, *b, *a, *b],
        [a, b, c] => [*a, *b, *c, *b],
        [a, b, c, d] => [*a, *b, *c, *d],
        _ => return None,
    })
}

/// A border colour token: `None` for `currentcolor`, otherwise the colour and alpha.
fn parse_edge_color(token: &str) -> Option<(Option<[f32; 3]>, f32)> {
    if token.eq_ignore_ascii_case("currentcolor") {
        return Some((None, 1.0));
    }
    parse_color(token).map(|color| (Some(color), parse_color_alpha(token).unwrap_or(1.0)))
}

/// A border with every side off. Border properties alone do not draw a border.
fn hidden_border() -> BorderSpec {
    BorderSpec {
        top: false,
        right: false,
        bottom: false,
        left: false,
        ..BorderSpec::default()
    }
}

/// Sets one side's style. `none` switches that side off; any other style switches it on.
fn set_edge_style(border: &mut BorderSpec, index: usize, style: BorderStyle) {
    border.edges[index].style = Some(style);
    let enabled = style != BorderStyle::None;
    match index {
        0 => border.top = enabled,
        1 => border.right = enabled,
        2 => border.bottom = enabled,
        _ => border.left = enabled,
    }
}

/// Splits `border-top-color` and friends into a side index and the property kind.
fn border_side_property(property: &str) -> Option<(usize, &'static str)> {
    let (side, kind) = property.strip_prefix("border-")?.split_once('-')?;
    let index = match side {
        "top" => 0,
        "right" => 1,
        "bottom" => 2,
        "left" => 3,
        _ => return None,
    };
    let kind = match kind {
        "color" => "color",
        "width" => "width",
        "style" => "style",
        _ => return None,
    };
    Some((index, kind))
}

/// Sets the colour of the sides in `sides`. `currentcolor` marks them for resolution.
fn set_edge_colors(border: &mut BorderSpec, sides: [Option<[f32; 3]>; 4], alphas: [f32; 4]) {
    for index in 0..4 {
        let edge = &mut border.edges[index];
        edge.current_color = sides[index].is_none();
        edge.color = sides[index];
        edge.alpha = sides[index].map(|_| alphas[index]);
    }
}

/// Resolves `currentcolor` borders against the element's text colour.
fn resolve_current_color(style: &mut Style) {
    let text_color = style.color;
    if let Some(border) = style.border.as_mut() {
        for edge in border.edges.iter_mut().filter(|edge| edge.current_color) {
            edge.color = Some(text_color);
            edge.current_color = false;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineSpec {
    pub width: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub style: BorderStyle,
    pub offset: f32,
}

impl Default for OutlineSpec {
    fn default() -> Self {
        Self {
            width: 1.0,
            color: [0.0, 0.0, 0.0],
            alpha: 1.0,
            style: BorderStyle::Solid,
            offset: 0.0,
        }
    }
}

impl BorderSpec {
    pub fn side(&self, index: usize) -> bool {
        match index {
            0 => self.top,
            1 => self.right,
            2 => self.bottom,
            3 => self.left,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    pub family: String,
    pub src: String,
    pub base: PathBuf,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageRule {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub margin: Option<f32>,
    pub margin_top: Option<f32>,
    pub margin_right: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub margin_left: Option<f32>,
}

impl PageRule {
    fn overlay(&mut self, other: &PageRule) {
        if other.width.is_some() {
            self.width = other.width;
        }
        if other.height.is_some() {
            self.height = other.height;
        }
        if other.margin.is_some() {
            self.margin = other.margin;
        }
        if other.margin_top.is_some() {
            self.margin_top = other.margin_top;
        }
        if other.margin_right.is_some() {
            self.margin_right = other.margin_right;
        }
        if other.margin_bottom.is_some() {
            self.margin_bottom = other.margin_bottom;
        }
        if other.margin_left.is_some() {
            self.margin_left = other.margin_left;
        }
    }

    pub fn margins(&self, fallback: f32) -> [f32; 4] {
        [
            self.margin_top.or(self.margin).unwrap_or(fallback),
            self.margin_right.or(self.margin).unwrap_or(fallback),
            self.margin_bottom.or(self.margin).unwrap_or(fallback),
            self.margin_left.or(self.margin).unwrap_or(fallback),
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageRules {
    pub default: PageRule,
    pub first: PageRule,
    pub left: PageRule,
    pub right: PageRule,
    pub named: std::collections::HashMap<String, PageRule>,
}

impl PageRules {
    pub fn for_index(&self, index: usize, name: Option<&str>) -> PageRule {
        let mut rule = self.default.clone();
        let pseudo = if index == 0 {
            None
        } else if index % 2 == 1 {
            Some(&self.right)
        } else {
            Some(&self.left)
        };
        if let Some(pseudo) = pseudo {
            rule.overlay(pseudo);
        }
        if index == 0 {
            rule.overlay(&self.first);
        }
        if let Some(name) = name
            && let Some(named) = self.named.get(name)
        {
            rule.overlay(named);
        }
        rule
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub value: f32,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Pt,
    Px,
    Em,
    In,
    Cm,
    Mm,
    Percent,
}

impl Default for Length {
    fn default() -> Self {
        Self {
            value: 0.0,
            unit: Unit::Pt,
        }
    }
}

impl Length {
    pub fn resolve(self, font_size: f32) -> f32 {
        self.resolve_with(font_size, px_scale(DEFAULT_DPI))
    }

    pub fn resolve_with(self, font_size: f32, scale: f32) -> f32 {
        self.resolve_with_size(font_size, font_size, scale)
    }
}

#[derive(Clone, Debug, PartialEq)]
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
            text_align: parent.text_align,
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

    /// `width`/`height` of a replaced element (`img`) before `min-*`/`max-*`: `None` is `auto`.
    pub fn specified_size_pt(&self) -> (Option<f32>, Option<f32>) {
        let border_box = self.box_sizing == BoxSizing::BorderBox;
        let width_extra = if border_box { self.horizontal_box_extra() } else { 0.0 };
        let height_extra = if border_box { self.vertical_box_extra() } else { 0.0 };
        (
            self.resolve_dimension(self.width, None, None, self.containing_width, width_extra),
            self.resolve_dimension(self.height, None, None, self.containing_height, height_extra),
        )
    }

    /// `min-*`/`max-*` only limit a replaced element; a side left `auto` scales with the
    /// other, so `max-width` with `max-height` never stretches a photo.
    pub fn constrain_replaced(&self, mut width: f32, mut height: f32, auto: (bool, bool)) -> (f32, f32) {
        let resolve = |length: Option<Length>, basis: f32| {
            length
                .map(|length| length.resolve_with_size(self.font_size, basis, self.px_scale))
                .filter(|&value| value > 0.0)
        };
        let limits = [
            (resolve(self.max_width, self.containing_width), resolve(self.min_width, self.containing_width)),
            (resolve(self.max_height, self.containing_height), resolve(self.min_height, self.containing_height)),
        ];
        // The side that was given is limited first; the `auto` side then follows it.
        let order = if auto.0 && !auto.1 { [1, 0] } else { [0, 1] };
        for axis in order {
            let (max, min) = limits[axis];
            let size = if axis == 0 { width } else { height };
            let limited = size.min(max.unwrap_or(f32::MAX)).max(min.unwrap_or(0.0));
            if limited == size || size <= 0.0 {
                continue;
            }
            let ratio = limited / size;
            if axis == 0 {
                width = limited;
                if auto.1 { height *= ratio; }
            } else {
                height = limited;
                if auto.0 { width *= ratio; }
            }
        }
        (width, height)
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

#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    pub property: String,
    pub value: String,
    pub important: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear {
    None,
    Left,
    Right,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundRepeat {
    Repeat,
    NoRepeat,
    RepeatX,
    RepeatY,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BackgroundSize {
    Auto,
    Cover,
    Contain,
    Dimensions(Option<f32>, Option<f32>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundBox {
    BorderBox,
    PaddingBox,
    ContentBox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundAttachment {
    Scroll,
    Fixed,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderCollapse {
    Separate,
    Collapse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VerticalAlign {
    Baseline,
    Top,
    Middle,
    Bottom,
    Sub,
    Super,
    TextTop,
    TextBottom,
    /// Raise (positive) or lower (negative) the baseline by a length or percentage.
    Shift(Length),
}

/// One function of the CSS `transform` property. Lengths are resolved against
/// the box size at layout time, so percentages stay symbolic here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformOp {
    Matrix([f32; 6]),
    Translate(Length, Length),
    Scale(f32, f32),
    /// Angle in radians, positive is clockwise on screen.
    Rotate(f32),
    /// Angles in radians.
    Skew(f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PseudoElement {
    None,
    Before,
    After,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    /// Lowercase tag name the selector's subject must have, when the selector fixes one;
    /// lets matching skip rules for other tags without running the matcher.
    pub subject_tag: Option<String>,
    /// A class the subject must have, same purpose as `subject_tag`.
    pub subject_class: Option<String>,
    pub declarations: Vec<Declaration>,
    pub specificity: u32,
    pub order: usize,
    pub origin: u32,
    pub pseudo: PseudoElement,
    /// Set only for an nth-type selector: the elements it matches, found in one pass over the tree.
    /// scraper gives every `matches()` call a fresh nth-index cache, so matching
    /// `tr:nth-child(even)` row by row recounts all earlier siblings: quadratic in table length
    /// (5,000 rows: 62% of render time).
    pub nth_matches: Option<NthMatches>,
}

/// (tree address, element addresses); keyed by tree so a rule reused on another document is recomputed.
pub type NthMatches = std::rc::Rc<std::cell::RefCell<Option<(usize, std::collections::HashSet<usize>)>>>;

fn nth_cache_for(selector: &str) -> Option<NthMatches> {
    let lower = selector.to_ascii_lowercase();
    ((lower.contains(":nth-") || lower.contains("-of-type")) && !lower.contains(":scope"))
        .then(Default::default)
}

fn selector_matches(rule: &Rule, selector: &Selector, element: &ElementRef) -> bool {
    let Some(nth) = &rule.nth_matches else {
        return selector.matches(element);
    };
    let Some(root) = element.tree().root().children().find_map(ElementRef::wrap) else {
        return selector.matches(element);
    };
    // select() walks descendants only, so the root element itself is matched directly.
    if root.id() == element.id() {
        return selector.matches(element);
    }
    let tree = element.tree() as *const _ as usize;
    let mut cached = nth.borrow_mut();
    if cached.as_ref().is_none_or(|(key, _)| *key != tree) {
        let found = root.select(selector).map(|found| found.value() as *const _ as usize).collect();
        *cached = Some((tree, found));
    }
    cached.as_ref().unwrap().1.contains(&(element.value() as *const _ as usize))
}

const UA_CSS: &str = include_str!("../assets/res/html.css");

pub fn parse_styles(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<Rule> {
    let sheets = stylesheets(html, base, media, policy);
    let mut rules = Vec::new();
    let mut order = 0usize;

    rules.extend(parse_css(&ua_stylesheet(), &mut order, media, 0));
    for (text, _) in &sheets {
        rules.extend(parse_css(text, &mut order, media, 1));
    }

    rules
}

fn ua_stylesheet() -> String {
    let clean = strip_comments(UA_CSS);
    let mut output = String::new();
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, _, end)) = find_block(rest, 0) else {
            break;
        };
        if !prelude.starts_with("@page") {
            output.push_str(&rest[..end]);
        }
        rest = &rest[end..];
    }
    output.push_str(rest);
    output
}

pub fn parse_font_faces(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<FontFace> {
    let sheets = stylesheets(html, base, media, policy);
    let mut faces = Vec::new();

    for (text, sheet_base) in &sheets {
        faces.extend(parse_font_faces_css(text, sheet_base));
    }

    faces
}

pub fn parse_counter_styles(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<CounterStyle> {
    let sheets = stylesheets(html, base, media, policy);
    let mut styles = Vec::new();

    for (text, _) in &sheets {
        styles.extend(parse_counter_styles_css(text));
    }

    styles
}

pub fn parse_page_rules(
    html: &scraper::Html,
    base: &Path,
    dpi: f32,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> PageRules {
    let sheets = stylesheets(html, base, media, policy);
    let scale = px_scale(dpi);
    let mut rules = PageRules::default();

    for (text, _) in &sheets {
        collect_page_rules(text, media, scale, &mut rules);
    }

    // Like dompdf, whose `*` selector also matches the page box: `* { margin: 0 }` removes the
    // `@page` margins. shortcut: only a top-level `*` rule with a zero margin is honoured.
    if sheets.iter().any(|(text, _)| zeroes_universal_margin(text)) {
        let page = &mut rules.default;
        page.margin = Some(0.0);
        page.margin_top = Some(0.0);
        page.margin_right = Some(0.0);
        page.margin_bottom = Some(0.0);
        page.margin_left = Some(0.0);
    }

    rules
}

fn zeroes_universal_margin(input: &str) -> bool {
    let text = strip_comments(input);
    let mut rest = text.as_str();
    while rest.contains('{') {
        let Some((prelude, body, end)) = find_block(rest, 0) else {
            break;
        };
        // Statements such as `@import …;` can precede the selector.
        let selector = prelude.rsplit(';').next().unwrap_or_default().trim();
        if selector == "*"
            && parse_declarations(&body)
                .iter()
                .any(|(property, value)| property == "margin" && matches!(value.trim(), "0" | "0px" | "0pt"))
        {
            return true;
        }
        rest = &rest[end..];
    }
    false
}

enum PageTarget {
    Default,
    First,
    Left,
    Right,
    Named(String),
}

fn collect_page_rules(input: &str, media: &MediaContext, scale: f32, rules: &mut PageRules) {
    let clean = strip_comments(input);
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, body, end)) = find_block(rest, 0) else {
            break;
        };
        rest = &rest[end..];

        if let Some(query) = prelude.strip_prefix("@media") {
            if media_matches(query.trim(), media) {
                collect_page_rules(&body, media, scale, rules);
            }
            continue;
        }

        let Some(selector) = prelude.strip_prefix("@page") else {
            continue;
        };

        for raw in selector.split(',') {
            for target in parse_page_selector(raw.trim()) {
                let page = match target {
                    PageTarget::Default => &mut rules.default,
                    PageTarget::First => &mut rules.first,
                    PageTarget::Left => &mut rules.left,
                    PageTarget::Right => &mut rules.right,
                    PageTarget::Named(name) => rules.named.entry(name).or_default(),
                };
                apply_page_declarations(&body, scale, page);
            }
        }
    }
}

fn parse_page_selector(selector: &str) -> Vec<PageTarget> {
    if selector.is_empty() || selector.eq_ignore_ascii_case("auto") {
        return vec![PageTarget::Default];
    }

    let mut name = None;
    let mut pseudo = None;
    for part in selector.split(':') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.to_ascii_lowercase().as_str() {
            "first" => pseudo = Some(PageTarget::First),
            "left" => pseudo = Some(PageTarget::Left),
            "right" => pseudo = Some(PageTarget::Right),
            _ => name = Some(part.to_string()),
        }
    }

    let mut targets = Vec::new();
    if let Some(name) = name {
        targets.push(PageTarget::Named(name));
    }
    if let Some(pseudo) = pseudo {
        targets.push(pseudo);
    } else if targets.is_empty() {
        targets.push(PageTarget::Default);
    }
    targets
}

fn apply_page_declarations(body: &str, scale: f32, page: &mut PageRule) {
    for (property, value) in parse_declarations(body) {
        match property.as_str() {
            "size" => {
                let (dimensions, landscape) = parse_page_size(&value, scale);
                if let Some((mut width, mut height)) = dimensions {
                    if landscape {
                        std::mem::swap(&mut width, &mut height);
                    }
                    page.width = Some(width);
                    page.height = Some(height);
                }
            }
            "margin" => {
                if let Some(sides) = parse_box_shorthand(&value) {
                    let points = sides.map(|length| length.resolve_with(12.0, scale));
                    page.margin_top = Some(points[0]);
                    page.margin_right = Some(points[1]);
                    page.margin_bottom = Some(points[2]);
                    page.margin_left = Some(points[3]);
                    page.margin = Some((points[0] + points[1] + points[2] + points[3]) / 4.0);
                } else if let Some(length) = parse_length(&value) {
                    let points = length.resolve_with(12.0, scale);
                    page.margin_top = Some(points);
                    page.margin_right = Some(points);
                    page.margin_bottom = Some(points);
                    page.margin_left = Some(points);
                    page.margin = Some(points);
                }
            }
            "margin-top" => {
                page.margin_top = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-right" => {
                page.margin_right = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-bottom" => {
                page.margin_bottom = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            "margin-left" => {
                page.margin_left = parse_length(&value).map(|l| l.resolve_with(12.0, scale))
            }
            _ => {}
        }
    }
}

fn parse_page_size(value: &str, scale: f32) -> (Option<(f32, f32)>, bool) {
    let mut named = None;
    let mut width = None;
    let mut height = None;
    let mut landscape = false;

    for token in value.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        match lower.as_str() {
            "landscape" => landscape = true,
            "portrait" => {}
            _ => {
                if let Some(size) = paper_size(&lower) {
                    named = Some(size);
                } else if let Some(length) = parse_length(token) {
                    let points = length.resolve_with(12.0, scale);
                    if width.is_none() {
                        width = Some(points);
                    } else {
                        height = Some(points);
                    }
                }
            }
        }
    }

    let dimensions = match (width, height) {
        (Some(width), Some(height)) => Some((width, height)),
        (Some(width), None) => Some((width, width)),
        (None, None) => named,
        (None, Some(height)) => Some((height, height)),
    };

    (dimensions, landscape)
}

pub fn paper_size(name: &str) -> Option<(f32, f32)> {
    let size = match name.to_ascii_lowercase().replace(' ', "").as_str() {
        "4a0" => (4767.87, 6740.79),
        "2a0" => (3370.39, 4767.87),
        "a0" => (2383.94, 3370.39),
        "a1" => (1683.78, 2383.94),
        "a2" => (1190.55, 1683.78),
        "a3" => (841.89, 1190.55),
        "a4" => (595.28, 841.89),
        "a5" => (419.53, 595.28),
        "a6" => (297.64, 419.53),
        "a7" => (209.76, 297.64),
        "a8" => (147.40, 209.76),
        "a9" => (104.88, 147.40),
        "a10" => (73.70, 104.88),
        "b0" => (2834.65, 4008.19),
        "b1" => (2004.09, 2834.65),
        "b2" => (1417.32, 2004.09),
        "b3" => (1000.63, 1417.32),
        "b4" => (708.66, 1000.63),
        "b5" => (498.90, 708.66),
        "b6" => (354.33, 498.90),
        "b7" => (249.45, 354.33),
        "b8" => (175.75, 249.45),
        "b9" => (124.72, 175.75),
        "b10" => (87.87, 124.72),
        "c0" => (2599.37, 3676.54),
        "c1" => (1836.85, 2599.37),
        "c2" => (1298.27, 1836.85),
        "c3" => (918.43, 1298.27),
        "c4" => (649.13, 918.43),
        "c5" => (459.21, 649.13),
        "c6" => (323.15, 459.21),
        "c7" => (229.61, 323.15),
        "c8" => (161.57, 229.61),
        "c9" => (113.39, 161.57),
        "c10" => (79.37, 113.39),
        "ra0" => (2437.80, 3458.27),
        "ra1" => (1729.13, 2437.80),
        "ra2" => (1218.90, 1729.13),
        "ra3" => (864.57, 1218.90),
        "ra4" => (609.45, 864.57),
        "sra0" => (2551.18, 3628.35),
        "sra1" => (1814.17, 2551.18),
        "sra2" => (1275.59, 1814.17),
        "sra3" => (907.09, 1275.59),
        "sra4" => (637.80, 907.09),
        "letter" => (612.0, 792.0),
        "half-letter" => (396.0, 612.0),
        "legal" => (612.0, 1008.0),
        "ledger" => (1224.0, 792.0),
        "tabloid" => (792.0, 1224.0),
        "executive" => (521.86, 756.0),
        "folio" => (612.0, 936.0),
        "commercial#10envelope" => (684.0, 297.0),
        "catalog#101/2envelope" => (648.0, 864.0),
        "8.5x11" => (612.0, 792.0),
        "8.5x14" => (612.0, 1008.0),
        "11x17" => (792.0, 1224.0),
        _ => return None,
    };

    Some(size)
}

fn stylesheets(
    html: &scraper::Html,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
) -> Vec<(String, PathBuf)> {
    let selector = Selector::parse("style, link").expect("valid selector");
    let mut raw = Vec::new();

    for element in html.select(&selector) {
        let value = element.value();
        match value.name() {
            "style" => raw.push((element.text().collect::<String>(), base.to_path_buf())),
            "link" => {
                let is_stylesheet = value.attr("rel").is_some_and(|rel| {
                    rel.split_whitespace()
                        .any(|item| item.eq_ignore_ascii_case("stylesheet"))
                });
                let Some(href) = value.attr("href") else {
                    continue;
                };
                if !is_stylesheet {
                    continue;
                }
                if let Some(text) = read_text(href, base, policy) {
                    raw.push((text, resource_base(href, base)));
                }
            }
            _ => {}
        }
    }

    let mut expanded = Vec::new();
    for (text, sheet_base) in raw {
        expand_css(&text, &sheet_base, media, policy, &mut expanded, 0);
    }
    expanded
}

fn expand_css(
    input: &str,
    base: &Path,
    media: &MediaContext,
    policy: &ResourcePolicy,
    out: &mut Vec<(String, PathBuf)>,
    depth: usize,
) {
    let clean = strip_comments(input);
    let mut segments = Vec::new();
    let mut imports = Vec::new();
    let mut rest = clean.as_str();

    while let Some(position) = rest.find("@import") {
        segments.push((rest[..position].to_string(), base.to_path_buf()));
        let after = &rest[position + "@import".len()..];
        let Some(semicolon) = after.find(';') else {
            rest = &rest[position..];
            break;
        };
        let statement = &after[..semicolon];
        if let Some(url) = extract_url(statement).or_else(|| extract_quoted_value(statement))
            && media_matches(import_media(statement), media)
            // Stops import cycles (a.css importing itself or b.css importing a.css).
            && depth < 8
            && let Some(text) = read_text(&url, base, policy)
        {
            imports.push((text, resource_base(&url, base)));
        }
        rest = &after[semicolon + 1..];
    }
    segments.push((rest.to_string(), base.to_path_buf()));

    for (index, (text, segment_base)) in segments.into_iter().enumerate() {
        if !text.trim().is_empty() {
            out.push((text, segment_base));
        }
        if let Some((import, import_base)) = imports.get(index) {
            expand_css(import, import_base, media, policy, out, depth + 1);
        }
    }
}

fn extract_quoted_value(input: &str) -> Option<String> {
    let text = input.trim();
    let quote = text.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = text[1..].find(quote)? + 1;
    Some(text[1..end].to_string())
}

fn import_media(statement: &str) -> &str {
    if let Some(position) = statement.find(')') {
        return statement[position + 1..].trim();
    }

    let text = statement.trim();
    if let Some(quote @ ('"' | '\'')) = text.chars().next()
        && let Some(position) = text[1..].find(quote)
    {
        return text[position + 2..].trim();
    }

    ""
}

fn parse_font_faces_css(input: &str, base: &Path) -> Vec<FontFace> {
    let text = strip_comments(input);
    let mut faces = Vec::new();
    let mut rest = text.as_str();

    while let Some(position) = rest.find("@font-face") {
        let after = &rest[position + "@font-face".len()..];
        let Some(open) = after.find('{') else {
            break;
        };
        let after_open = &after[open + 1..];
        let Some(close) = after_open.find('}') else {
            break;
        };
        let declarations = parse_declarations(&after_open[..close]);
        rest = &after_open[close + 1..];

        let family = declarations
            .iter()
            .find(|(property, _)| property == "font-family")
            .and_then(|(_, value)| clean_family(value));
        let source = declarations
            .iter()
            .find(|(property, _)| property == "src")
            .and_then(|(_, value)| extract_url(value));
        let bold = declarations
            .iter()
            .find(|(property, _)| property == "font-weight")
            .is_some_and(|(_, value)| {
                let value = value.trim().to_ascii_lowercase();
                value == "bold" || value == "bolder" || value.parse::<u32>().is_ok_and(|w| w >= 600)
            });
        let italic = declarations
            .iter()
            .find(|(property, _)| property == "font-style")
            .is_some_and(|(_, value)| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "italic" | "oblique"
                )
            });

        if let (Some(family), Some(src)) = (family, source) {
            faces.push(FontFace {
                family,
                src,
                base: base.to_path_buf(),
                bold,
                italic,
            });
        }
    }

    faces
}

fn parse_counter_styles_css(input: &str) -> Vec<CounterStyle> {
    let clean = strip_comments(input);
    let mut styles = Vec::new();
    let mut rest = clean.as_str();

    while let Some((prelude, body, end)) = find_block(rest, 0) {
        rest = &rest[end..];
        let Some(name) = prelude.strip_prefix("@counter-style") else {
            continue;
        };
        let name = name.trim().trim_matches(['"', '\'']).to_string();
        if name.is_empty() {
            continue;
        }

        let mut system = CounterSystem::Symbolic;
        let mut symbols = Vec::new();
        let mut prefix = String::new();
        let mut suffix = None;
        for declaration in parse_declarations_detailed(&body) {
            match declaration.property.as_str() {
                "system" => {
                    system = match declaration.value.trim().to_ascii_lowercase().as_str() {
                        "cyclic" => CounterSystem::Cyclic,
                        "numeric" => CounterSystem::Numeric,
                        "alphabetic" => CounterSystem::Alphabetic,
                        "fixed" => CounterSystem::Fixed,
                        _ => CounterSystem::Symbolic,
                    };
                }
                "symbols" => symbols = split_css_tokens(&declaration.value),
                "prefix" => {
                    prefix = split_css_tokens(&declaration.value)
                        .first()
                        .cloned()
                        .unwrap_or_default();
                }
                "suffix" => {
                    suffix = Some(
                        split_css_tokens(&declaration.value)
                            .first()
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
                _ => {}
            }
        }

        if symbols.is_empty() {
            continue;
        }
        styles.push(CounterStyle {
            name,
            system,
            symbols,
            prefix,
            suffix: suffix.unwrap_or_else(|| ". ".to_string()),
        });
    }

    styles
}

fn split_css_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut depth = 0usize;

    for ch in input.chars() {
        if let Some(marker) = quote {
            current.push(ch);
            if ch == marker {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                current.push(ch);
                quote = Some(ch);
            }
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ch if ch.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(current.trim_matches(['"', '\'']).to_string());
                    current.clear();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current.trim_matches(['"', '\'']).to_string());
    }
    tokens
}

fn split_comma_list(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut depth = 0usize;

    for ch in input.chars() {
        if let Some(marker) = quote {
            current.push(ch);
            if ch == marker {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                current.push(ch);
                quote = Some(ch);
            }
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => {
                if !current.trim().is_empty() {
                    parts.push(current.trim().to_string());
                }
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

fn parse_box_shadow(
    value: &str,
    color: [f32; 3],
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Vec<BoxShadow> {
    split_comma_list(value)
        .into_iter()
        .filter_map(|part| {
            let mut lengths = Vec::new();
            let mut shadow_color = color;
            let mut alpha = 1.0;
            for token in split_css_tokens(&part) {
                if token.eq_ignore_ascii_case("inset") {
                    continue;
                }
                if let Some(length) = parse_length(&token) {
                    lengths.push(length.resolve_with_size(font_size, containing_width, scale));
                } else if let Some(parsed) = parse_color(&token) {
                    shadow_color = parsed;
                    if let Some(parsed_alpha) = parse_color_alpha(&token) {
                        alpha = parsed_alpha;
                    }
                }
            }
            if lengths.len() < 2 {
                return None;
            }
            Some(BoxShadow {
                color: shadow_color,
                alpha,
                offset_x: lengths[0],
                offset_y: lengths[1],
                blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0),
                spread: lengths.get(3).copied().unwrap_or(0.0),
            })
        })
        .collect()
}

fn clean_family(value: &str) -> Option<String> {
    let first = value.split(',').next()?.trim();
    let unquoted = first.trim_matches(['"', '\'']);

    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

fn parse_counters(value: &str, default: i32) -> Vec<(String, i32)> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    let tokens: Vec<_> = value
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .collect();
    let mut counters = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let name = tokens[index].trim_matches(['"', '\'']);
        if name.is_empty() {
            index += 1;
            continue;
        }
        let mut amount = default;
        if let Some(next) = tokens.get(index + 1)
            && let Ok(parsed) = next.parse::<i32>()
        {
            amount = parsed;
            index += 2;
        } else {
            index += 1;
        }
        counters.push((name.to_string(), amount));
    }
    counters
}

fn extract_url(value: &str) -> Option<String> {
    let start = value.find("url(")? + 4;
    let end = value[start..].find(')')? + start;
    let raw = value[start..end].trim();
    let unquoted = raw
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            raw.strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(raw);

    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

pub fn parse_css(input: &str, order: &mut usize, media: &MediaContext, origin: u32) -> Vec<Rule> {
    let clean = strip_comments(input);
    let mut rules = Vec::new();
    let mut rest = clean.as_str();

    while rest.contains('{') {
        let Some((prelude, body, end)) = find_block(rest, 0) else {
            break;
        };
        rest = &rest[end..];

        if let Some(query) = prelude.strip_prefix("@media") {
            if media_matches(query.trim(), media) {
                rules.extend(parse_css(&body, order, media, origin));
            }
            continue;
        }

        if prelude.is_empty() || prelude.starts_with('@') {
            continue;
        }

        let declarations = parse_declarations_detailed(&body);
        if declarations.is_empty() {
            continue;
        }

        for raw in split_top_level(&prelude, ',') {
            let (text, pseudo) = split_pseudo_element(raw.trim());
            if let Ok(selector) = Selector::parse(text) {
                rules.push(Rule {
                    selectors: vec![selector],
                    subject_tag: subject_tag(text),
                    subject_class: subject_class(text),
                    declarations: declarations.clone(),
                    specificity: specificity(text),
                    order: *order,
                    origin,
                    pseudo,
                    nth_matches: nth_cache_for(text),
                });
                *order += 1;
            }
        }
    }

    rules
}

/// Tag name required by the last compound of `selector`, or `None` when it does not fix one
/// (universal, class/id/attribute/pseudo only, namespaced or escaped).
fn subject_tag(selector: &str) -> Option<String> {
    let mut depth = 0usize;
    let mut start = 0;
    for (index, ch) in selector.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '>' | '+' | '~' | ' ' | '\t' | '\n' | '\r' | '\x0c' if depth == 0 => {
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    let compound = &selector[start..];
    let end = compound
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
        .unwrap_or(compound.len());
    let tag = &compound[..end];
    let starts_with_letter = tag.starts_with(|ch: char| ch.is_ascii_alphabetic());
    let namespaced_or_escaped = matches!(compound[end..].chars().next(), Some('|' | '\\'));
    (starts_with_letter && !namespaced_or_escaped).then(|| tag.to_ascii_lowercase())
}

fn split_pseudo_element(selector: &str) -> (&str, PseudoElement) {
    for (suffix, pseudo) in [
        ("::before", PseudoElement::Before),
        (":before", PseudoElement::Before),
        ("::after", PseudoElement::After),
        (":after", PseudoElement::After),
    ] {
        if let Some(base) = selector.strip_suffix(suffix) {
            return (base.trim(), pseudo);
        }
    }
    (selector, PseudoElement::None)
}

#[cfg(test)]
mod subject_tag_tests {
    use super::subject_tag;

    #[test]
    fn finds_the_tag_of_the_last_compound_only() {
        assert_eq!(subject_tag("td").as_deref(), Some("td"));
        assert_eq!(subject_tag("table > TR").as_deref(), Some("tr"));
        assert_eq!(subject_tag("ul li.item:first-child").as_deref(), Some("li"));
        assert_eq!(subject_tag("div+p").as_deref(), Some("p"));
        assert_eq!(subject_tag("h1 ~ h2-x").as_deref(), Some("h2-x"));
        assert_eq!(subject_tag("a[title='x > y']").as_deref(), Some("a"));
        assert_eq!(subject_tag("p:not(div span)").as_deref(), Some("p"));
        for none in ["*", ".a", "#id", "div .a", "[href]", ":root", "svg|rect", "div *", "a\\:b"] {
            assert_eq!(subject_tag(none), None, "{none}");
        }
    }
}

fn split_top_level(input: &str, delimiter: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in input.chars() {
        match ch {
            '(' | '[' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ch if ch == delimiter && depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }

    parts
}

fn find_block(input: &str, start: usize) -> Option<(String, String, usize)> {
    let bytes = input.as_bytes();
    let mut open = start;
    while open < bytes.len() && bytes[open] != b'{' {
        open += 1;
    }
    if open == bytes.len() {
        return None;
    }

    let mut depth = 1usize;
    let mut cursor = open + 1;
    while cursor < bytes.len() && depth > 0 {
        match bytes[cursor] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    if depth != 0 {
        return None;
    }

    Some((
        input[start..open].trim().to_string(),
        input[open + 1..cursor - 1].to_string(),
        cursor,
    ))
}

fn media_matches(query: &str, context: &MediaContext) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    query
        .split(',')
        .any(|part| media_query_matches(part, context))
}

fn media_query_matches(query: &str, context: &MediaContext) -> bool {
    let tokens = tokenize_media_query(query);
    if tokens.is_empty() {
        return false;
    }

    let (negated, tokens) = match tokens.first().map(String::as_str) {
        Some("not") => (true, &tokens[1..]),
        _ => (false, tokens.as_slice()),
    };
    let tokens = tokens
        .first()
        .filter(|token| token.as_str() == "only")
        .map_or(tokens, |_| &tokens[1..]);
    if tokens.is_empty() {
        return false;
    }

    let type_matches = matches!(tokens[0].as_str(), "all") || tokens[0] == context.media_type;
    let features_match = tokens[1..]
        .iter()
        .filter(|token| token.as_str() != "and")
        .all(|token| media_feature_matches(token, context));

    if type_matches && features_match {
        !negated
    } else {
        negated
    }
}

fn tokenize_media_query(query: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in query.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ch if ch.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn media_feature_matches(feature: &str, context: &MediaContext) -> bool {
    let inner = feature.trim().trim_start_matches('(').trim_end_matches(')');
    let Some((name, value)) = inner.split_once(':') else {
        return false;
    };
    let name = name.trim().to_ascii_lowercase();
    let value = value.trim().to_ascii_lowercase();

    if name == "orientation" {
        let landscape = context.width > context.height;
        return match value.as_str() {
            "landscape" => landscape,
            "portrait" => !landscape,
            _ => false,
        };
    }

    let Some(length) = parse_length(&value) else {
        return false;
    };
    let points = length.resolve_with(12.0, px_scale(DEFAULT_DPI));
    let pixels = points * DEFAULT_DPI / 72.0;

    match name.as_str() {
        "min-width" => context.width >= pixels,
        "max-width" => context.width <= pixels,
        "min-height" => context.height >= pixels,
        "max-height" => context.height <= pixels,
        "width" => (context.width - pixels).abs() < 0.5,
        "height" => (context.height - pixels).abs() < 0.5,
        _ => false,
    }
}

pub fn parse_declarations(input: &str) -> Vec<(String, String)> {
    parse_declarations_detailed(input)
        .into_iter()
        .map(|declaration| (declaration.property, declaration.value))
        .collect()
}

fn split_declarations(input: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut start = 0usize;
    let mut quote = None;
    let mut depth = 0i32;
    for (index, ch) in input.char_indices() {
        if let Some(marker) = quote {
            if ch == marker {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => depth -= 1,
            ';' if depth == 0 => {
                result.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    result.push(&input[start..]);
    result
}

pub fn parse_declarations_detailed(input: &str) -> Vec<Declaration> {
    split_declarations(input)
        .into_iter()
        .filter_map(|item| {
            let (property, value) = item.split_once(':')?;
            let property = property.trim().to_ascii_lowercase();
            let value = value.trim();
            let important = value.to_ascii_lowercase().ends_with("!important");
            let value = if important {
                value[..value.len() - "!important".len()].trim()
            } else {
                value
            };
            if property.is_empty() || value.is_empty() {
                None
            } else {
                Some(Declaration {
                    property,
                    value: value.to_string(),
                    important,
                })
            }
        })
        .collect()
}

type CascadedDeclaration<'a> = (bool, u32, u32, usize, std::borrow::Cow<'a, Declaration>);

pub fn style_for(element: &ElementRef, parent: &Style, rules: &[Rule]) -> Style {
    let tag = element.value().name();
    let mut style = style_for_tag(tag, parent);
    let mut declarations = collect_matching_declarations(element, rules, PseudoElement::None);

    if let Some(inline) = element.attr("style") {
        for declaration in parse_declarations_detailed(inline) {
            declarations.push((declaration.important, 2u32, 0, 0, std::borrow::Cow::Owned(declaration)));
        }
    }

    for attribute in presentational_declarations(element) {
        declarations.push((false, 1u32, 0, 0, std::borrow::Cow::Owned(attribute)));
    }

    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

pub fn pseudo_style_for(
    element: &ElementRef,
    parent: &Style,
    rules: &[Rule],
    pseudo: PseudoElement,
) -> Style {
    let mut style = Style::inherited(parent);
    let declarations = collect_matching_declarations(element, rules, pseudo);
    apply_cascaded(&mut style, parent, declarations);
    resolve_baseline_shift(&mut style, parent.font_size);
    resolve_current_color(&mut style);
    style
}

/// A class named in the selector's last compound. `None` whenever the text is not plain enough
/// to be sure (functions, attributes, escapes, quotes): the matcher then decides alone.
fn subject_class(selector: &str) -> Option<String> {
    if selector.contains(['(', '[', '\\', '"', '\'']) {
        return None;
    }
    let compound = selector.trim().rsplit([' ', '>', '+', '~', '\t', '\n', '\r', '\x0c']).next()?;
    let (_, after) = compound.split_once('.')?;
    let class = after.split(['.', '#', ':']).next()?;
    (!class.is_empty()).then(|| class.to_string())
}

fn rule_applies(rule: &Rule, element: &ElementRef, tag: &str, pseudo: PseudoElement) -> bool {
    rule.pseudo == pseudo
        && rule.subject_tag.as_deref().is_none_or(|subject| subject.eq_ignore_ascii_case(tag))
        && rule.subject_class.as_deref().is_none_or(|class| element.value().classes().any(|c| c == class))
        && rule.selectors.iter().any(|selector| selector_matches(rule, selector, element))
}

/// `style_for(..).display` without building the whole style when nothing declares `display`;
/// tables ask this of every descendant.
pub fn display_for(element: &ElementRef, parent: &Style, rules: &[Rule]) -> Display {
    let tag = element.value().name();
    let sets_display = |declaration: &Declaration| declaration.property == "display";
    if element.attr("style").is_some_and(|inline| inline.to_ascii_lowercase().contains("display"))
        || presentational_declarations(element).iter().any(sets_display)
        || rules.iter().any(|rule| {
            rule.declarations.iter().any(sets_display) && rule_applies(rule, element, tag, PseudoElement::None)
        })
    {
        return style_for(element, parent, rules).display;
    }
    style_for_tag(tag, parent).display
}

fn collect_matching_declarations<'a>(
    element: &ElementRef,
    rules: &'a [Rule],
    pseudo: PseudoElement,
) -> Vec<CascadedDeclaration<'a>> {
    let mut declarations = Vec::new();
    let tag = element.value().name();
    for rule in rules.iter().filter(|rule| rule_applies(rule, element, tag, pseudo)) {
        for declaration in &rule.declarations {
            declarations.push((
                declaration.important,
                rule.origin,
                rule.specificity,
                rule.order,
                std::borrow::Cow::Borrowed(declaration),
            ));
        }
    }
    declarations
}

fn apply_cascaded(style: &mut Style, parent: &Style, mut declarations: Vec<CascadedDeclaration>) {
    declarations.sort_by_key(|(important, origin, specificity, order, _)| {
        (*important, *origin, *specificity, *order)
    });

    let values = declarations
        .into_iter()
        .map(|(_, _, _, _, declaration)| declaration)
        .collect::<Vec<_>>();

    let mut variables = parent.variables.clone();
    for declaration in &values {
        if let Some(name) = declaration.property.strip_prefix("--") {
            let name = name.trim().to_ascii_lowercase();
            let value = resolve_value(&declaration.value, &variables, 0);
            variables.insert(name, value);
        }
    }

    let resolved = values
        .into_iter()
        .map(|mut declaration| {
            // resolve_value only rewrites var() and the like; leave plain values borrowed.
            let value = resolve_value(&declaration.value, &variables, 0);
            if value != declaration.value {
                declaration.to_mut().value = value;
            }
            declaration
        })
        .collect::<Vec<_>>();
    style.variables = variables;
    apply_style_declarations(
        style,
        &resolved,
        parent.font_size,
        parent.containing_width,
        parent.containing_height,
    );
    // `vertical-align: inherit` (dompdf's UA sheet sets it on td/th, middle on tr).
    if resolved
        .iter()
        .rev()
        .find(|declaration| declaration.property == "vertical-align")
        .is_some_and(|declaration| declaration.value.trim().eq_ignore_ascii_case("inherit"))
    {
        style.vertical_align = parent.vertical_align;
        style.baseline_shift = parent.baseline_shift;
    }
}

fn resolve_value(
    input: &str,
    variables: &std::collections::HashMap<String, String>,
    depth: usize,
) -> String {
    if depth > 8 {
        return input.to_string();
    }

    let mut output = String::new();
    let mut rest = input;

    while let Some(position) = rest.find("var(") {
        output.push_str(&rest[..position]);
        let after = &rest[position + 4..];
        let Some(end) = find_matching_paren(after) else {
            output.push_str(&rest[position..]);
            return output;
        };
        let arguments = &after[..end];
        let (name, fallback) = arguments
            .split_once(',')
            .map_or((arguments, None), |(name, fallback)| (name, Some(fallback)));
        let name = name.trim().trim_start_matches("--").to_ascii_lowercase();
        let replacement = variables
            .get(&name)
            .cloned()
            .or_else(|| fallback.map(|value| resolve_value(value, variables, depth + 1)))
            .unwrap_or_default();
        output.push_str(&replacement);
        rest = &after[end + 1..];
    }

    output.push_str(rest);
    output
}

/// Gives a bare number from an HTML size attribute the `px` unit. Other values,
/// such as `50%` or `2em`, are returned unchanged.
fn html_pixel_value(value: &str) -> String {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        format!("{trimmed}px")
    } else {
        trimmed.to_string()
    }
}

fn find_matching_paren(input: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(index),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn presentational_declarations(element: &ElementRef) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    let tag = element.value().name();

    for (attribute, property) in [("bgcolor", "background-color"), ("color", "color")] {
        if let Some(value) = element.attr(attribute) {
            push_declaration(&mut declarations, property, value);
        }
    }
    if let Some(value) = element.attr("background") {
        push_declaration(
            &mut declarations,
            "background-image",
            format!("url(\"{}\")", value.replace('"', "%22")),
        );
    }
    if let Some(value) = element.attr("align") {
        let lower = value.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "top" | "middle" | "bottom" | "baseline") {
            push_declaration(&mut declarations, "vertical-align", lower);
        } else if let Some(align) = parse_align(value) {
            push_declaration(&mut declarations, "text-align", align_name(align));
        }
    }
    if let Some(value) = element.attr("valign") {
        push_declaration(&mut declarations, "vertical-align", value);
    }
    if element.attr("nowrap").is_some() {
        push_declaration(&mut declarations, "white-space", "nowrap");
    }
    if let Some(value) = element.attr("clear") {
        let value = if value.trim().eq_ignore_ascii_case("all") {
            "both"
        } else {
            value
        };
        push_declaration(&mut declarations, "clear", value);
    }
    if let Some(value) = element.attr("type")
        && let Some(list) = list_style_from_html_type(value)
    {
        push_declaration(&mut declarations, "list-style-type", list_style_name(list));
    }
    for (attribute, property) in [
        ("width", "width"),
        ("height", "height"),
        ("cellpadding", "padding"),
        ("cellspacing", "border-spacing"),
        ("hspace", "margin-left"),
        ("vspace", "margin-top"),
    ] {
        if let Some(value) = element.attr(attribute) {
            // HTML sizes given as bare numbers are pixels, not points.
            let value = html_pixel_value(value);
            push_declaration(&mut declarations, property, value.clone());
            if attribute == "hspace" {
                push_declaration(&mut declarations, "margin-right", value);
            } else if attribute == "vspace" {
                push_declaration(&mut declarations, "margin-bottom", value);
            }
        }
    }
    if let Some(value) = element.attr("border") {
        if value.trim() == "0" {
            push_declaration(&mut declarations, "border", "none");
        } else {
            push_declaration(&mut declarations, "border", format!("{value} solid"));
        }
    }
    if let Some(value) = element.attr("bordercolor") {
        push_declaration(&mut declarations, "border-color", value);
    }
    if tag == "font" {
        if let Some(value) = element.attr("face") {
            push_declaration(&mut declarations, "font-family", value);
        }
        if let Some(value) = element.attr("size")
            && let Some(size) = html_font_size(value)
        {
            push_declaration(&mut declarations, "font-size", size);
        }
    }

    declarations
}

fn push_declaration(declarations: &mut Vec<Declaration>, property: &str, value: impl Into<String>) {
    declarations.push(Declaration {
        property: property.to_string(),
        value: value.into(),
        important: false,
    });
}

fn apply_font_shorthand(style: &mut Style, value: &str, parent_size: f32) -> Option<String> {
    let tokens = split_css_tokens(value);
    let mut bold = false;
    let mut italic = false;
    let mut family_start = tokens.len();
    let mut line_height = "normal".to_string();

    for (index, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();
        if matches!(lower.as_str(), "italic" | "oblique") {
            italic = true;
            family_start = index + 1;
            continue;
        }
        if matches!(lower.as_str(), "normal" | "lighter") {
            family_start = index + 1;
            continue;
        }
        if lower == "bold"
            || lower == "bolder"
            || lower.parse::<u32>().is_ok_and(|weight| weight >= 600)
        {
            bold = true;
            family_start = index + 1;
            continue;
        }
        if lower == "small-caps" || lower.starts_with("font-stretch") {
            style.small_caps = lower == "small-caps";
            family_start = index + 1;
            continue;
        }

        let (size, explicit_line_height) = token
            .split_once('/')
            .map(|(size, line_height)| (size, Some(line_height)))
            .unwrap_or((token.as_str(), None));
        if parse_font_size(size, parent_size, style.px_scale).is_some() {
            style.font_size = parse_font_size(size, parent_size, style.px_scale)?;
            line_height = explicit_line_height
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "normal".to_string());
            family_start = index + 1;
            break;
        }
    }

    let family = tokens.get(family_start..)?.join(" ");
    style.font_family = clean_family(&family)?;
    style.bold = bold;
    style.italic = italic;
    Some(line_height)
}

fn html_font_size(value: &str) -> Option<&'static str> {
    match value.trim().parse::<i32>().ok()? {
        1 => Some("x-small"),
        2 => Some("small"),
        3 => Some("medium"),
        4 => Some("large"),
        5 => Some("x-large"),
        6 => Some("xx-large"),
        7 => Some("xxx-large"),
        _ => None,
    }
}

fn css_list_style_type(value: &str) -> Option<ListStyle> {
    match value.trim().to_ascii_lowercase().as_str() {
        "disc" => Some(ListStyle::Disc),
        "circle" => Some(ListStyle::Circle),
        "square" => Some(ListStyle::Square),
        "decimal" => Some(ListStyle::Decimal),
        "lower-alpha" | "lower-latin" => Some(ListStyle::LowerAlpha),
        "upper-alpha" | "upper-latin" => Some(ListStyle::UpperAlpha),
        "lower-roman" => Some(ListStyle::LowerRoman),
        "upper-roman" => Some(ListStyle::UpperRoman),
        "decimal-leading-zero" => Some(ListStyle::DecimalLeadingZero),
        "lower-greek" => Some(ListStyle::LowerGreek),
        "upper-greek" => Some(ListStyle::UpperGreek),
        "none" => Some(ListStyle::None),
        _ => None,
    }
}

pub fn list_style_from_html_type(value: &str) -> Option<ListStyle> {
    let value = value.trim();
    match value {
        "a" => Some(ListStyle::LowerAlpha),
        "A" => Some(ListStyle::UpperAlpha),
        "i" => Some(ListStyle::LowerRoman),
        "I" => Some(ListStyle::UpperRoman),
        _ => match value.to_ascii_lowercase().as_str() {
            "1" | "decimal" => Some(ListStyle::Decimal),
            "disc" => Some(ListStyle::Disc),
            "circle" => Some(ListStyle::Circle),
            "square" => Some(ListStyle::Square),
            _ => None,
        },
    }
}

fn list_style_name(style: ListStyle) -> &'static str {
    match style {
        ListStyle::Disc => "disc",
        ListStyle::Circle => "circle",
        ListStyle::Square => "square",
        ListStyle::Decimal => "decimal",
        ListStyle::LowerAlpha => "lower-alpha",
        ListStyle::UpperAlpha => "upper-alpha",
        ListStyle::LowerRoman => "lower-roman",
        ListStyle::UpperRoman => "upper-roman",
        ListStyle::DecimalLeadingZero => "decimal-leading-zero",
        ListStyle::LowerGreek => "lower-greek",
        ListStyle::UpperGreek => "upper-greek",
        ListStyle::None => "none",
        ListStyle::Custom(_) => "disc",
    }
}

fn align_name(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
        TextAlign::Justify => "justify",
    }
}

pub fn apply_declarations(style: &mut Style, declarations: &[(String, String)], parent_size: f32) {
    let detailed = declarations
        .iter()
        .map(|(property, value)| Declaration {
            property: property.clone(),
            value: value.clone(),
            important: false,
        })
        .collect::<Vec<_>>();
    apply_style_declarations(style, &detailed, parent_size, parent_size, parent_size);
}

fn apply_style_declarations(
    style: &mut Style,
    declarations: &[impl std::borrow::Borrow<Declaration>],
    parent_size: f32,
    containing_width: f32,
    containing_height: f32,
) {
    let mut line_height_value = None;

    for declaration in declarations {
        let declaration: &Declaration = declaration.borrow();
        let (property, value) = (declaration.property.as_str(), declaration.value.as_str());
        match property {
            "color" => {
                if let Some(color) = parse_color(value) {
                    style.color = color;
                    style.color_alpha = parse_color_alpha(value).unwrap_or(1.0);
                }
            }
            "font" => {
                if let Some(height) = apply_font_shorthand(style, value, parent_size) {
                    line_height_value = Some(height);
                }
            }
            "font-size" => {
                if let Some(size) = parse_font_size(value, parent_size, style.px_scale) {
                    style.font_size = size;
                }
            }
            "font-weight" => {
                style.bold = matches!(value.to_ascii_lowercase().as_str(), "bold" | "bolder")
                    || value.parse::<u32>().is_ok_and(|weight| weight >= 600);
            }
            "font-style" => {
                let lower = value.to_ascii_lowercase();
                style.italic = lower == "italic" || lower == "oblique";
            }
            "line-height" => line_height_value = Some(value.to_string()),
            "width" => {
                style.width =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "height" => {
                style.height =
                    parse_length_resolved(value, parent_size, containing_height, style.px_scale);
            }
            "min-width" => {
                style.min_width =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "max-width" => {
                style.max_width =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "min-height" => {
                style.min_height =
                    parse_length_resolved(value, parent_size, containing_height, style.px_scale);
            }
            "max-height" => {
                style.max_height =
                    parse_length_resolved(value, parent_size, containing_height, style.px_scale);
            }
            "margin" => {
                if let Some([top, right, bottom, left]) = parse_box_shorthand_resolved(
                    value,
                    parent_size,
                    containing_width,
                    style.px_scale,
                ) {
                    style.margin_top = top;
                    style.margin_right = right;
                    style.margin_bottom = bottom;
                    style.margin_left = left;
                }
            }
            "margin-top" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.margin_top = length;
                }
            }
            "margin-right" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.margin_right = length;
                }
            }
            "margin-bottom" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.margin_bottom = length;
                }
            }
            "margin-left" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.margin_left = length;
                }
            }
            "page" => {
                let name = value.trim().trim_matches(['"', '\'']).to_string();
                if !name.is_empty() {
                    style.page_name = Some(name);
                }
            }
            "page-break-before" | "break-before" => {
                if let Some(value) = parse_page_break(value) {
                    style.page_break_before = value;
                }
            }
            "page-break-after" | "break-after" => {
                if let Some(value) = parse_page_break(value) {
                    style.page_break_after = value;
                }
            }
            "page-break-inside" | "break-inside" => {
                if let Some(value) = parse_break_inside(value) {
                    style.page_break_inside = value;
                }
            }
            "orphans" => {
                if let Some(value) = parse_positive_u32(value) {
                    style.orphans = value;
                }
            }
            "widows" => {
                if let Some(value) = parse_positive_u32(value) {
                    style.widows = value;
                }
            }
            "position" => {
                style.position = match value.trim().to_ascii_lowercase().as_str() {
                    "relative" => Position::Relative,
                    "absolute" => Position::Absolute,
                    "fixed" => Position::Fixed,
                    _ => Position::Static,
                };
            }
            "float" => {
                style.float = match value.trim().to_ascii_lowercase().as_str() {
                    "left" => Float::Left,
                    "right" => Float::Right,
                    _ => Float::None,
                };
            }
            "clear" => {
                style.clear = match value.trim().to_ascii_lowercase().as_str() {
                    "left" => Clear::Left,
                    "right" => Clear::Right,
                    "left right" | "right left" | "both" => Clear::Both,
                    _ => Clear::None,
                };
            }
            "z-index" => {
                if let Ok(value) = value.trim().parse::<i32>() {
                    style.z_index = value;
                }
            }
            "left" => {
                style.offset_left =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "right" => {
                style.offset_right =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "top" => {
                style.offset_top =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "bottom" => {
                style.offset_bottom =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale);
            }
            "quotes" => {
                if value.trim().eq_ignore_ascii_case("none") {
                    style.quotes = Vec::new();
                } else {
                    let tokens = split_css_tokens(value);
                    let quotes = tokens
                        .chunks(2)
                        .filter(|pair| pair.len() == 2)
                        .map(|pair| (pair[0].clone(), pair[1].clone()))
                        .collect::<Vec<_>>();
                    if !quotes.is_empty() {
                        style.quotes = quotes;
                    }
                }
            }
            "content" => {
                if value.trim().eq_ignore_ascii_case("none")
                    || value.trim().eq_ignore_ascii_case("normal")
                {
                    style.content = None;
                } else {
                    style.content = Some(value.trim().to_string());
                }
            }
            "counter-reset" => style.counter_reset = parse_counters(value, 0),
            "counter-set" => style.counter_set = parse_counters(value, 0),
            "counter-increment" => style.counter_increment = parse_counters(value, 1),
            "font-family" => {
                if let Some(family) = clean_family(value) {
                    style.font_family = family;
                }
            }
            "text-decoration" | "text-decoration-line" => {
                let decoration = value.to_ascii_lowercase();
                style.underline = decoration.contains("underline");
                style.overline = decoration.contains("overline");
                style.line_through = decoration.contains("line-through");
            }
            "background-color" => {
                style.background = parse_color(value);
                style.background_alpha = parse_color_alpha(value).unwrap_or(1.0);
            }
            "background-image" => {
                style.background_image = if value.trim().eq_ignore_ascii_case("none") {
                    None
                } else {
                    extract_url(value)
                };
            }
            "background-repeat" => {
                style.background_repeat = parse_background_repeat(value);
            }
            "background-size" => {
                if let Some(size) =
                    parse_background_size(value, style.font_size, containing_width, style.px_scale)
                {
                    style.background_size = size;
                }
            }
            "background-attachment" => {
                if let Some(attachment) = parse_background_attachment(value) {
                    style.background_attachment = attachment;
                }
            }
            "background-clip" => {
                if let Some(background_box) = parse_background_box(value) {
                    style.background_clip = background_box;
                }
            }
            "background-origin" => {
                if let Some(background_box) = parse_background_box(value) {
                    style.background_origin = background_box;
                }
            }
            "background-position" => {
                let tokens: Vec<_> = value.split_whitespace().collect();
                let resolve = |token: &str, basis: f32| match token.to_ascii_lowercase().as_str() {
                    "left" | "top" => Some((0.0, false)),
                    "center" => Some((0.5, false)),
                    "right" | "bottom" => Some((1.0, false)),
                    _ => parse_length_resolved(token, style.font_size, basis, style.px_scale).map(
                        |length| {
                            let resolved =
                                length.resolve_with_size(style.font_size, basis, style.px_scale);
                            if length.unit == Unit::Percent {
                                (resolved / basis.max(1.0), false)
                            } else {
                                (resolved, true)
                            }
                        },
                    ),
                };
                if let Some((x, is_length)) = tokens
                    .first()
                    .and_then(|token| resolve(token, containing_width))
                {
                    style.background_position_x = x;
                    style.background_position_x_is_length = is_length;
                    if tokens.len() == 1 {
                        style.background_position_y = 0.5;
                        style.background_position_y_is_length = false;
                    }
                }
                if let Some((y, is_length)) = tokens
                    .get(1)
                    .and_then(|token| resolve(token, containing_height))
                {
                    style.background_position_y = y;
                    style.background_position_y_is_length = is_length;
                }
            }
            "opacity" => {
                if let Ok(alpha) = value.trim().parse::<f32>() {
                    style.opacity = alpha.clamp(0.0, 1.0);
                }
            }
            "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-right-radius"
            | "border-bottom-left-radius" => {
                let index = match property {
                    "border-top-left-radius" => 0,
                    "border-top-right-radius" => 1,
                    "border-bottom-right-radius" => 2,
                    _ => 3,
                };
                if let Some(length) =
                    parse_length_resolved(value, style.font_size, containing_width, style.px_scale)
                {
                    style.border_radius[index] = length
                        .resolve_with_size(style.font_size, containing_width, style.px_scale)
                        .max(0.0);
                }
            }
            "inset" => {
                let parsed: Vec<Option<Length>> = tokenize_lengths(value)
                    .iter()
                    .map(|token| {
                        parse_length_resolved(token, parent_size, containing_width, style.px_scale)
                    })
                    .collect();
                if let Some([top, right, bottom, left]) = expand_box_values(&parsed) {
                    style.offset_top = top;
                    style.offset_right = right;
                    style.offset_bottom = bottom;
                    style.offset_left = left;
                }
            }
            "border-radius" => {
                if let Some(radii) =
                    parse_border_radius(value, style.font_size, containing_width, style.px_scale)
                {
                    style.border_radius = radii;
                }
            }
            "border-collapse" => {
                style.border_collapse = if value.trim().eq_ignore_ascii_case("collapse") {
                    BorderCollapse::Collapse
                } else {
                    BorderCollapse::Separate
                };
            }
            "border-spacing" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.border_spacing = length.resolve_with(style.font_size, style.px_scale);
                }
            }
            "table-layout" => {
                style.table_layout = if value.trim().eq_ignore_ascii_case("fixed") {
                    TableLayout::Fixed
                } else {
                    TableLayout::Auto
                };
            }
            "caption-side" => {
                style.caption_side = if value.trim().eq_ignore_ascii_case("bottom") {
                    CaptionSide::Bottom
                } else {
                    CaptionSide::Top
                };
            }
            "empty-cells" => {
                style.empty_cells = if value.trim().eq_ignore_ascii_case("hide") {
                    EmptyCells::Hide
                } else {
                    EmptyCells::Show
                };
            }
            "vertical-align" => {
                style.vertical_align =
                    parse_vertical_align(value).unwrap_or(VerticalAlign::Baseline);
            }
            "visibility" => match value.trim().to_ascii_lowercase().as_str() {
                "hidden" | "collapse" => style.visibility_hidden = true,
                "visible" => style.visibility_hidden = false,
                _ => {}
            },
            "overflow" => {
                let lower = value.trim().to_ascii_lowercase();
                style.overflow_hidden = matches!(lower.as_str(), "hidden" | "clip");
            }
            "transform" => {
                if let Some(ops) = parse_transform(value) {
                    style.transform = ops;
                }
            }
            "transform-origin" => {
                if let Some(origin) = parse_transform_origin(value) {
                    style.transform_origin = origin;
                }
            }
            "direction" => {
                style.rtl = value.trim().eq_ignore_ascii_case("rtl");
            }
            "font-variant" => {
                style.small_caps = value.trim().eq_ignore_ascii_case("small-caps");
            }
            "background" => {
                if parse_color(value).is_none() {
                    for token in value.split_whitespace() {
                        if let Some(color) = parse_color(token) {
                            style.background = Some(color);
                            break;
                        }
                    }
                } else {
                    style.background = parse_color(value);
                }
                if style.background.is_some() {
                    style.background_alpha = parse_color_alpha(value).unwrap_or(1.0);
                }
                style.background_image = extract_url(value);
                let mut boxes = Vec::new();
                for token in value.split_whitespace() {
                    if let Some(background_box) = parse_background_box(token) {
                        boxes.push(background_box);
                    } else if let Some(attachment) = parse_background_attachment(token) {
                        style.background_attachment = attachment;
                    } else {
                        match token.to_ascii_lowercase().as_str() {
                            "repeat" | "repeat-x" | "repeat-y" | "no-repeat" => {
                                style.background_repeat = parse_background_repeat(token);
                            }
                            _ => {}
                        }
                    }
                }
                match boxes.as_slice() {
                    [background_box] => {
                        style.background_origin = *background_box;
                        style.background_clip = *background_box;
                    }
                    [origin, clip] => {
                        style.background_origin = *origin;
                        style.background_clip = *clip;
                    }
                    _ => {}
                }
                if value.contains("cover") {
                    style.background_size = BackgroundSize::Cover;
                } else if value.contains("contain") {
                    style.background_size = BackgroundSize::Contain;
                }
            }
            "padding" => {
                if let Some([top, right, bottom, left]) = parse_box_shorthand_resolved(
                    value,
                    parent_size,
                    containing_width,
                    style.px_scale,
                ) {
                    style.padding_top = top;
                    style.padding_right = right;
                    style.padding_bottom = bottom;
                    style.padding_left = left;
                }
            }
            "padding-top" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.padding_top = length;
                }
            }
            "padding-right" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.padding_right = length;
                }
            }
            "padding-bottom" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.padding_bottom = length;
                }
            }
            "padding-left" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.padding_left = length;
                }
            }
            "border-color" => {
                let tokens: Vec<&str> = value.split_whitespace().collect();
                if let Some(colors) = tokens
                    .iter()
                    .map(|token| parse_edge_color(token))
                    .collect::<Option<Vec<_>>>()
                    && let Some(sides) = expand_box_values(&colors)
                {
                    let border = style.border.get_or_insert_with(BorderSpec::default);
                    if let [(Some(color), alpha)] = colors.as_slice() {
                        border.color = *color;
                        border.alpha = *alpha;
                    }
                    set_edge_colors(
                        border,
                        sides.map(|(color, _)| color),
                        sides.map(|(_, alpha)| alpha),
                    );
                }
            }
            "border-width" => {
                let widths: Option<Vec<f32>> = value
                    .split_whitespace()
                    .map(|token| border_width_value(token, style, containing_width))
                    .collect();
                if let Some(sides) = widths.as_deref().and_then(expand_box_values) {
                    let border = style.border.get_or_insert_with(hidden_border);
                    if let [width] = widths.as_deref().unwrap_or_default() {
                        border.width = *width;
                    }
                    for (edge, width) in border.edges.iter_mut().zip(sides) {
                        edge.width = Some(width);
                    }
                }
            }
            "outline" => {
                let lower = value.to_ascii_lowercase();
                if lower.contains("none") || lower.contains("hidden") {
                    style.outline = None;
                } else if let Some(mut parsed) =
                    parse_outline(value, style.font_size, containing_width, style.px_scale)
                {
                    if value.split_whitespace().any(|token| token.eq_ignore_ascii_case("currentcolor")) {
                        parsed.color = style.color;
                    }
                    style.outline = Some(parsed);
                }
            }
            "outline-width" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                    outline.width = length.resolve_with_size(
                        style.font_size,
                        style.containing_width,
                        style.px_scale,
                    );
                }
            }
            "outline-style" => {
                if let Some(parsed) = parse_border_style(value) {
                    if parsed == BorderStyle::None {
                        style.outline = None;
                    } else {
                        style.outline.get_or_insert_with(OutlineSpec::default).style = parsed;
                    }
                }
            }
            "outline-color" => {
                if let Some(color) = parse_color(value) {
                    let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                    outline.color = color;
                    outline.alpha = parse_color_alpha(value).unwrap_or(1.0);
                }
            }
            "outline-offset" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    let outline = style.outline.get_or_insert_with(OutlineSpec::default);
                    outline.offset = length.resolve_with_size(
                        style.font_size,
                        style.containing_width,
                        style.px_scale,
                    );
                }
            }
            "border-style" => {
                let styles: Option<Vec<BorderStyle>> =
                    value.split_whitespace().map(parse_border_style).collect();
                if let Some(styles) = styles
                    && let Some(sides) = expand_box_values(&styles)
                {
                    let border = style.border.get_or_insert_with(hidden_border);
                    if let [single] = styles.as_slice() {
                        border.style = *single;
                    }
                    for (index, side) in sides.iter().enumerate() {
                        set_edge_style(border, index, *side);
                    }
                }
            }
            _ if border_side_property(property).is_some() => {
                if let Some((index, kind)) = border_side_property(property) {
                    let width = border_width_value(value, style, containing_width);
                    let border = style.border.get_or_insert_with(hidden_border);
                    match kind {
                        "color" => {
                            if let Some((color, alpha)) = parse_edge_color(value) {
                                let edge = &mut border.edges[index];
                                edge.color = color;
                                edge.alpha = color.map(|_| alpha);
                                edge.current_color = color.is_none();
                            }
                        }
                        "width" => {
                            if let Some(width) = width {
                                border.edges[index].width = Some(width);
                            }
                        }
                        _ => {
                            if let Some(parsed) = parse_border_style(value) {
                                set_edge_style(border, index, parsed);
                            }
                        }
                    }
                }
            }
            "box-shadow" => {
                style.box_shadow = parse_box_shadow(
                    value,
                    style.color,
                    style.font_size,
                    containing_width,
                    style.px_scale,
                );
            }
            "text-shadow" => {
                style.text_shadow = parse_box_shadow(
                    value,
                    style.color,
                    style.font_size,
                    containing_width,
                    style.px_scale,
                )
                .into_iter()
                .map(|shadow| BoxShadow {
                    spread: 0.0,
                    ..shadow
                })
                .collect();
            }
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
                let sides = match property {
                    "border-top" => [true, false, false, false],
                    "border-right" => [false, true, false, false],
                    "border-bottom" => [false, false, true, false],
                    "border-left" => [false, false, false, true],
                    _ => [true, true, true, true],
                };

                let lower = value.to_ascii_lowercase();
                if lower.contains("none") || lower.contains("hidden") || value.trim() == "0" {
                    if let Some(existing) = style.border.as_mut() {
                        for (side, enabled) in sides.iter().enumerate() {
                            if *enabled {
                                match side {
                                    0 => existing.top = false,
                                    1 => existing.right = false,
                                    2 => existing.bottom = false,
                                    3 => existing.left = false,
                                    _ => {}
                                }
                            }
                        }
                    }
                } else if let Some(spec) = parse_border(
                    value,
                    sides,
                    style.font_size,
                    containing_width,
                    style.px_scale,
                ) {
                    style.border = Some(spec);
                }
            }
            "text-align" => {
                if let Some(align) = parse_align(value) {
                    style.text_align = align;
                }
            }
            "box-sizing" => {
                style.box_sizing = if value.trim().eq_ignore_ascii_case("border-box") {
                    BoxSizing::BorderBox
                } else {
                    BoxSizing::ContentBox
                };
            }
            "list-style" => {
                let lower = value.to_ascii_lowercase();
                if lower.contains("inside") {
                    style.list_style_position = ListStylePosition::Inside;
                } else if lower.contains("outside") {
                    style.list_style_position = ListStylePosition::Outside;
                }
                if let Some(url) = extract_url(value) {
                    style.list_style_image = Some(url);
                } else if lower.split_whitespace().any(|token| token == "none") {
                    style.list_style_image = None;
                }
                for token in split_css_tokens(value) {
                    if let Some(list_style) = css_list_style_type(&token) {
                        style.list_style = list_style;
                    }
                }
            }
            "list-style-position" => {
                style.list_style_position = if value.trim().eq_ignore_ascii_case("inside") {
                    ListStylePosition::Inside
                } else {
                    ListStylePosition::Outside
                };
            }
            "list-style-image" => {
                style.list_style_image = if value.trim().eq_ignore_ascii_case("none") {
                    None
                } else {
                    extract_url(value)
                };
            }
            "list-style-type" => {
                let raw = value.trim();
                style.list_style = css_list_style_type(raw).unwrap_or_else(|| {
                    ListStyle::Custom(raw.trim_matches(['"', '\'']).to_string())
                });
            }
            "text-indent" => {
                if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.text_indent = length;
                }
            }
            "letter-spacing" => {
                if matches!(value.trim().to_ascii_lowercase().as_str(), "normal") {
                    style.letter_spacing = Length::default();
                } else if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.letter_spacing = length;
                }
            }
            "word-spacing" => {
                if matches!(value.trim().to_ascii_lowercase().as_str(), "normal") {
                    style.word_spacing = Length::default();
                } else if let Some(length) =
                    parse_length_resolved(value, parent_size, containing_width, style.px_scale)
                {
                    style.word_spacing = length;
                }
            }
            "text-transform" => {
                style.text_transform = match value.trim().to_ascii_lowercase().as_str() {
                    "uppercase" => TextTransform::Uppercase,
                    "lowercase" => TextTransform::Lowercase,
                    "capitalize" => TextTransform::Capitalize,
                    _ => TextTransform::None,
                };
            }
            "overflow-wrap" | "word-wrap" => {
                style.word_break = match value.trim().to_ascii_lowercase().as_str() {
                    "break-word" => WordBreak::BreakWord,
                    "anywhere" => WordBreak::Anywhere,
                    _ => WordBreak::Normal,
                };
            }
            "word-break" => {
                style.word_break = match value.trim().to_ascii_lowercase().as_str() {
                    "break-all" => WordBreak::BreakAll,
                    "keep-all" => WordBreak::KeepAll,
                    _ => WordBreak::Normal,
                };
            }
            "white-space" => {
                style.white_space = match value.trim().to_ascii_lowercase().as_str() {
                    "pre" => WhiteSpace::Pre,
                    "pre-wrap" | "break-spaces" => WhiteSpace::PreWrap,
                    "pre-line" => WhiteSpace::PreLine,
                    "nowrap" => WhiteSpace::Nowrap,
                    _ => WhiteSpace::Normal,
                };
            }
            "display" => {
                style.display = match value.trim().to_ascii_lowercase().as_str() {
                    "none" => Display::None,
                    "block" => Display::Block,
                    "inline-block" => Display::InlineBlock,
                    "table" => Display::Table,
                    "table-row" => Display::TableRow,
                    "table-cell" => Display::TableCell,
                    "table-header-group" => Display::TableHeaderGroup,
                    "list-item" => Display::ListItem,
                    _ => Display::Inline,
                };
            }
            _ => {}
        }
    }

    if let Some(value) = line_height_value
        && let Some(height) = parse_line_height(&value, style.font_size, style.px_scale)
    {
        style.line_height = height;
    }
}

impl Length {
    fn resolve_font(self, parent_size: f32, scale: f32) -> f32 {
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

fn parse_box_shorthand(input: &str) -> Option<[Length; 4]> {
    let values = input
        .split_whitespace()
        .map(parse_length)
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
}

fn parse_font_size(input: &str, parent_size: f32, scale: f32) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    if text.starts_with("calc(") && text.ends_with(')') {
        return eval_length_expression(&text[5..text.len() - 1], parent_size, parent_size, scale)
            .map(|value| value.max(0.0));
    }
    let scale = match text.as_str() {
        "xx-small" => 0.6,
        "x-small" => 0.75,
        "small" => 0.89,
        "medium" => 1.0,
        "large" => 1.2,
        "x-large" => 1.5,
        "xx-large" => 2.0,
        "xxx-large" => 3.0,
        "smaller" => 1.0 / 1.2,
        "larger" => 1.2,
        "inherit" => return None,
        _ => {
            let length = parse_length(&text)?;
            return Some(length.resolve_font(parent_size, scale).max(0.0));
        }
    };

    Some(parent_size * scale)
}

fn parse_line_height(input: &str, font_size: f32, scale: f32) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    if text.starts_with("calc(") && text.ends_with(')') {
        let height = eval_length_expression(&text[5..text.len() - 1], font_size, font_size, scale)?
            / font_size;
        return (height.is_finite() && height > 0.0).then_some(height);
    }
    if text == "normal" {
        return Some(1.2);
    }
    if let Ok(factor) = text.parse::<f32>() {
        return (factor > 0.0).then_some(factor);
    }

    let length = parse_length(&text)?;
    let height = length.resolve_font(font_size, scale) / font_size;
    (height.is_finite() && height > 0.0).then_some(height)
}

fn style_for_tag(tag: &str, parent: &Style) -> Style {
    let mut style = Style::inherited(parent);

    match tag {
        "html" | "body" | "div" | "section" | "article" | "header" | "footer" | "main"
        | "tbody" | "tfoot" => {
            style.display = Display::Block;
        }
        "table" => {
            style.display = Display::Table;
        }
        "thead" => {
            style.display = Display::TableHeaderGroup;
        }
        "tr" => {
            style.display = Display::TableRow;
        }
        "td" | "th" => {
            style.display = Display::TableCell;
        }
        "li" => {
            style.display = Display::ListItem;
        }
        "ul" => {
            style.display = Display::Block;
            style.list_style = ListStyle::Disc;
        }
        "ol" => {
            style.display = Display::Block;
            style.list_style = ListStyle::Decimal;
        }
        "p" => {
            style.display = Display::Block;
            style.margin_top = Length {
                value: 1.0,
                unit: Unit::Em,
            };
            style.margin_bottom = Length {
                value: 1.0,
                unit: Unit::Em,
            };
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = tag.as_bytes()[1] - b'0';
            let scale = match level {
                1 => 2.0,
                2 => 1.5,
                3 => 1.17,
                4 => 1.0,
                5 => 0.83,
                _ => 0.67,
            };
            style.display = Display::Block;
            style.font_size = parent.font_size * scale;
            style.bold = true;
            style.margin_top = Length {
                value: 0.67,
                unit: Unit::Em,
            };
            style.margin_bottom = Length {
                value: 0.67,
                unit: Unit::Em,
            };
        }
        "b" | "strong" => style.bold = true,
        "i" | "em" => style.italic = true,
        _ => {}
    }

    style
}

/// Converts `vertical-align` into a baseline shift in points. The ratios follow
/// the usual font-metric approximations (subscript ~0.2em down, superscript
/// ~0.33em up) since the fonts' own OS/2 offsets are not consulted here.
fn resolve_baseline_shift(style: &mut Style, parent_size: f32) {
    style.baseline_shift = match style.vertical_align {
        VerticalAlign::Sub => -0.2 * parent_size,
        VerticalAlign::Super => 0.33 * parent_size,
        VerticalAlign::TextTop => 0.8 * (parent_size - style.font_size),
        VerticalAlign::TextBottom => -0.2 * (parent_size - style.font_size),
        VerticalAlign::Shift(length) => length.resolve_with_size(
            style.font_size,
            style.font_size * style.line_height,
            style.px_scale,
        ),
        _ => 0.0,
    };
}

fn parse_vertical_align(value: &str) -> Option<VerticalAlign> {
    let lower = value.trim().to_ascii_lowercase();
    Some(match lower.as_str() {
        "baseline" => VerticalAlign::Baseline,
        "top" => VerticalAlign::Top,
        "middle" => VerticalAlign::Middle,
        "bottom" => VerticalAlign::Bottom,
        "sub" => VerticalAlign::Sub,
        "super" => VerticalAlign::Super,
        "text-top" => VerticalAlign::TextTop,
        "text-bottom" => VerticalAlign::TextBottom,
        _ => VerticalAlign::Shift(parse_length(&lower)?),
    })
}

fn parse_angle(input: &str) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();
    let (number, factor) = if let Some(value) = text.strip_suffix("deg") {
        (value, std::f32::consts::PI / 180.0)
    } else if let Some(value) = text.strip_suffix("grad") {
        (value, std::f32::consts::PI / 200.0)
    } else if let Some(value) = text.strip_suffix("turn") {
        (value, std::f32::consts::TAU)
    } else if let Some(value) = text.strip_suffix("rad") {
        (value, 1.0)
    } else {
        // Unitless angles are not valid CSS except zero; treat them as degrees.
        (text.as_str(), std::f32::consts::PI / 180.0)
    };
    number.trim().parse::<f32>().ok().map(|value| value * factor)
}

fn parse_transform_function(name: &str, args: &[&str]) -> Option<TransformOp> {
    let number = |index: usize| args.get(index)?.parse::<f32>().ok();
    let zero = Length {
        value: 0.0,
        unit: Unit::Pt,
    };
    match name {
        "matrix" if args.len() == 6 => {
            let mut matrix = [0.0; 6];
            for (index, slot) in matrix.iter_mut().enumerate() {
                *slot = number(index)?;
            }
            Some(TransformOp::Matrix(matrix))
        }
        "translate" => {
            let x = parse_length(args.first()?)?;
            let y = match args.get(1) {
                Some(value) => parse_length(value)?,
                None => zero,
            };
            Some(TransformOp::Translate(x, y))
        }
        "translatex" => Some(TransformOp::Translate(
            parse_length(args.first()?)?,
            zero,
        )),
        "translatey" => Some(TransformOp::Translate(
            zero,
            parse_length(args.first()?)?,
        )),
        "scale" => {
            let x = number(0)?;
            let y = if args.len() > 1 { number(1)? } else { x };
            Some(TransformOp::Scale(x, y))
        }
        "scalex" => Some(TransformOp::Scale(number(0)?, 1.0)),
        "scaley" => Some(TransformOp::Scale(1.0, number(0)?)),
        "rotate" => Some(TransformOp::Rotate(parse_angle(args.first()?)?)),
        "skew" => {
            let x = parse_angle(args.first()?)?;
            let y = match args.get(1) {
                Some(value) => parse_angle(value)?,
                None => 0.0,
            };
            Some(TransformOp::Skew(x, y))
        }
        "skewx" => Some(TransformOp::Skew(parse_angle(args.first()?)?, 0.0)),
        "skewy" => Some(TransformOp::Skew(0.0, parse_angle(args.first()?)?)),
        _ => None,
    }
}

/// Parses a `transform` value such as `rotate(45deg) translate(10px, 0)`.
/// Returns `None` when the value is not a valid transform list.
fn parse_transform(input: &str) -> Option<Vec<TransformOp>> {
    let mut rest = input.trim();
    if rest.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut ops = Vec::new();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest[open..].find(')')? + open;
        let name = rest[..open].trim().to_ascii_lowercase();
        let args = rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>();
        ops.push(parse_transform_function(&name, &args)?);
        rest = rest[close + 1..].trim_start();
    }
    Some(ops)
}

fn origin_component(token: &str, vertical: bool) -> Option<Length> {
    let percent = |value: f32| Length {
        value,
        unit: Unit::Percent,
    };
    Some(match token {
        "left" if !vertical => percent(0.0),
        "right" if !vertical => percent(100.0),
        "top" if vertical => percent(0.0),
        "bottom" if vertical => percent(100.0),
        "center" => percent(50.0),
        _ => parse_length(token)?,
    })
}

/// Parses `transform-origin`, returning the x and y components.
fn parse_transform_origin(input: &str) -> Option<[Length; 2]> {
    let lower = input.trim().to_ascii_lowercase();
    let tokens = lower.split_whitespace().collect::<Vec<_>>();
    let (first, second) = match tokens.as_slice() {
        [single] => {
            if matches!(*single, "top" | "bottom") {
                ("center", *single)
            } else {
                (*single, "center")
            }
        }
        [a, b] => {
            // `top left` is valid CSS too: put the vertical keyword second.
            if matches!(*a, "top" | "bottom") || matches!(*b, "left" | "right") {
                (*b, *a)
            } else {
                (*a, *b)
            }
        }
        _ => return None,
    };
    Some([
        origin_component(first, false)?,
        origin_component(second, true)?,
    ])
}

pub fn parse_length(input: &str) -> Option<Length> {
    let text = input.trim().to_ascii_lowercase();
    let (value, unit) = if let Some(value) = text.strip_suffix("px") {
        (value, Unit::Px)
    } else if let Some(value) = text.strip_suffix("pt") {
        (value, Unit::Pt)
    } else if let Some(value) = text.strip_suffix("em") {
        (value, Unit::Em)
    } else if let Some(value) = text.strip_suffix("in") {
        (value, Unit::In)
    } else if let Some(value) = text.strip_suffix("cm") {
        (value, Unit::Cm)
    } else if let Some(value) = text.strip_suffix("mm") {
        (value, Unit::Mm)
    } else if let Some(value) = text.strip_suffix('%') {
        (value, Unit::Percent)
    } else {
        (text.as_str(), Unit::Pt)
    };

    value
        .trim()
        .parse::<f32>()
        .ok()
        .map(|value| Length { value, unit })
}

fn parse_length_resolved(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<Length> {
    let text = input.trim();
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("calc(") && lower.ends_with(')') {
        let expression = text.get(5..text.len() - 1)?;
        return eval_length_expression(expression, font_size, containing_width, scale).map(
            |value| Length {
                value,
                unit: Unit::Pt,
            },
        );
    }
    parse_length(text)
}

fn parse_box_shorthand_resolved(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<[Length; 4]> {
    let values = tokenize_lengths(input)
        .iter()
        .map(|token| parse_length_resolved(token, font_size, containing_width, scale))
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
}

fn parse_page_break(input: &str) -> Option<PageBreak> {
    match input.trim().to_ascii_lowercase().as_str() {
        "always" | "page" | "left" | "right" => Some(PageBreak::Always),
        "avoid" | "avoid-page" => Some(PageBreak::Avoid),
        "auto" => Some(PageBreak::Auto),
        _ => None,
    }
}

fn parse_break_inside(input: &str) -> Option<BreakInside> {
    match input.trim().to_ascii_lowercase().as_str() {
        "avoid" | "avoid-page" => Some(BreakInside::Avoid),
        "auto" | "page" => Some(BreakInside::Auto),
        _ => None,
    }
}

fn parse_positive_u32(input: &str) -> Option<u32> {
    input.trim().parse::<u32>().ok().filter(|value| *value > 0)
}

fn parse_background_box(input: &str) -> Option<BackgroundBox> {
    match input.trim().to_ascii_lowercase().as_str() {
        "border-box" => Some(BackgroundBox::BorderBox),
        "padding-box" => Some(BackgroundBox::PaddingBox),
        "content-box" => Some(BackgroundBox::ContentBox),
        _ => None,
    }
}

fn parse_background_attachment(input: &str) -> Option<BackgroundAttachment> {
    match input.trim().to_ascii_lowercase().as_str() {
        "fixed" => Some(BackgroundAttachment::Fixed),
        "local" => Some(BackgroundAttachment::Local),
        "scroll" => Some(BackgroundAttachment::Scroll),
        _ => None,
    }
}

fn parse_background_repeat(input: &str) -> BackgroundRepeat {
    match input.trim().to_ascii_lowercase().replace(' ', "-").as_str() {
        "no-repeat" => BackgroundRepeat::NoRepeat,
        "repeat-x" => BackgroundRepeat::RepeatX,
        "repeat-y" => BackgroundRepeat::RepeatY,
        _ => BackgroundRepeat::Repeat,
    }
}

fn parse_background_size(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<BackgroundSize> {
    let lower = input.trim().to_ascii_lowercase();
    if lower == "auto" {
        return Some(BackgroundSize::Auto);
    }
    if lower == "cover" {
        return Some(BackgroundSize::Cover);
    }
    if lower == "contain" {
        return Some(BackgroundSize::Contain);
    }

    let tokens: Vec<_> = input.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let parse_dimension = |token: &str| {
        if token.eq_ignore_ascii_case("auto") {
            return Some(None);
        }
        parse_length_resolved(token, font_size, containing_width, scale)
            .map(|length| {
                length
                    .resolve_with_size(font_size, containing_width, scale)
                    .max(0.0)
            })
            .map(Some)
    };
    let width = parse_dimension(tokens[0])?;
    let height = if let Some(token) = tokens.get(1) {
        parse_dimension(token)?
    } else {
        None
    };
    Some(BackgroundSize::Dimensions(width, height))
}

fn parse_border_radius(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<[f32; 4]> {
    let values = tokenize_lengths(input)
        .iter()
        .map(|token| {
            parse_length_resolved(token, font_size, containing_width, scale).map(|length| {
                length
                    .resolve_with_size(font_size, containing_width, scale)
                    .max(0.0)
            })
        })
        .collect::<Option<Vec<_>>>()?;

    match values.len() {
        1 => Some([values[0]; 4]),
        2 => Some([values[0], values[1], values[0], values[1]]),
        3 => Some([values[0], values[1], values[2], values[1]]),
        4 => Some([values[0], values[1], values[2], values[3]]),
        _ => None,
    }
}

fn tokenize_lengths(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in input.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ch if ch.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn eval_length_expression(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<f32> {
    let mut parser = CalcParser {
        input: input.chars().peekable(),
        font_size,
        containing_width,
        scale,
    };
    let value = parser.expression()?;
    parser.skip_whitespace();
    if parser.input.peek().is_some() {
        return None;
    }
    value.is_finite().then_some(value)
}

struct CalcParser<'a> {
    input: std::iter::Peekable<std::str::Chars<'a>>,
    font_size: f32,
    containing_width: f32,
    scale: f32,
}

impl CalcParser<'_> {
    fn skip_whitespace(&mut self) {
        while self.input.peek().is_some_and(|ch| ch.is_whitespace()) {
            self.input.next();
        }
    }

    fn expression(&mut self) -> Option<f32> {
        let mut value = self.term()?;
        loop {
            self.skip_whitespace();
            match self.input.peek() {
                Some('+') => {
                    self.input.next();
                    value += self.term()?;
                }
                Some('-') => {
                    self.input.next();
                    value -= self.term()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn term(&mut self) -> Option<f32> {
        let mut value = self.factor()?;
        loop {
            self.skip_whitespace();
            match self.input.peek() {
                Some('*') => {
                    self.input.next();
                    value *= self.factor()?;
                }
                Some('/') => {
                    self.input.next();
                    let divisor = self.factor()?;
                    if divisor == 0.0 {
                        return None;
                    }
                    value /= divisor;
                }
                _ => return Some(value),
            }
        }
    }

    fn factor(&mut self) -> Option<f32> {
        self.skip_whitespace();
        match self.input.peek()? {
            '+' => {
                self.input.next();
                self.factor()
            }
            '-' => {
                self.input.next();
                Some(-self.factor()?)
            }
            '(' => {
                self.input.next();
                let value = self.expression()?;
                self.skip_whitespace();
                if self.input.next() == Some(')') {
                    Some(value)
                } else {
                    None
                }
            }
            _ => self.number_with_unit(),
        }
    }

    fn number_with_unit(&mut self) -> Option<f32> {
        let mut number = String::new();
        while self
            .input
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || *ch == '.')
        {
            number.push(self.input.next()?);
        }
        let value = number.parse::<f32>().ok()?;

        let mut unit = String::new();
        while self
            .input
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || *ch == '%')
        {
            unit.push(self.input.next()?);
        }

        Some(unit_to_points(
            value,
            &unit,
            self.font_size,
            self.containing_width,
            self.scale,
        ))
    }
}

fn unit_to_points(
    value: f32,
    unit: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> f32 {
    match unit.to_ascii_lowercase().as_str() {
        "px" => value * scale,
        "pt" => value,
        "in" => value * 72.0,
        "cm" => value * 72.0 / 2.54,
        "mm" => value * 72.0 / 25.4,
        "pc" => value * 12.0,
        "em" | "rem" => value * font_size,
        "%" => value * containing_width / 100.0,
        _ => value,
    }
}

fn parse_border_style(input: &str) -> Option<BorderStyle> {
    match input.trim().to_ascii_lowercase().as_str() {
        "none" | "hidden" => Some(BorderStyle::None),
        "dotted" => Some(BorderStyle::Dotted),
        "dashed" => Some(BorderStyle::Dashed),
        "double" => Some(BorderStyle::Double),
        "solid" => Some(BorderStyle::Solid),
        _ => None,
    }
}

fn parse_border(
    input: &str,
    sides: [bool; 4],
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<BorderSpec> {
    let mut width = None;
    let mut color = parse_color(input.trim());
    let mut alpha = parse_color_alpha(input.trim()).unwrap_or(1.0);
    let mut style = None;

    for token in input.split_whitespace() {
        if width.is_none()
            && let Some(length) = parse_length(token)
        {
            width = Some(length.resolve_with_size(font_size, containing_width, scale));
            continue;
        }
        if color.is_none()
            && let Some(parsed) = parse_color(token)
        {
            color = Some(parsed);
            alpha = parse_color_alpha(token).unwrap_or(1.0);
            continue;
        }
        if let Some(parsed) = parse_border_style(token) {
            style = Some(parsed);
        }
    }

    let current = input.split_whitespace().any(|token| token.eq_ignore_ascii_case("currentcolor"));
    let mut edges = [BorderEdge::default(); 4];
    if current {
        for (edge, enabled) in edges.iter_mut().zip(sides) {
            edge.current_color = enabled;
        }
    }
    Some(BorderSpec {
        width: width.unwrap_or(1.0),
        color: color.unwrap_or([0.0, 0.0, 0.0]),
        alpha,
        style: style.unwrap_or(BorderStyle::Solid),
        top: sides[0],
        right: sides[1],
        bottom: sides[2],
        left: sides[3],
        edges,
    })
}

fn parse_outline(
    input: &str,
    font_size: f32,
    containing_width: f32,
    scale: f32,
) -> Option<OutlineSpec> {
    let border = parse_border(input, [true; 4], font_size, containing_width, scale)?;
    Some(OutlineSpec {
        width: border.width,
        color: border.color,
        alpha: border.alpha,
        style: border.style,
        offset: 0.0,
    })
}

fn parse_align(input: &str) -> Option<TextAlign> {
    match input.trim().to_ascii_lowercase().as_str() {
        "left" => Some(TextAlign::Left),
        "center" => Some(TextAlign::Center),
        "right" => Some(TextAlign::Right),
        "justify" => Some(TextAlign::Justify),
        _ => None,
    }
}

pub fn parse_color_alpha(input: &str) -> Option<f32> {
    let text = input.trim().to_ascii_lowercase();

    if let Some(hex) = text.strip_prefix('#') {
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        return match hex.len() {
            4 | 8 => u32::from_str_radix(&hex[hex.len() - 2..], 16)
                .ok()
                .map(|value| value as f32 / 255.0),
            _ => Some(1.0),
        };
    }

    if !text.contains('(') {
        return named_color(&text).map(|_| 1.0);
    }

    let (_, alpha) = split_color_channels(text.split_once('(')?.1.strip_suffix(')')?)?;
    let Some(alpha) = alpha else {
        return Some(1.0);
    };
    if let Some(percent) = alpha.trim().strip_suffix('%') {
        percent
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| (value / 100.0).clamp(0.0, 1.0))
    } else {
        alpha
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| value.clamp(0.0, 1.0))
    }
}

pub fn parse_color(input: &str) -> Option<[f32; 3]> {
    let text = input.trim().to_ascii_lowercase();

    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex_color(hex);
    }

    if !text.contains('(') {
        return named_color(&text);
    }

    let (name, arguments) = text.split_once('(')?;
    let arguments = arguments.strip_suffix(')')?;

    match name.trim() {
        "rgb" | "rgba" => parse_rgb_color(arguments),
        "hsl" | "hsla" => parse_hsl_color(arguments),
        "cmyk" => parse_cmyk_color(arguments),
        _ => None,
    }
}

fn parse_hex_color(hex: &str) -> Option<[f32; 3]> {
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let digits = match hex.len() {
        3 | 4 => hex.chars().take(3).flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => hex[..6].to_string(),
        _ => return None,
    };
    let value = u32::from_str_radix(&digits, 16).ok()?;

    Some([
        ((value >> 16) & 0xff) as f32 / 255.0,
        ((value >> 8) & 0xff) as f32 / 255.0,
        (value & 0xff) as f32 / 255.0,
    ])
}

fn split_color_channels(input: &str) -> Option<(Vec<String>, Option<String>)> {
    let input = input.trim();

    if input.contains(',') {
        let parts = input.split(',').map(str::trim).collect::<Vec<_>>();
        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }
        let channels = parts[..3].iter().map(|part| (*part).to_string()).collect();
        let alpha = parts.get(3).map(|part| (*part).to_string());
        return Some((channels, alpha));
    }

    let (values, alpha) = match input.split_once('/') {
        Some((values, alpha)) => (values, Some(alpha.trim().to_string())),
        None => (input, None),
    };
    let channels = values
        .split_whitespace()
        .map(str::to_string)
        .collect::<Vec<_>>();
    (channels.len() == 3).then_some((channels, alpha))
}

fn parse_byte_channel(token: &str) -> Option<f32> {
    let value = if let Some(percent) = token.trim().strip_suffix('%') {
        percent.trim().parse::<f32>().ok()? * 2.55
    } else {
        token.trim().parse::<f32>().ok()?
    };

    Some(value.clamp(0.0, 255.0) / 255.0)
}

fn parse_fraction(token: &str) -> Option<f32> {
    let value = token.trim().trim_end_matches('%').parse::<f32>().ok()?;
    let fraction = if token.contains('%') || value > 1.0 {
        value / 100.0
    } else {
        value
    };

    Some(fraction.clamp(0.0, 1.0))
}

fn parse_rgb_color(input: &str) -> Option<[f32; 3]> {
    let (channels, _alpha) = split_color_channels(input)?;
    let mut rgb = [0.0; 3];
    for (slot, channel) in rgb.iter_mut().zip(channels) {
        *slot = parse_byte_channel(&channel)?;
    }

    Some(rgb)
}

fn parse_hsl_color(input: &str) -> Option<[f32; 3]> {
    let (channels, _alpha) = split_color_channels(input)?;
    let hue = channels[0]
        .trim()
        .trim_end_matches("deg")
        .parse::<f32>()
        .ok()?
        .rem_euclid(360.0);
    let saturation = parse_fraction(&channels[1])?;
    let lightness = parse_fraction(&channels[2])?;

    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let match_value = lightness - chroma / 2.0;
    let (red, green, blue) = match (hue / 60.0) as u32 % 6 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };

    Some([
        (red + match_value).clamp(0.0, 1.0),
        (green + match_value).clamp(0.0, 1.0),
        (blue + match_value).clamp(0.0, 1.0),
    ])
}

fn parse_cmyk_color(input: &str) -> Option<[f32; 3]> {
    let parts = input.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 4 {
        return None;
    }

    let mut values = [0.0; 4];
    for (slot, part) in values.iter_mut().zip(parts) {
        *slot = parse_fraction(part)?;
    }
    let key = values[3];

    Some([
        (1.0 - values[0]) * (1.0 - key),
        (1.0 - values[1]) * (1.0 - key),
        (1.0 - values[2]) * (1.0 - key),
    ])
}

fn named_color(name: &str) -> Option<[f32; 3]> {
    let hex = match name {
        "aliceblue" => "f0f8ff",
        "antiquewhite" => "faebd7",
        "aqua" => "00ffff",
        "aquamarine" => "7fffd4",
        "azure" => "f0ffff",
        "beige" => "f5f5dc",
        "bisque" => "ffe4c4",
        "black" => "000000",
        "blanchedalmond" => "ffebcd",
        "blue" => "0000ff",
        "blueviolet" => "8a2be2",
        "brown" => "a52a2a",
        "burlywood" => "deb887",
        "cadetblue" => "5f9ea0",
        "chartreuse" => "7fff00",
        "chocolate" => "d2691e",
        "coral" => "ff7f50",
        "cornflowerblue" => "6495ed",
        "cornsilk" => "fff8dc",
        "crimson" => "dc143c",
        "cyan" => "00ffff",
        "darkblue" => "00008b",
        "darkcyan" => "008b8b",
        "darkgoldenrod" => "b8860b",
        "darkgray" | "darkgrey" => "a9a9a9",
        "darkgreen" => "006400",
        "darkkhaki" => "bdb76b",
        "darkmagenta" => "8b008b",
        "darkolivegreen" => "556b2f",
        "darkorange" => "ff8c00",
        "darkorchid" => "9932cc",
        "darkred" => "8b0000",
        "darksalmon" => "e9967a",
        "darkseagreen" => "8fbc8f",
        "darkslateblue" => "483d8b",
        "darkslategray" | "darkslategrey" => "2f4f4f",
        "darkturquoise" => "00ced1",
        "darkviolet" => "9400d3",
        "deeppink" => "ff1493",
        "deepskyblue" => "00bfff",
        "dimgray" | "dimgrey" => "696969",
        "dodgerblue" => "1e90ff",
        "firebrick" => "b22222",
        "floralwhite" => "fffaf0",
        "forestgreen" => "228b22",
        "fuchsia" => "ff00ff",
        "gainsboro" => "dcdcdc",
        "ghostwhite" => "f8f8ff",
        "gold" => "ffd700",
        "goldenrod" => "daa520",
        "gray" | "grey" => "808080",
        "green" => "008000",
        "greenyellow" => "adff2f",
        "honeydew" => "f0fff0",
        "hotpink" => "ff69b4",
        "indianred" => "cd5c5c",
        "indigo" => "4b0082",
        "ivory" => "fffff0",
        "khaki" => "f0e68c",
        "lavender" => "e6e6fa",
        "lavenderblush" => "fff0f5",
        "lawngreen" => "7cfc00",
        "lemonchiffon" => "fffacd",
        "lightblue" => "add8e6",
        "lightcoral" => "f08080",
        "lightcyan" => "e0ffff",
        "lightgoldenrodyellow" => "fafad2",
        "lightgray" | "lightgrey" => "d3d3d3",
        "lightgreen" => "90ee90",
        "lightpink" => "ffb6c1",
        "lightsalmon" => "ffa07a",
        "lightseagreen" => "20b2aa",
        "lightskyblue" => "87cefa",
        "lightslategray" | "lightslategrey" => "778899",
        "lightsteelblue" => "b0c4de",
        "lightyellow" => "ffffe0",
        "lime" => "00ff00",
        "limegreen" => "32cd32",
        "linen" => "faf0e6",
        "magenta" => "ff00ff",
        "maroon" => "800000",
        "mediumaquamarine" => "66cdaa",
        "mediumblue" => "0000cd",
        "mediumorchid" => "ba55d3",
        "mediumpurple" => "9370db",
        "mediumseagreen" => "3cb371",
        "mediumslateblue" => "7b68ee",
        "mediumspringgreen" => "00fa9a",
        "mediumturquoise" => "48d1cc",
        "mediumvioletred" => "c71585",
        "midnightblue" => "191970",
        "mintcream" => "f5fffa",
        "mistyrose" => "ffe4e1",
        "moccasin" => "ffe4b5",
        "navajowhite" => "ffdead",
        "navy" => "000080",
        "oldlace" => "fdf5e6",
        "olive" => "808000",
        "olivedrab" => "6b8e23",
        "orange" => "ffa500",
        "orangered" => "ff4500",
        "orchid" => "da70d6",
        "palegoldenrod" => "eee8aa",
        "palegreen" => "98fb98",
        "paleturquoise" => "afeeee",
        "palevioletred" => "db7093",
        "papayawhip" => "ffefd5",
        "peachpuff" => "ffdab9",
        "peru" => "cd853f",
        "pink" => "ffc0cb",
        "plum" => "dda0dd",
        "powderblue" => "b0e0e6",
        "purple" => "800080",
        "red" => "ff0000",
        "rosybrown" => "bc8f8f",
        "royalblue" => "4169e1",
        "saddlebrown" => "8b4513",
        "salmon" => "fa8072",
        "sandybrown" => "f4a460",
        "seagreen" => "2e8b57",
        "seashell" => "fff5ee",
        "sienna" => "a0522d",
        "silver" => "c0c0c0",
        "skyblue" => "87ceeb",
        "slateblue" => "6a5acd",
        "slategray" | "slategrey" => "708090",
        "snow" => "fffafa",
        "springgreen" => "00ff7f",
        "steelblue" => "4682b4",
        "tan" => "d2b48c",
        "teal" => "008080",
        "thistle" => "d8bfd8",
        "tomato" => "ff6347",
        "turquoise" => "40e0d0",
        "violet" => "ee82ee",
        "wheat" => "f5deb3",
        "white" => "ffffff",
        "whitesmoke" => "f5f5f5",
        "yellow" => "ffff00",
        "yellowgreen" => "9acd32",
        _ => return None,
    };

    parse_hex_color(hex)
}

fn specificity(selector: &str) -> u32 {
    fn ident(ch: char) -> bool {
        ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
    }

    let mut ids = 0u32;
    let mut classes = 0u32;
    let mut tags = 0u32;
    let mut chars = selector.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '#' => {
                ids += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            '.' | ':' => {
                classes += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            '[' => {
                classes += 1;
                for next in chars.by_ref() {
                    if next == ']' {
                        break;
                    }
                }
            }
            c if ident(c) => {
                tags += 1;
                while chars.peek().is_some_and(|next| ident(*next)) {
                    chars.next();
                }
            }
            _ => {}
        }
    }

    ids * 100 + classes * 10 + tags
}

fn strip_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(next) = chars.next() {
                if next == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
        } else {
            output.push(ch);
        }
    }

    output
}

/// A `border-width` token in pixels-or-points, resolved against the element's font.
fn border_width_value(token: &str, style: &Style, containing_width: f32) -> Option<f32> {
    parse_length(token).map(|length| {
        length.resolve_with_size(style.font_size, containing_width, style.px_scale)
    })
}
