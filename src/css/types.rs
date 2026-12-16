use std::path::PathBuf;
use scraper::Selector;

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

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
pub struct FontFace {
    pub family: String,
    pub src: String,
    pub base: PathBuf,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, Default)]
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

#[derive(Clone, Debug, Default)]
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

#[derive(Clone, Debug)]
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
    pub declarations: Vec<Declaration>,
    pub specificity: u32,
    pub order: usize,
    pub origin: u32,
    pub pseudo: PseudoElement,
}
