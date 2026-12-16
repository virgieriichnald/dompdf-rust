use scraper::Selector;
use super::*;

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

