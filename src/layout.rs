use std::rc::Rc;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use scraper::{ElementRef, Html, Selector};
use ttf_parser::Face;
use unicode_bidi::{BidiInfo, Level};

use crate::css::{
    BackgroundAttachment, BackgroundBox, BackgroundRepeat, BackgroundSize, BorderCollapse,
    BorderEdge, BorderSpec, BorderStyle, BoxShadow, BreakInside, CaptionSide, Clear, CounterStyle,
    CounterSystem, Display, EmptyCells, Float, FontFace, Length, ListStyle, MediaContext,
    OutlineSpec, PageBreak, PageRules, Position, PseudoElement, Rule, Style, TableLayout,
    TextAlign, TextTransform, TransformOp, Unit, VerticalAlign, WhiteSpace, WordBreak,
    parse_counter_styles,
    parse_font_faces, parse_length, parse_page_rules, parse_styles, pseudo_style_for, px_scale,
    display_for, style_for,
};
use crate::{Options, PageTextLocation, ResourcePolicy, read_bytes};

const SOFT_HYPHEN: char = '\u{AD}';
/// dompdf's placeholder for images that cannot be loaded.
const BROKEN_IMAGE_PNG: &[u8] = include_bytes!("../assets/res/broken_image.png");
/// Lowercase letters in `font-variant: small-caps` render at this fraction of the font size.
const SMALL_CAPS_SCALE: f32 = 0.8;
const AFM_HELVETICA_REGULAR: &str = include_str!("../assets/fonts/Helvetica.afm");
const AFM_HELVETICA_BOLD: &str = include_str!("../assets/fonts/Helvetica-Bold.afm");
const AFM_HELVETICA_OBLIQUE: &str = include_str!("../assets/fonts/Helvetica-Oblique.afm");
const AFM_HELVETICA_BOLD_OBLIQUE: &str = include_str!("../assets/fonts/Helvetica-BoldOblique.afm");
const AFM_TIMES_REGULAR: &str = include_str!("../assets/fonts/Times-Roman.afm");
const AFM_TIMES_BOLD: &str = include_str!("../assets/fonts/Times-Bold.afm");
const AFM_TIMES_OBLIQUE: &str = include_str!("../assets/fonts/Times-Italic.afm");
const AFM_TIMES_BOLD_OBLIQUE: &str = include_str!("../assets/fonts/Times-BoldItalic.afm");
const AFM_COURIER_REGULAR: &str = include_str!("../assets/fonts/Courier.afm");
const AFM_COURIER_BOLD: &str = include_str!("../assets/fonts/Courier-Bold.afm");
const AFM_COURIER_OBLIQUE: &str = include_str!("../assets/fonts/Courier-Oblique.afm");
const AFM_COURIER_BOLD_OBLIQUE: &str = include_str!("../assets/fonts/Courier-BoldOblique.afm");
const AFM_SYMBOL: &str = include_str!("../assets/fonts/Symbol.afm");
const AFM_ZAPF_DINGBATS: &str = include_str!("../assets/fonts/ZapfDingbats.afm");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BuiltinFamily {
    Helvetica,
    Times,
    Courier,
    Symbol,
    ZapfDingbats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontKind {
    HelveticaRegular,
    HelveticaBold,
    HelveticaOblique,
    HelveticaBoldOblique,
    TimesRegular,
    TimesBold,
    TimesOblique,
    TimesBoldOblique,
    CourierRegular,
    CourierBold,
    CourierOblique,
    CourierBoldOblique,
    Symbol,
    ZapfDingbats,
}

impl FontKind {
    pub fn all() -> [Self; 14] {
        [
            Self::HelveticaRegular,
            Self::HelveticaBold,
            Self::HelveticaOblique,
            Self::HelveticaBoldOblique,
            Self::TimesRegular,
            Self::TimesBold,
            Self::TimesOblique,
            Self::TimesBoldOblique,
            Self::CourierRegular,
            Self::CourierBold,
            Self::CourierOblique,
            Self::CourierBoldOblique,
            Self::Symbol,
            Self::ZapfDingbats,
        ]
    }

    pub fn from_style(style: &Style) -> Self {
        let family = style
            .font_family
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches(|ch| ch == '"' || ch == '\'')
            .to_ascii_lowercase();
        let family = match family.as_str() {
            "times" | "times roman" | "times-new-roman" | "times new roman" | "serif" => {
                BuiltinFamily::Times
            }
            "courier" | "courier new" | "courier-new" | "monospace" => BuiltinFamily::Courier,
            "symbol" => BuiltinFamily::Symbol,
            "zapf dingbats" | "zapf-dingbats" | "dingbats" => BuiltinFamily::ZapfDingbats,
            _ => BuiltinFamily::Helvetica,
        };
        match family {
            BuiltinFamily::Symbol => Self::Symbol,
            BuiltinFamily::ZapfDingbats => Self::ZapfDingbats,
            BuiltinFamily::Helvetica => match (style.bold, style.italic) {
                (true, true) => Self::HelveticaBoldOblique,
                (true, false) => Self::HelveticaBold,
                (false, true) => Self::HelveticaOblique,
                (false, false) => Self::HelveticaRegular,
            },
            BuiltinFamily::Times => match (style.bold, style.italic) {
                (true, true) => Self::TimesBoldOblique,
                (true, false) => Self::TimesBold,
                (false, true) => Self::TimesOblique,
                (false, false) => Self::TimesRegular,
            },
            BuiltinFamily::Courier => match (style.bold, style.italic) {
                (true, true) => Self::CourierBoldOblique,
                (true, false) => Self::CourierBold,
                (false, true) => Self::CourierOblique,
                (false, false) => Self::CourierRegular,
            },
        }
    }

    fn index(self) -> usize {
        match self {
            Self::HelveticaRegular => 0,
            Self::HelveticaBold => 1,
            Self::HelveticaOblique => 2,
            Self::HelveticaBoldOblique => 3,
            Self::TimesRegular => 4,
            Self::TimesBold => 5,
            Self::TimesOblique => 6,
            Self::TimesBoldOblique => 7,
            Self::CourierRegular => 8,
            Self::CourierBold => 9,
            Self::CourierOblique => 10,
            Self::CourierBoldOblique => 11,
            Self::Symbol => 12,
            Self::ZapfDingbats => 13,
        }
    }

    fn family(self) -> BuiltinFamily {
        match self {
            Self::HelveticaRegular
            | Self::HelveticaBold
            | Self::HelveticaOblique
            | Self::HelveticaBoldOblique => BuiltinFamily::Helvetica,
            Self::TimesRegular | Self::TimesBold | Self::TimesOblique | Self::TimesBoldOblique => {
                BuiltinFamily::Times
            }
            Self::CourierRegular
            | Self::CourierBold
            | Self::CourierOblique
            | Self::CourierBoldOblique => BuiltinFamily::Courier,
            Self::Symbol => BuiltinFamily::Symbol,
            Self::ZapfDingbats => BuiltinFamily::ZapfDingbats,
        }
    }

    pub fn is_font_specific(self) -> bool {
        matches!(
            self.family(),
            BuiltinFamily::Symbol | BuiltinFamily::ZapfDingbats
        )
    }

    pub fn base_font_name(self) -> &'static [u8] {
        match self {
            Self::HelveticaRegular => b"Helvetica",
            Self::HelveticaBold => b"Helvetica-Bold",
            Self::HelveticaOblique => b"Helvetica-Oblique",
            Self::HelveticaBoldOblique => b"Helvetica-BoldOblique",
            Self::TimesRegular => b"Times-Roman",
            Self::TimesBold => b"Times-Bold",
            Self::TimesOblique => b"Times-Italic",
            Self::TimesBoldOblique => b"Times-BoldItalic",
            Self::CourierRegular => b"Courier",
            Self::CourierBold => b"Courier-Bold",
            Self::CourierOblique => b"Courier-Oblique",
            Self::CourierBoldOblique => b"Courier-BoldOblique",
            Self::Symbol => b"Symbol",
            Self::ZapfDingbats => b"ZapfDingbats",
        }
    }

    pub fn resource_name(self) -> &'static [u8] {
        const NAMES: [&[u8]; 14] = [
            b"F1", b"F2", b"F3", b"F4", b"F5", b"F6", b"F7", b"F8", b"F9", b"F10", b"F11", b"F12",
            b"F13", b"F14",
        ];
        NAMES[self.index()]
    }

    fn afm(self) -> &'static str {
        match self {
            Self::HelveticaRegular => AFM_HELVETICA_REGULAR,
            Self::HelveticaBold => AFM_HELVETICA_BOLD,
            Self::HelveticaOblique => AFM_HELVETICA_OBLIQUE,
            Self::HelveticaBoldOblique => AFM_HELVETICA_BOLD_OBLIQUE,
            Self::TimesRegular => AFM_TIMES_REGULAR,
            Self::TimesBold => AFM_TIMES_BOLD,
            Self::TimesOblique => AFM_TIMES_OBLIQUE,
            Self::TimesBoldOblique => AFM_TIMES_BOLD_OBLIQUE,
            Self::CourierRegular => AFM_COURIER_REGULAR,
            Self::CourierBold => AFM_COURIER_BOLD,
            Self::CourierOblique => AFM_COURIER_OBLIQUE,
            Self::CourierBoldOblique => AFM_COURIER_BOLD_OBLIQUE,
            Self::Symbol => AFM_SYMBOL,
            Self::ZapfDingbats => AFM_ZAPF_DINGBATS,
        }
    }

    fn widths(self) -> &'static [u16; 256] {
        static WIDTHS: OnceLock<Vec<[u16; 256]>> = OnceLock::new();
        let widths = WIDTHS.get_or_init(|| {
            Self::all()
                .iter()
                .map(|kind| parse_afm_widths(kind.afm()))
                .collect()
        });
        &widths[self.index()]
    }

    pub fn encode(self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|ch| self.encode_char(ch).unwrap_or(b'?'))
            .collect()
    }

    fn encode_char(self, ch: char) -> Option<u8> {
        match self.family() {
            BuiltinFamily::Symbol => symbol_code(ch).or_else(|| win_ansi_code(ch)),
            BuiltinFamily::ZapfDingbats => dingbat_code(ch).or_else(|| win_ansi_code(ch)),
            _ => win_ansi_code(ch),
        }
    }

    fn char_width_units(self, ch: char) -> u32 {
        self.encode_char(ch)
            .map(|code| self.widths()[code as usize] as u32)
            .unwrap_or(556)
    }
}

fn parse_afm_widths(afm: &str) -> [u16; 256] {
    let mut widths = [0u16; 256];
    for line in afm.lines() {
        let Some(rest) = line.strip_prefix("C ") else {
            continue;
        };
        let mut parts = rest.split(';');
        let Some(code) = parts
            .next()
            .and_then(|part| part.trim().parse::<usize>().ok())
        else {
            continue;
        };
        let Some(width) = parts
            .filter_map(|part| part.trim().strip_prefix("WX "))
            .next()
            .and_then(|value| value.trim().parse::<u16>().ok())
        else {
            continue;
        };
        if code < widths.len() {
            widths[code] = width;
        }
    }
    widths
}

pub(crate) fn win_ansi_code(ch: char) -> Option<u8> {
    let code = ch as u32;
    if (32..=126).contains(&code) || (160..=255).contains(&code) {
        return Some(code as u8);
    }
    crate::CP1252_HIGH
        .iter()
        .position(|&mapped| mapped == ch)
        .map(|index| 0x80 + index as u8)
}

fn symbol_code(ch: char) -> Option<u8> {
    let code = match ch {
        'α'..='ω' => 0x61 + (ch as u32 - 'α' as u32) as u8,
        'Α'..='Ω' => 0x41 + (ch as u32 - 'Α' as u32) as u8,
        '∀' => 0x22,
        '∃' => 0x24,
        '∈' => 0xCE,
        '∉' => 0xCF,
        '∅' => 0xC6,
        '∇' => 0x6E,
        '∏' => 0xD5,
        '∑' => 0xE5,
        '−' => 0x2D,
        '√' => 0xD6,
        '∝' => 0xD1,
        '∞' => 0xA5,
        '∠' => 0xD0,
        '∧' => 0xD9,
        '∨' => 0xDA,
        '∩' => 0xC7,
        '∪' => 0xC8,
        '⊂' => 0xCC,
        '⊃' => 0xC9,
        '⊇' => 0xCA,
        '⊕' => 0xC5,
        '⊥' => 0x5E,
        '≈' => 0x40,
        '≅' => 0xE1,
        '≡' => 0xBA,
        '≤' => 0xA3,
        '≥' => 0xB3,
        '≠' => 0xB9,
        '⇔' => 0xDB,
        '⇐' => 0xDC,
        '⇒' => 0xDD,
        '°' => 0xB0,
        'µ' => 0xB5,
        '¥' => 0xA4,
        '¢' => 0xA2,
        '£' => 0xA3,
        '§' => 0xA7,
        _ => return None,
    };
    Some(code)
}

fn dingbat_code(ch: char) -> Option<u8> {
    let code = match ch {
        '✓' | '✔' => 0x34,
        '✗' | '✘' => 0x35,
        '★' => 0x56,
        '☆' => 0x57,
        '●' => 0x6C,
        '○' => 0x6D,
        '■' => 0x6E,
        '□' => 0x6F,
        '◆' => 0x6A,
        '◇' => 0x6B,
        '→' => 0x2B,
        '←' => 0x2C,
        '↑' => 0x2D,
        '↓' => 0x2E,
        '©' => 0x62,
        _ => return None,
    };
    Some(code)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontId {
    Builtin(FontKind),
    Embedded(usize),
}

#[derive(Clone, Debug)]
pub struct Run {
    pub text: String,
    pub font: FontId,
    pub size: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub text_shadow: Vec<BoxShadow>,
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
    pub link: Option<String>,
    pub spacing: f32,
    pub width: f32,
    /// Baseline shift from `vertical-align` in points (positive raises the text).
    pub rise: f32,
    /// Baseline to bottom of the line box, in points.
    pub descent: f32,
    pub visible: bool,
    /// Background of the inline (or inline-block) element the run belongs to.
    pub background: Option<InlineBox>,
}

#[derive(Clone, Copy, Debug)]
pub struct InlineBox {
    pub color: [f32; 3],
    pub alpha: f32,
    pub padding_top: f32,
    pub padding_bottom: f32,
    /// `border-top` of an inline box: the rule above a signature name.
    pub top_border: Option<(f32, [f32; 3])>,
}

#[derive(Clone, Debug)]
pub struct ImageItem {
    pub image: usize,
    pub width: f32,
    pub height: f32,
    pub link: Option<String>,
    pub visible: bool,
}

#[derive(Clone, Debug)]
pub struct FormItem {
    pub control: FormControl,
    pub width: f32,
    pub height: f32,
    pub visible: bool,
}

#[derive(Clone, Debug)]
pub enum FormControl {
    Text {
        name: String,
        value: String,
        password: bool,
        multiline: bool,
        max_len: Option<i32>,
        required: bool,
        read_only: bool,
        js: Option<String>,
    },
    CheckBox {
        name: String,
        checked: bool,
        required: bool,
        js: Option<String>,
    },
    Radio {
        name: String,
        value: String,
        checked: bool,
        js: Option<String>,
    },
    Choice {
        name: String,
        options: Vec<String>,
        value: Option<String>,
        combo: bool,
        multiple: bool,
        js: Option<String>,
    },
    PushButton {
        name: String,
        caption: String,
        js: Option<String>,
    },
}

impl FormControl {
    pub fn field_name(&self) -> &str {
        match self {
            Self::Text { name, .. }
            | Self::CheckBox { name, .. }
            | Self::Radio { name, .. }
            | Self::Choice { name, .. }
            | Self::PushButton { name, .. } => name,
        }
    }

    pub fn display_text(&self) -> String {
        match self {
            Self::Text {
                value, password, ..
            } => {
                if *password {
                    "*".repeat(value.chars().count())
                } else {
                    value.clone()
                }
            }
            Self::CheckBox { checked, .. } => {
                if *checked {
                    "✓".to_string()
                } else {
                    String::new()
                }
            }
            Self::Radio { checked, .. } => {
                if *checked {
                    "●".to_string()
                } else {
                    String::new()
                }
            }
            Self::Choice { value, options, .. } => value
                .clone()
                .or_else(|| options.first().cloned())
                .unwrap_or_default(),
            Self::PushButton { caption, .. } => caption.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum InlineItem {
    Text(Run),
    Image(ImageItem),
    Form(FormItem),
}

#[derive(Clone, Debug)]
pub struct Script {
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug)]
pub struct LinkRect {
    pub x: f32,
    pub width: f32,
    pub uri: String,
}

#[derive(Clone, Debug)]
pub struct Anchor {
    pub name: String,
    pub page: usize,
    pub top: f32,
}

#[derive(Clone, Debug)]
pub struct Bookmark {
    pub title: String,
    pub page: usize,
    pub top: f32,
    pub level: usize,
}

#[derive(Clone, Debug)]
struct BlockStyle {
    background: Option<[f32; 3]>,
    background_alpha: f32,
    background_image: Option<usize>,
    background_repeat: BackgroundRepeat,
    background_size: BackgroundSize,
    background_attachment: BackgroundAttachment,
    background_clip: BackgroundBox,
    background_origin: BackgroundBox,
    background_position_x: f32,
    background_position_y: f32,
    background_position_x_is_length: bool,
    background_position_y_is_length: bool,
    border: Option<BorderSpec>,
    box_shadow: Vec<BoxShadow>,
    outline: Option<OutlineSpec>,
    padding_top: f32,
    padding_right: f32,
    padding_bottom: f32,
    padding_left: f32,
    content_width: Option<f32>,
    cursor_start: f32,
    margin_top: f32,
    margin_bottom: f32,
    top_collapsible: bool,
    bottom_collapsible: bool,
    opacity: f32,
    border_radius: [f32; 4],
    /// Border plus padding on the left: lines start this far inside the border box.
    inset_left: f32,
    /// Border-box geometry in line space, recorded when the block starts.
    box_left: f32,
    box_top: f32,
    box_width: f32,
    hidden: bool,
    rtl: bool,
    overflow_hidden: bool,
    transform: Vec<TransformOp>,
    transform_origin: [Length; 2],
    font_size: f32,
    px_scale: f32,
    /// First page and line index that belong to this block.
    start: (usize, usize),
    /// Values to restore when the block ends.
    saved_max_width: f32,
    saved_align: TextAlign,
}

impl Default for BlockStyle {
    fn default() -> Self {
        Self {
            inset_left: 0.0,
            box_left: 0.0,
            box_top: 0.0,
            box_width: 0.0,
            hidden: false,
            rtl: false,
            overflow_hidden: false,
            transform: Vec::new(),
            transform_origin: [Length::default(), Length::default()],
            font_size: 12.0,
            px_scale: 1.0,
            start: (0, 0),
            saved_max_width: 0.0,
            saved_align: TextAlign::Left,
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
            border: None,
            box_shadow: Vec::new(),
            outline: None,
            padding_top: 0.0,
            padding_right: 0.0,
            padding_bottom: 0.0,
            padding_left: 0.0,
            content_width: None,
            cursor_start: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            top_collapsible: false,
            bottom_collapsible: false,
            opacity: 1.0,
            border_radius: [0.0; 4],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BlockBreakState {
    before: PageBreak,
    inside: BreakInside,
    orphans: u32,
    widows: u32,
    lines_on_page: usize,
    widows_remaining: u32,
}

impl BlockBreakState {
    fn from_style(style: &Style, before: PageBreak) -> Self {
        Self {
            before,
            inside: style.page_break_inside,
            orphans: style.orphans.max(1),
            widows: style.widows.max(1),
            lines_on_page: 0,
            widows_remaining: 0,
        }
    }
}

fn combined_page_break(previous_after: PageBreak, before: PageBreak) -> PageBreak {
    if previous_after.is_forced() || before.is_forced() {
        PageBreak::Always
    } else if previous_after.is_avoid() || before.is_avoid() {
        PageBreak::Avoid
    } else {
        PageBreak::Auto
    }
}

/// Border widths of a style in the order top, right, bottom, left. Only sides that
/// draw a border count.
fn border_widths(style: &Style) -> [f32; 4] {
    match style.border {
        Some(border) => [0, 1, 2, 3].map(|index| border.side_width(index)),
        None => [0.0; 4],
    }
}

/// Multiplies two affine matrices in `[a, b, c, d, e, f]` form, applying `b` first.
fn multiply_affine(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

/// Combines a CSS transform list into one CSS-space affine matrix. Percentages
/// in `translate` resolve against the box `width` and `height`.
fn transform_matrix(
    ops: &[TransformOp],
    width: f32,
    height: f32,
    font_size: f32,
    px_scale: f32,
) -> [f32; 6] {
    let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for op in ops {
        let step = match *op {
            TransformOp::Matrix(values) => values,
            TransformOp::Translate(x, y) => [
                1.0,
                0.0,
                0.0,
                1.0,
                x.resolve_with_size(font_size, width, px_scale),
                y.resolve_with_size(font_size, height, px_scale),
            ],
            TransformOp::Scale(sx, sy) => [sx, 0.0, 0.0, sy, 0.0, 0.0],
            TransformOp::Rotate(angle) => {
                let (sin, cos) = angle.sin_cos();
                [cos, sin, -sin, cos, 0.0, 0.0]
            }
            TransformOp::Skew(x, y) => [1.0, y.tan(), x.tan(), 1.0, 0.0, 0.0],
        };
        matrix = multiply_affine(matrix, step);
    }
    matrix
}

fn collapse_margin(first: f32, second: f32) -> f32 {
    if first < 0.0 && second < 0.0 {
        first.min(second)
    } else if first < 0.0 || second < 0.0 {
        first + second
    } else {
        first.max(second)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureRole {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    Heading5,
    Heading6,
    ListItem,
}

/// Graphics-state effect applied to a line and everything it belongs to. Effects
/// are listed outermost block first, so the PDF writer can apply them in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// CSS-space (y down) affine matrix `[a, b, c, d, e, f]` about `origin`, in the
    /// same coordinate space as `Line::left`/`Line::top` (relative to the margins).
    Transform { origin: [f32; 2], matrix: [f32; 6] },
    /// Rectangle in the same space as `Line::left`/`Line::top`.
    Clip {
        left: f32,
        top: f32,
        width: f32,
        height: f32,
    },
}

impl Line {
    /// Moves a laid-out line, with its clip rectangles and transform origins: left behind,
    /// they cut away everything inside an `overflow: hidden` box in a table cell.
    fn translate(&mut self, dx: f32, dy: f32) {
        self.left += dx;
        self.top += dy;
        for effect in &mut self.effects {
            match effect {
                Effect::Transform { origin, .. } => {
                    origin[0] += dx;
                    origin[1] += dy;
                }
                Effect::Clip { left, top, .. } => {
                    *left += dx;
                    *top += dy;
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    pub items: Vec<InlineItem>,
    pub width: f32,
    pub height: f32,
    pub space_before: f32,
    pub space_after: f32,
    pub top: f32,
    pub left: f32,
    pub align: TextAlign,
    pub background: Option<[f32; 3]>,
    pub background_alpha: f32,
    pub background_image: Option<usize>,
    pub background_repeat: BackgroundRepeat,
    pub background_size: BackgroundSize,
    pub background_attachment: BackgroundAttachment,
    pub background_clip: BackgroundBox,
    pub background_origin: BackgroundBox,
    pub background_position_x: f32,
    pub background_position_y: f32,
    pub background_position_x_is_length: bool,
    pub background_position_y_is_length: bool,
    pub background_width: Option<f32>,
    pub border: Option<BorderSpec>,
    pub box_shadow: Vec<BoxShadow>,
    pub outline: Option<OutlineSpec>,
    pub padding_top: f32,
    pub padding_right: f32,
    pub padding_bottom: f32,
    pub padding_left: f32,
    pub opacity: f32,
    pub border_radius: [f32; 4],
    pub links: Vec<LinkRect>,
    pub struct_role: StructureRole,
    /// Horizontal inset (border plus padding of the owning block) between the
    /// border box at `left` and where text starts.
    pub text_inset: f32,
    /// Width that `text-align` centers and right-aligns against. `None` keeps the
    /// page content width.
    pub align_width: Option<f32>,
    /// `false` when the owning block has `visibility: hidden`. Hidden items still
    /// take up space.
    pub visible: bool,
    pub effects: Vec<Effect>,
    /// How far the border/background box reaches above and below the line box: the
    /// block's padding on its first and last line. Text placement ignores it.
    pub box_extend: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct PageGeometry {
    pub width: f32,
    pub height: f32,
    pub margin_top: f32,
    pub margin_right: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
}

impl PageGeometry {
    fn uniform(width: f32, height: f32, margin: f32) -> Self {
        Self {
            width,
            height,
            margin_top: margin,
            margin_right: margin,
            margin_bottom: margin,
            margin_left: margin,
        }
    }

    fn content_width(&self) -> f32 {
        (self.width - self.margin_left - self.margin_right).max(1.0)
    }

    fn content_height(&self) -> f32 {
        (self.height - self.margin_top - self.margin_bottom).max(1.0)
    }
}

#[derive(Clone, Debug)]
pub struct Overlay {
    pub line: Line,
    pub z: i32,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub lines: Vec<Line>,
    pub overlays: Vec<Overlay>,
    pub geometry: PageGeometry,
}

#[derive(Clone, Debug)]
pub struct ImageAsset {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
    /// Vector drawing for SVG sources. Inline SVG is drawn from this so it stays
    /// sharp; `pixels` is the raster fallback used for backgrounds and lists.
    pub vector: Option<VectorImage>,
    /// The source file of a baseline RGB JPEG, embedded as-is with DCTDecode like dompdf does.
    pub jpeg: Option<Vec<u8>>,
}

/// A parsed SVG drawing in CSS pixels, with transforms already applied.
#[derive(Clone, Debug)]
pub struct VectorImage {
    pub width: f32,
    pub height: f32,
    pub paths: Vec<VectorPath>,
}

#[derive(Clone, Debug)]
pub struct VectorPath {
    pub segments: Vec<VectorSegment>,
    pub fill: Option<VectorPaint>,
    pub even_odd: bool,
    pub stroke: Option<(VectorPaint, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct VectorPaint {
    pub color: [f32; 3],
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum VectorSegment {
    Move([f32; 2]),
    Line([f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

impl ImageAsset {
    pub fn flattened_pixels(&self) -> Vec<u8> {
        let Some(alpha) = &self.alpha else {
            return self.pixels.clone();
        };
        self.pixels
            .as_chunks::<3>()
            .0
            .iter()
            .zip(alpha)
            .flat_map(|(rgb, &alpha)| {
                let alpha = alpha as u16;
                rgb.iter()
                    .map(move |&value| ((value as u16 * alpha + 255 * (255 - alpha)) / 255) as u8)
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct EmbeddedFont {
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    pub data: Vec<u8>,
    pub is_cff: bool,
    pub advance: HashMap<char, f32>,
    pub glyphs: HashMap<char, u16>,
    pub units_per_em: u16,
    pub ascent: f32,
    pub descent: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub pages: Vec<Page>,
    pub anchors: Vec<Anchor>,
    pub bookmarks: Vec<Bookmark>,
    pub images: Vec<ImageAsset>,
    pub fonts: Vec<EmbeddedFont>,
    pub counter_styles: Vec<CounterStyle>,
    pub scripts: Vec<Script>,
    pub lang: Option<String>,
    pub metadata: Metadata,
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub page_text: Option<String>,
    pub page_text_location: PageTextLocation,
    pub user_password: Option<String>,
    pub owner_password: Option<String>,
    pub aes_encrypt: bool,
    pub pdf_a: bool,
    pub pdf_ua: bool,
    pub px_scale: f32,
    pub debug_layout: bool,
    pub font_subsetting: bool,
    pub tagged: bool,
}

impl Document {
    pub fn from_html(html: &str) -> Self {
        Self::from_html_with_base(html, Path::new("."))
    }

    pub fn from_html_with_base(html: &str, base: &Path) -> Self {
        Self::from_html_with_options(html, base, &Options::default())
    }

    pub fn from_html_with_options(html: &str, base: &Path, options: &Options) -> Self {
        // `Path::new("a.html").parent()` is "", which canonicalize rejects: the chroot then refused every local file.
        let base = if base.as_os_str().is_empty() { Path::new(".") } else { base };
        let document_folder = base.to_path_buf();
        let parsed = Html::parse_document(html);
        let base = resolve_base(&parsed, base);
        let mut metadata = parse_metadata(&parsed);
        let lang = parse_lang(&parsed);
        let scripts = if options.no_javascript {
            Vec::new()
        } else {
            collect_scripts(&parsed)
        };
        if let Some(title) = &options.title {
            metadata.title = Some(title.clone());
        }
        if let Some(author) = &options.author {
            metadata.author = Some(author.clone());
        }
        if let Some(subject) = &options.subject {
            metadata.subject = Some(subject.clone());
        }
        if let Some(keywords) = &options.keywords {
            metadata.keywords = Some(keywords.clone());
        }
        let mut options = options.clone();
        // Like dompdf's chroot: local files stay inside the document's folder unless the caller widens it.
        if options.resource.chroot.is_none() {
            options.resource.chroot = Some(document_folder);
        }
        let provisional_media = MediaContext {
            media_type: options.media_type.clone(),
            width: options.width * options.dpi / 72.0,
            height: options.height * options.dpi / 72.0,
        };
        let page_rules = parse_page_rules(
            &parsed,
            &base,
            options.dpi,
            &provisional_media,
            &options.resource,
        );
        let default_page = page_rules.default.clone();
        if let Some(width) = default_page.width {
            options.width = width;
        }
        if let Some(height) = default_page.height {
            options.height = height;
        }
        if let Some(margin) = default_page.margin {
            options.margin = margin;
        }
        let media = MediaContext {
            media_type: options.media_type.clone(),
            width: options.width * options.dpi / 72.0,
            height: options.height * options.dpi / 72.0,
        };
        let rules = parse_styles(&parsed, &base, &media, &options.resource);
        let font_faces = parse_font_faces(&parsed, &base, &media, &options.resource);
        let counter_styles = parse_counter_styles(&parsed, &base, &media, &options.resource);
        let base_style = Style {
            font_family: options.default_font.clone(),
            px_scale: px_scale(options.dpi),
            containing_width: (options.width - 2.0 * options.margin).max(1.0),
            containing_height: (options.height - 2.0 * options.margin).max(1.0),
            line_height: 1.2,
            ..Style::default()
        };
        let geometry = PageGeometry::uniform(options.width, options.height, options.margin);
        let mut collector = Collector::new(
            geometry,
            &base,
            base_style.px_scale,
            options.image_byte_limit,
            options.resource.clone(),
            page_rules,
            counter_styles.clone(),
        );
        collector.font_height_ratio = options.font_height_ratio;
        collector.pdf_a = options.pdf_a || options.pdf_ua;
        if collector.pdf_a {
            collector.load_pdf_a_fonts();
        }
        let initial_geometry = collector.geometry_for(0);
        collector.pages[0].geometry = initial_geometry;
        collector.apply_geometry(initial_geometry);

        collector.load_fonts(&font_faces);
        if let Some(dir) = &options.font_dir {
            collector.load_font_dir(Path::new(dir));
        }
        walk(
            parsed.root_element(),
            &base_style,
            &rules,
            &mut collector,
            PageBreak::Auto,
        );
        collector.flush_line();
        collector.flush_pending_after();
        // A fixed element repeats on every page after the one it was laid out on.
        for (origin, overlays) in std::mem::take(&mut collector.fixed_overlays) {
            for index in origin + 1..collector.pages.len() {
                collector.pages[index].overlays.extend(overlays.iter().cloned());
            }
        }

        Document {
            pages: collector.pages,
            anchors: collector.anchors,
            bookmarks: collector.bookmarks,
            images: collector.images,
            fonts: collector.fonts,
            counter_styles: collector.counter_styles,
            scripts,
            lang,
            metadata,
            width: options.width,
            height: options.height,
            margin: options.margin,
            page_text: options.page_text.clone(),
            page_text_location: options.page_text_location,
            user_password: options.user_password.clone(),
            owner_password: options.owner_password.clone(),
            aes_encrypt: options.aes_encrypt,
            pdf_a: options.pdf_a,
            pdf_ua: options.pdf_ua,
            px_scale: base_style.px_scale,
            debug_layout: options.debug_layout,
            font_subsetting: options.font_subsetting,
            tagged: options.tagged || options.pdf_ua,
        }
    }
}

fn resolve_base(html: &Html, base: &Path) -> PathBuf {
    let selector = Selector::parse("base[href]").expect("valid selector");
    let Some(element) = html.select(&selector).next() else {
        return base.to_path_buf();
    };
    let Some(href) = element.value().attr("href") else {
        return base.to_path_buf();
    };
    if href.starts_with("data:")
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with("//")
    {
        return base.to_path_buf();
    }

    let joined = base.join(href);
    if href.ends_with('/') {
        joined
    } else {
        joined
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| base.to_path_buf())
    }
}

fn collect_scripts(html: &Html) -> Vec<Script> {
    let mut scripts = Vec::new();
    let mut inline = 0usize;

    for node in html.root_element().descendants() {
        let Some(element) = ElementRef::wrap(node) else {
            continue;
        };
        if element.value().name() == "script" {
            let code = element.text().collect::<String>().trim().to_string();
            if !code.is_empty() {
                scripts.push(Script {
                    name: format!("Script{}", scripts.len() + 1),
                    code,
                });
            }
        }
        for (key, value) in element.value().attrs() {
            if key.starts_with("on") && !value.trim().is_empty() {
                inline += 1;
                scripts.push(Script {
                    name: format!("Inline{inline}"),
                    code: value.to_string(),
                });
            }
        }
    }

    scripts
}

fn inline_script(element: &ElementRef) -> Option<String> {
    let handlers = element
        .value()
        .attrs()
        .filter(|(key, value)| key.starts_with("on") && !value.trim().is_empty())
        .map(|(_, value)| value.to_string())
        .collect::<Vec<_>>();
    (!handlers.is_empty()).then(|| handlers.join(";"))
}

fn element_text(element: &ElementRef) -> String {
    let mut text = String::new();
    collect_element_text(*element, &mut text);
    normalize_title(&text)
}

fn form_control(
    element: &ElementRef,
    style: &Style,
    collector: &Collector,
    width: &mut f32,
    height: &mut f32,
) -> FormControl {
    let tag = element.value().name();
    let input_type = element.attr("type").unwrap_or("text").to_ascii_lowercase();
    let js = inline_script(element);
    let name = element
        .attr("name")
        .or_else(|| element.attr("id"))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("field{}", collector.form_count + 1));
    let required = element.attr("required").is_some();
    let read_only = element.attr("readonly").is_some();
    let max_len = element
        .attr("maxlength")
        .and_then(|value| value.parse().ok());
    let mut value = element.attr("value").unwrap_or_default().to_string();
    if value.is_empty() && matches!(tag, "textarea" | "button") {
        value = element_text(element);
    }

    match tag {
        "textarea" => {
            *width = element
                .attr("cols")
                .and_then(|value| value.parse::<f32>().ok())
                .map(|cols| cols * style.font_size * 0.6)
                .unwrap_or(160.0);
            *height = element
                .attr("rows")
                .and_then(|value| value.parse::<f32>().ok())
                .map(|rows| rows * style.font_size * 1.4)
                .unwrap_or(48.0);
            FormControl::Text {
                name,
                value,
                password: false,
                multiline: true,
                max_len,
                required,
                read_only,
                js,
            }
        }
        "select" => {
            let mut options = Vec::new();
            let mut selected = None;
            for node in element.descendants() {
                let Some(option) = ElementRef::wrap(node) else {
                    continue;
                };
                if option.value().name() != "option" {
                    continue;
                }
                let label = option.text().collect::<String>().trim().to_string();
                if label.is_empty() {
                    continue;
                }
                if option.attr("selected").is_some() && selected.is_none() {
                    selected = Some(label.clone());
                }
                options.push(label);
            }
            *width = options
                .iter()
                .map(|label| label.chars().count())
                .max()
                .map(|len| (len.max(8) as f32) * style.font_size * 0.6 + 18.0)
                .unwrap_or(120.0)
                .min(240.0);
            *height = 20.0;
            FormControl::Choice {
                name,
                options,
                value: selected.or_else(|| (!value.is_empty()).then_some(value)),
                combo: element.attr("multiple").is_none(),
                multiple: element.attr("multiple").is_some(),
                js,
            }
        }
        "button" => {
            let caption = if value.is_empty() {
                "Button".to_string()
            } else {
                value
            };
            *width = (caption.chars().count().max(6) as f32) * style.font_size * 0.6 + 16.0;
            *height = 20.0;
            FormControl::PushButton { name, caption, js }
        }
        _ => match input_type.as_str() {
            "checkbox" => {
                *width = 14.0;
                *height = 14.0;
                FormControl::CheckBox {
                    name,
                    checked: element.attr("checked").is_some(),
                    required,
                    js,
                }
            }
            "radio" => {
                *width = 14.0;
                *height = 14.0;
                FormControl::Radio {
                    name,
                    value,
                    checked: element.attr("checked").is_some(),
                    js,
                }
            }
            "submit" | "button" | "reset" => {
                let caption = if value.is_empty() {
                    match input_type.as_str() {
                        "submit" => "Submit",
                        "reset" => "Reset",
                        _ => "Button",
                    }
                    .to_string()
                } else {
                    value
                };
                *width = (caption.chars().count().max(6) as f32) * style.font_size * 0.6 + 16.0;
                *height = 20.0;
                FormControl::PushButton { name, caption, js }
            }
            _ => {
                if value.is_empty() {
                    value = element_text(element);
                }
                *width = element
                    .attr("size")
                    .and_then(|value| value.parse::<f32>().ok())
                    .map(|size| size * style.font_size * 0.6)
                    .unwrap_or(120.0);
                *height = if input_type == "hidden" { 0.0 } else { 20.0 };
                FormControl::Text {
                    name,
                    value,
                    password: input_type == "password",
                    multiline: false,
                    max_len,
                    required,
                    read_only,
                    js,
                }
            }
        },
    }
}

fn parse_lang(html: &Html) -> Option<String> {
    html.root_element()
        .attr("lang")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn parse_metadata(html: &Html) -> Metadata {
    let title_selector = Selector::parse("title").expect("valid selector");
    let meta_selector = Selector::parse("meta[name]").expect("valid selector");
    let mut metadata = Metadata::default();

    if let Some(element) = html.select(&title_selector).next() {
        let title = element.text().collect::<String>().trim().to_string();
        if !title.is_empty() {
            metadata.title = Some(title);
        }
    }

    for element in html.select(&meta_selector) {
        let value = element.value();
        let Some(name) = value.attr("name") else {
            continue;
        };
        let Some(content) = value.attr("content") else {
            continue;
        };
        let content = content.trim();
        if content.is_empty() {
            continue;
        }

        match name.to_ascii_lowercase().as_str() {
            "author" => metadata.author = Some(content.to_string()),
            "description" => metadata.subject = Some(content.to_string()),
            "keywords" => metadata.keywords = Some(content.to_string()),
            _ => {}
        }
    }

    metadata
}

fn resolve_uri(href: &str, base: &Path) -> String {
    if href.starts_with('#')
        || href.starts_with("data:")
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with("mailto:")
        || href.starts_with("tel:")
        || href.starts_with("//")
    {
        return href.to_string();
    }
    base.join(href).to_string_lossy().into_owned()
}

#[derive(Clone, Copy, Debug)]
struct FloatRect {
    side: Float,
    left: f32,
    width: f32,
    top: f32,
    bottom: f32,
    margin_left: f32,
    margin_right: f32,
    margin_top: f32,
    margin_bottom: f32,
}

#[derive(Clone, Debug)]
struct ListState {
    style: ListStyle,
    counter: i64,
    step: i64,
}

/// Reorders a line's items from logical to visual order using the Unicode
/// bidirectional algorithm (rules L1-L2). Each item is a whole run, so text
/// inside one item keeps its characters in order. Lines with no right-to-left
/// content and a left-to-right base are returned unchanged.
fn visual_order(items: Vec<InlineItem>, rtl: bool) -> Vec<InlineItem> {
    if items.len() < 2 {
        return items;
    }

    let mut text = String::new();
    let mut starts = Vec::with_capacity(items.len());
    for item in &items {
        starts.push(text.len());
        match item {
            InlineItem::Text(run) => text.push_str(&run.text),
            // Images and form controls behave as neutral characters.
            InlineItem::Image(_) | InlineItem::Form(_) => text.push('\u{FFFC}'),
        }
    }

    let base = if rtl { Level::rtl() } else { Level::ltr() };
    let info = BidiInfo::new(&text, Some(base));
    let levels: Vec<u8> = starts
        .iter()
        .map(|&start| {
            info.levels
                .get(start)
                .map_or(base.number(), |level| level.number())
        })
        .collect();

    let highest = levels.iter().copied().max().unwrap_or(0);
    let Some(lowest_odd) = levels.iter().copied().filter(|level| level % 2 == 1).min() else {
        return items;
    };

    let mut order: Vec<usize> = (0..items.len()).collect();
    for level in (lowest_odd..=highest).rev() {
        let mut index = 0;
        while index < order.len() {
            if levels[order[index]] >= level {
                let start = index;
                while index < order.len() && levels[order[index]] >= level {
                    index += 1;
                }
                order[start..index].reverse();
            } else {
                index += 1;
            }
        }
    }

    let mut slots: Vec<Option<InlineItem>> = items.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

/// Splits a word for `font-variant: small-caps`. Lowercase letters become
/// uppercase at a reduced size; other characters keep the original style.
/// Returns nothing when the word has no lowercase letters.
fn small_caps_pieces(word: &str, style: &Style) -> Vec<(String, Style)> {
    if !word.chars().any(char::is_lowercase) {
        return Vec::new();
    }
    let mut small = style.clone();
    small.font_size = style.font_size * SMALL_CAPS_SCALE;

    let mut pieces: Vec<(String, bool)> = Vec::new();
    for ch in word.chars() {
        let lower = ch.is_lowercase();
        let text = if lower {
            ch.to_uppercase().collect::<String>()
        } else {
            ch.to_string()
        };
        match pieces.last_mut() {
            Some((last, last_lower)) if *last_lower == lower => last.push_str(&text),
            _ => pieces.push((text, lower)),
        }
    }
    pieces
        .into_iter()
        .map(|(text, lower)| {
            let piece_style = if lower { small.clone() } else { style.clone() };
            (text, piece_style)
        })
        .collect()
}

struct Collector {
    /// dompdf's fontHeightRatio; scales font height into line boxes and baselines.
    font_height_ratio: f32,
    // Current element nesting depth in `walk`, capped so hostile HTML cannot overflow the stack.
    depth: usize,
    pages: Vec<Page>,
    /// `position: fixed` overlays with the index of the page they were laid out on.
    /// They are copied to every later page when the document is finished.
    fixed_overlays: Vec<(usize, Vec<Overlay>)>,
    /// Set while wrap_line flushes, so the flushed line may be justified.
    wrapping: bool,
    /// The last text ended in whitespace, so the next inline item is preceded by a space.
    pending_space: bool,
    /// The word being pushed follows the previous one with no whitespace between them.
    glue_next: bool,
    anchors: Vec<Anchor>,
    bookmarks: Vec<Bookmark>,
    current: Vec<InlineItem>,
    width: f32,
    height: f32,
    default_geometry: PageGeometry,
    page_rules: PageRules,
    page_name: Option<String>,
    pending_before: f32,
    pending_after: f32,
    pending_indent: f32,
    offset_x: f32,
    offset_y: f32,
    offset_stack: Vec<(f32, f32)>,
    float_left_bottom: f32,
    float_right_bottom: f32,
    floats: Vec<FloatRect>,
    float_indent: f32,
    line_max_width: f32,
    align: TextAlign,
    max_width: f32,
    page_height: f32,
    cursor: f32,
    base: PathBuf,
    images: Vec<ImageAsset>,
    image_cache: HashMap<String, Option<usize>>,
    fonts: Vec<EmbeddedFont>,
    font_cache: HashMap<String, Option<usize>>,
    counter_styles: Vec<CounterStyle>,
    block: BlockStyle,
    style_stack: Vec<BlockStyle>,
    link: Option<String>,
    inline_box: Option<InlineBox>,
    lists: Vec<ListState>,
    struct_role: StructureRole,
    form_count: usize,
    counters: HashMap<String, Vec<i32>>,
    reset_stack: Vec<Vec<String>>,
    break_stack: Vec<BlockBreakState>,
    page_full: bool,
    suppress_breaks: usize,
    px_scale: f32,
    image_byte_limit: Option<usize>,
    policy: ResourcePolicy,
    pdf_a: bool,
}

impl Collector {
    fn new(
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
            wrapping: false,
            pending_space: false,
            glue_next: false,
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
            inline_box: None,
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

    fn geometry_for(&self, index: usize) -> PageGeometry {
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

    fn apply_geometry(&mut self, geometry: PageGeometry) {
        self.max_width = geometry.content_width();
        self.page_height = geometry.content_height();
        if self.current.is_empty() {
            self.line_max_width = self.max_width;
        }
    }

    fn flush_pending_after(&mut self) {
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

    fn new_page(&mut self) {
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

    fn page_is_empty(&self) -> bool {
        self.pages.last().is_some_and(|page| page.lines.is_empty())
    }

    fn break_for_overflow(&mut self) {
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

    fn force_page_break(&mut self) {
        self.pending_after = 0.0;
        self.flush_line();
        if !self.page_is_empty() {
            self.new_page();
            self.pending_before = 0.0;
            self.page_full = true;
        }
    }

    fn check_forced_page_break(&mut self, tag: &str, break_before: PageBreak) {
        if self.page_full || self.suppress_breaks > 0 || tag == "body" || !break_before.is_forced()
        {
            return;
        }
        self.force_page_break();
    }

    fn page_break_allowed(&self) -> bool {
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

    fn push_line(&mut self, mut line: Line) {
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

    fn emit_line(&mut self, mut line: Line) {
        self.flush_pending_after();
        let needed = line.space_before + line.height + line.space_after;
        // `orphans` cannot keep an image on this page: it cannot be split, so it would be cut off.
        let has_image = line.items.iter().any(|item| matches!(item, InlineItem::Image(_)));
        if self.cursor + needed > self.page_height
            && !self.page_is_empty()
            && (has_image || self.page_break_allowed())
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

    fn reserve(&mut self, height: f32, space_before: f32) -> f32 {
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

    /// Ends a line because the next item does not fit. Only such lines are justified:
    /// the last line of a paragraph, or one ended by a newline, keeps the start alignment.
    fn wrap_line(&mut self) {
        self.wrapping = true;
        self.flush_line();
        self.wrapping = false;
    }

    fn new_line(&self, items: Vec<InlineItem>, width: f32, height: f32) -> Line {
        Line {
            items,
            width,
            height,
            space_before: self.pending_before,
            space_after: 0.0,
            top: 0.0,
            left: 0.0,
            align: if self.align == TextAlign::Justify && !self.wrapping {
                if self.block.rtl { TextAlign::Right } else { TextAlign::Left }
            } else {
                self.align
            },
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
            box_extend: [0.0; 2],
        }
    }

    fn emit_empty_line(&mut self, height: f32) {
        let mut line = self.new_line(Vec::new(), 0.0, height);
        line.background_width = Some(self.block.content_width.unwrap_or(self.max_width));
        self.pending_before = 0.0;
        self.emit_line(line);
    }

    fn flush_line(&mut self) {
        if self.current.is_empty() {
            return;
        }

        let items = visual_order(std::mem::take(&mut self.current), self.block.rtl);
        let line = self.new_line(items, self.width, self.height);

        self.width = 0.0;
        self.height = 0.0;
        self.pending_before = 0.0;
        self.emit_line(line);
    }

    fn start_block(&mut self, style: &Style, break_before: PageBreak) {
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
        // Where the content starts: past the pending margin, border and padding. height/min-height measure from here.
        self.block.cursor_start = self.cursor + self.pending_before;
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
        self.block.box_top = self.cursor + self.offset_y + self.pending_before
            - border_top
            - padding_top;
        self.block.saved_align = self.align;
        self.block.saved_max_width = self.max_width;
        let horizontal_extra = border_left + border_right + padding_left + padding_right;
        self.max_width = match style.width_pt() {
            Some(width) => width,
            None => (self.max_width - style.margin_left_pt() - style.margin_right_pt()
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

    fn end_block(&mut self, style: &Style) {
        self.flush_line();
        if let Some(height) = style.height_pt()
            && height > 0.0
            && (self.block.background.is_some() || self.block.border.is_some())
            && self.block.start
                == (self.pages.len().saturating_sub(1), self.pages.last().map_or(0, |page| page.lines.len()))
        {
            self.emit_empty_line(height);
        }
        let mut min_extra = 0.0;
        if let Some(target) = style.height_pt() {
            let used = (self.cursor - self.block.cursor_start).max(0.0);
            if target > used {
                min_extra = target - used;
                self.cursor += min_extra;
            }
        }
        self.box_around_tables(style);
        if !self.extend_block_box(min_extra) && min_extra > 0.0 {
            if let Some(last) = self.pages.last_mut().and_then(|page| page.lines.last_mut()) {
                last.space_after = last.space_after.max(min_extra);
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
    /// Grows the border/background box of this block's first line up by its top padding and
    /// of its last line down by its bottom padding plus `extra_bottom` (min-height), so the
    /// box encloses the padding the cursor already left room for. Returns false when the
    /// block draws no box, or none of its lines carry it.
    fn extend_block_box(&mut self, extra_bottom: f32) -> bool {
        let block = &self.block;
        if block.border.is_none() && block.background.is_none() && block.background_image.is_none() {
            return false;
        }
        let (border, background, top, bottom) = (block.border, block.background, block.padding_top, block.padding_bottom);
        let (start_page, start_line) = block.start;
        let mut owned = Vec::new();
        for (page_index, page) in self.pages.iter().enumerate().skip(start_page) {
            let skip = if page_index == start_page { start_line } else { 0 };
            for (line_index, line) in page.lines.iter().enumerate().skip(skip) {
                // Lines of nested blocks carry their own box, not this one.
                if line.border == border && line.background == background && line.padding_top == top && line.padding_bottom == bottom {
                    owned.push((page_index, line_index));
                }
            }
        }
        let (Some(&(first_page, first_line)), Some(&(last_page, last_line))) = (owned.first(), owned.last()) else {
            return false;
        };
        self.pages[first_page].lines[first_line].box_extend[0] = top;
        self.pages[last_page].lines[last_line].box_extend[1] = bottom + extra_bottom;
        true
    }

    /// A bordered block holding only table cells has no line of its own to carry the border,
    /// so it gets one box over its whole height.
    /// shortcut: skipped when the block spans pages.
    fn box_around_tables(&mut self, style: &Style) {
        let Some(border) = self.block.border else {
            return;
        };
        let (start_page, start_line) = self.block.start;
        let Some(page) = self.pages.get(start_page).filter(|_| start_page + 1 == self.pages.len()) else {
            return;
        };
        let inside = &page.lines[start_line.min(page.lines.len())..];
        if inside.is_empty() || inside.iter().any(|line| line.border == Some(border)) {
            return;
        }
        let edges = border.side_width(0) + style.padding_top_pt();
        let top = inside.iter().map(|line| line.top).fold(f32::MAX, f32::min) - edges;
        let height = self.cursor + self.offset_y - top;
        let width = self.block.box_width;
        let mut line = self.new_line(Vec::new(), width, height.max(0.0));
        line.top = top;
        line.left = self.offset_x;
        line.border = Some(border);
        line.background_width = Some(width);
        self.pages[start_page].lines.insert(start_line, line);
    }

    fn trim_block_border_edges(&mut self, style: &Style) {
        let Some(border) = style.border else {
            return;
        };
        let (start_page, start_line) = self.block.start;
        let mut bordered: Vec<(usize, usize)> = Vec::new();
        for (page_index, page) in self.pages.iter().enumerate().skip(start_page) {
            let skip = if page_index == start_page { start_line } else { 0 };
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
    fn apply_block_effects(&mut self, style: &Style) {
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
            let matrix = transform_matrix(&self.block.transform, width, height, font_size, px_scale);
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

    fn font_id(&self, style: &Style) -> FontId {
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

    fn transform_text(&self, text: &str, style: &Style) -> String {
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
    fn font_vertical_metrics(&self, style: &Style) -> (f32, f32) {
        match self.font_id(style) {
            FontId::Builtin(kind) => builtin_vertical_metrics(kind),
            FontId::Embedded(index) => {
                let font = &self.fonts[index];
                (font.ascent, font.descent)
            }
        }
    }

    /// dompdf line box height for text: line-height * fontHeightRatio * (ascent - descent) * size.
    fn text_line_height(&self, style: &Style) -> f32 {
        let (ascent, descent) = self.font_vertical_metrics(style);
        style.line_height * self.font_height_ratio * (ascent - descent) * style.font_size
    }

    /// Distance from the baseline to the bottom of the line box, in points.
    fn text_descent(&self, style: &Style) -> f32 {
        let (_, descent) = self.font_vertical_metrics(style);
        -descent * self.font_height_ratio * style.font_size
    }

    fn text_width(&self, text: &str, style: &Style) -> f32 {
        let spacing = style.letter_spacing_pt();
        measure(text, style.font_size, self.font_id(style), &self.fonts)
            + spacing * text.chars().count() as f32
    }

    fn space_width(&self, style: &Style) -> f32 {
        self.text_width(" ", style) + style.word_spacing_pt()
    }

    fn prepare_line(&mut self, line_height: f32) {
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

    fn push_text(&mut self, text: &str, style: &Style) {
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

    fn push_text_words(&mut self, text: &str, style: &Style) {
        let space_width = self.space_width(style);
        let wrap = style.white_space != WhiteSpace::Nowrap;

        let line_height = self.text_line_height(style);
        // A space separates two words only where the source has whitespace: `<b>Rabu</b>,` has none.
        let pending = std::mem::take(&mut self.pending_space);
        let mut space = pending || text.starts_with(char::is_whitespace);
        if text.is_empty() {
            self.pending_space = pending;
        } else {
            self.pending_space = text.ends_with(char::is_whitespace);
        }
        for word in text.split_whitespace() {
            self.prepare_line(line_height);
            let glued = !std::mem::replace(&mut space, true);
            if word.contains(SOFT_HYPHEN) {
                self.glue_next = glued;
                self.push_soft_hyphen_word(word, style, line_height, wrap, space_width);
                self.glue_next = false;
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
            let extra = if self.current.is_empty() || glued {
                0.0
            } else {
                space_width
            };

            // shortcut: a glued word that overflows stays on the line; a browser would move the whole glued run.
            if wrap
                && !self.current.is_empty()
                && !glued
                && self.width + extra + word_width > self.line_max_width
            {
                self.wrap_line();
                self.prepare_line(line_height);
            }

            if !self.current.is_empty() && !glued {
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
    fn push_soft_hyphen_word(
        &mut self,
        word: &str,
        style: &Style,
        line_height: f32,
        wrap: bool,
        space_width: f32,
    ) {
        let mut rest = word.to_string();
        let mut needs_space = !self.current.is_empty() && !self.glue_next;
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
                    self.wrap_line();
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
                    self.wrap_line();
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

    fn push_wrapped_word(&mut self, word: &str, style: &Style, line_height: f32) {
        let mut chunk = String::new();
        for ch in word.chars() {
            chunk.push(ch);
            let width = self.text_width(&chunk, style);
            if self.width + width > self.line_max_width && chunk.chars().count() > 1 {
                chunk.pop();
                let width = self.text_width(&chunk, style);
                self.push_run(&chunk, style, width);
                self.wrap_line();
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
    fn push_text_pre_wrap(&mut self, text: &str, style: &Style) {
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
                    self.wrap_line();
                    self.prepare_line(line_height);
                }
                self.push_run(word, style, width);
            }
        }
        self.height = self.height.max(line_height);
    }

    fn push_text_pre(&mut self, text: &str, style: &Style) {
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

    fn push_pre_word(&mut self, word: &str, style: &Style) {
        if !word.is_empty() {
            let width = self.text_width(word, style);
            self.push_run(word, style, width);
        }
    }

    fn push_run(&mut self, text: &str, style: &Style, width: f32) {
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
            background: self.inline_box,
        }));
        // A raised or lowered run needs room, so the line grows by its rise.
        self.height = self
            .height
            .max(self.text_line_height(style) + style.baseline_shift.abs());
        self.width += width;
    }

    fn load_image_index(&mut self, src: &str) -> Option<usize> {
        let key = src.to_string();
        if let Some(cached) = self.image_cache.get(&key) {
            return *cached;
        }

        let loaded = read_bytes(src, &self.base, &self.policy)
            .and_then(|bytes| {
                if self
                    .image_byte_limit
                    .is_some_and(|limit| bytes.len() > limit)
                {
                    return None;
                }
                // Sniff the bytes, not the name: `data:image/svg+xml;base64,` and `x.svg?v=2` are SVG too.
                load_image_bytes(&bytes).or_else(|| {
                    String::from_utf8(bytes)
                        .ok()
                        .and_then(|text| render_svg(&text))
                })
            })
            .map(|asset| {
                self.images.push(asset);
                self.images.len() - 1
            });
        self.image_cache.insert(key, loaded);
        loaded
    }

    fn push_image(
        &mut self,
        src: &str,
        alt: &str,
        attr_width: Option<f32>,
        attr_height: Option<f32>,
        style: &Style,
    ) {
        let index = match self.load_image_index(src) {
            Some(index) => index,
            // Like dompdf, a missing or unreadable image shows the broken-image
            // placeholder at the same size. Fall back to the alt text only when the
            // placeholder itself cannot be decoded.
            None => match self.broken_image_index() {
                Some(index) => index,
                None => {
                    self.push_text(alt, style);
                    return;
                }
            },
        };

        let asset = &self.images[index];
        let natural = (asset.width as f32 * self.px_scale, asset.height as f32 * self.px_scale);
        let (width, height) = match (attr_width, attr_height) {
            (Some(width), Some(height)) => (width, height),
            (Some(width), None) => (width, width * natural.1 / natural.0),
            (None, Some(height)) => (height * natural.0 / natural.1, height),
            (None, None) => natural,
        };
        let (width, height) =
            style.constrain_replaced(width, height, (attr_width.is_none(), attr_height.is_none()));
        self.push_image_item(index, Some(width), Some(height), style);
    }

    fn broken_image_index(&mut self) -> Option<usize> {
        const KEY: &str = "\u{0}broken-image";
        if let Some(cached) = self.image_cache.get(KEY) {
            return *cached;
        }
        let loaded = load_image_bytes(BROKEN_IMAGE_PNG).map(|asset| {
            self.images.push(asset);
            self.images.len() - 1
        });
        self.image_cache.insert(KEY.to_string(), loaded);
        loaded
    }

    fn push_image_item(
        &mut self,
        index: usize,
        attr_width: Option<f32>,
        attr_height: Option<f32>,
        style: &Style,
    ) {
        let asset = &self.images[index];
        let natural_width = asset.width as f32 * self.px_scale;
        let natural_height = asset.height as f32 * self.px_scale;
        let (width, height) = match (attr_width, attr_height) {
            (Some(width), Some(height)) => (width, height),
            (Some(width), None) => (width, width * natural_height / natural_width),
            (None, Some(height)) => (height * natural_width / natural_height, height),
            (None, None) => (natural_width, natural_height),
        };

        let line_height = height.max(self.text_line_height(style));
        self.prepare_line(line_height);
        if !self.current.is_empty() && self.width + width > self.line_max_width {
            self.wrap_line();
            self.prepare_line(line_height);
        }

        if std::mem::take(&mut self.pending_space) && !self.current.is_empty() {
            let space = self.space_width(style);
            self.push_run(" ", style, space);
        }
        self.current.push(InlineItem::Image(ImageItem {
            image: index,
            width,
            height,
            link: self.link.clone(),
            visible: !style.visibility_hidden,
        }));
        self.width += width;
        self.height = self
            .height
            .max(height)
            .max(self.text_line_height(style));
    }

    fn push_form_item(&mut self, control: FormControl, width: f32, height: f32, style: &Style) {
        let line_height = height.max(self.text_line_height(style));
        self.prepare_line(line_height);
        if !self.current.is_empty() && self.width + width > self.line_max_width {
            self.wrap_line();
            self.prepare_line(line_height);
        }
        if std::mem::take(&mut self.pending_space) && !self.current.is_empty() {
            let space = self.space_width(style);
            self.push_run(" ", style, space);
        }
        self.current.push(InlineItem::Form(FormItem {
            control,
            width,
            height,
            visible: !style.visibility_hidden,
        }));
        self.width += width;
        self.height = self
            .height
            .max(height)
            .max(self.text_line_height(style));
    }

    /// Loads the bundled DejaVu Sans family the first time text asks for it, so
    /// `font-family: "DejaVu Sans"` works without a font file. Other families are not bundled.
    fn ensure_bundled_font(&mut self, family: &str) {
        let first = family
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches(['"', '\'']);
        if !first.eq_ignore_ascii_case("DejaVu Sans")
            || self
                .fonts
                .iter()
                .any(|font| font.family.eq_ignore_ascii_case("DejaVu Sans"))
        {
            return;
        }
        let variants = [
            (false, false, PDFA_FONT_BYTES),
            (true, false, DEJAVU_SANS_BOLD),
            (false, true, DEJAVU_SANS_OBLIQUE),
            (true, true, DEJAVU_SANS_BOLD_OBLIQUE),
        ];
        for (bold, italic, bytes) in variants {
            if let Some(font) = load_font("DejaVu Sans", bytes, bold, italic) {
                self.fonts.push(font);
            }
        }
    }

    fn load_pdf_a_fonts(&mut self) {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            if let Some(font) = load_pdf_a_font(bold, italic) {
                self.fonts.push(font);
            }
        }
    }

    /// Registers every font file in `dir` under the family name stored in the
    /// font. Fonts already loaded through `@font-face` keep precedence.
    fn load_font_dir(&mut self, dir: &Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| {
                            matches!(
                                ext.to_ascii_lowercase().as_str(),
                                "ttf" | "otf" | "woff" | "woff2"
                            )
                        })
            })
            .collect::<Vec<_>>();
        paths.sort();

        for path in paths {
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Some(decoded) = decode_font_bytes(&bytes) else {
                continue;
            };
            let Ok(face) = Face::parse(&decoded, 0) else {
                continue;
            };
            let Some(family) = face
                .names()
                .into_iter()
                .find(|name| name.name_id == ttf_parser::name_id::FAMILY && name.is_unicode())
                .and_then(|name| name.to_string())
            else {
                continue;
            };
            let bold = face.is_bold();
            let italic = face.is_italic();
            let key = format!("{}|{}|{}", family.to_ascii_lowercase(), bold, italic);
            if self.font_cache.contains_key(&key) {
                continue;
            }
            let loaded = load_font(&family, &bytes, bold, italic).map(|font| {
                self.fonts.push(font);
                self.fonts.len() - 1
            });
            self.font_cache.insert(key, loaded);
        }
    }

    fn load_fonts(&mut self, faces: &[FontFace]) {
        for face in faces {
            let key = format!(
                "{}|{}|{}",
                face.family.to_ascii_lowercase(),
                face.bold,
                face.italic
            );
            if !self.font_cache.contains_key(&key) {
                let loaded = read_bytes(&face.src, &face.base, &self.policy)
                    .and_then(|bytes| load_font(&face.family, &bytes, face.bold, face.italic))
                    .map(|font| {
                        self.fonts.push(font);
                        self.fonts.len() - 1
                    });
                self.font_cache.insert(key, loaded);
            }
        }
    }
}

fn load_image_bytes(bytes: &[u8]) -> Option<ImageAsset> {
    let decoded = image::load_from_memory(bytes).ok()?;
    // Decoding a photo and re-deflating its pixels makes it about 10x larger than the JPEG it came from.
    let jpeg = (image::guess_format(bytes).ok() == Some(image::ImageFormat::Jpeg)
        && decoded.color() == image::ColorType::Rgb8)
        .then(|| bytes.to_vec());
    let image = decoded.to_rgba8();
    let (width, height) = image.dimensions();
    let rgba = image.into_raw();
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    let mut alpha = Vec::with_capacity(width as usize * height as usize);
    let mut has_alpha = false;

    for channel in rgba.as_chunks::<4>().0 {
        pixels.extend_from_slice(&channel[..3]);
        alpha.push(channel[3]);
        has_alpha |= channel[3] != 255;
    }

    Some(ImageAsset {
        width,
        height,
        pixels,
        alpha: has_alpha.then_some(alpha),
        vector: None,
        jpeg,
    })
}

fn render_svg(svg: &str) -> Option<ImageAsset> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let width = tree.size().width().max(1.0) as u32;
    let height = tree.size().height().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let mut asset = load_image_bytes(&pixmap.encode_png().ok()?)?;
    asset.vector = Some(vector_svg(&tree));
    Some(asset)
}

/// Converts an SVG tree into paths. Gradients use their first stop colour, and
/// clip paths, masks, filters, images and text are not drawn, so the result
/// approximates the raster output.
fn vector_svg(tree: &resvg::usvg::Tree) -> VectorImage {
    let size = tree.size();
    let mut paths = Vec::new();
    collect_vector_paths(tree.root(), 1.0, &mut paths);
    VectorImage {
        width: size.width(),
        height: size.height(),
        paths,
    }
}

fn collect_vector_paths(
    group: &resvg::usvg::Group,
    parent_alpha: f32,
    paths: &mut Vec<VectorPath>,
) {
    use resvg::usvg::Node;

    let alpha = parent_alpha * group.opacity().get();
    for node in group.children() {
        match node {
            Node::Group(child) => collect_vector_paths(child, alpha, paths),
            Node::Path(path) => {
                if let Some(vector) = vector_path(path, alpha) {
                    paths.push(vector);
                }
            }
            Node::Image(_) | Node::Text(_) => {}
        }
    }
}

fn vector_path(path: &resvg::usvg::Path, group_alpha: f32) -> Option<VectorPath> {
    use resvg::usvg::FillRule;

    if !path.is_visible() {
        return None;
    }
    let transform = path.abs_transform();
    let mut segments = Vec::new();
    let mut current = [0.0f32; 2];
    let mut start = [0.0f32; 2];
    let map = |x: f32, y: f32| -> [f32; 2] {
        [
            transform.sx * x + transform.kx * y + transform.tx,
            transform.ky * x + transform.sy * y + transform.ty,
        ]
    };
    for segment in path.data().segments() {
        use resvg::tiny_skia::PathSegment;
        match segment {
            PathSegment::MoveTo(point) => {
                current = map(point.x, point.y);
                start = current;
                segments.push(VectorSegment::Move(current));
            }
            PathSegment::LineTo(point) => {
                current = map(point.x, point.y);
                segments.push(VectorSegment::Line(current));
            }
            PathSegment::QuadTo(control, end) => {
                // Elevate the quadratic curve to a cubic one.
                let control = map(control.x, control.y);
                let end = map(end.x, end.y);
                let first = [
                    current[0] + 2.0 / 3.0 * (control[0] - current[0]),
                    current[1] + 2.0 / 3.0 * (control[1] - current[1]),
                ];
                let second = [
                    end[0] + 2.0 / 3.0 * (control[0] - end[0]),
                    end[1] + 2.0 / 3.0 * (control[1] - end[1]),
                ];
                segments.push(VectorSegment::Cubic(first, second, end));
                current = end;
            }
            PathSegment::CubicTo(first, second, end) => {
                let first = map(first.x, first.y);
                let second = map(second.x, second.y);
                let end = map(end.x, end.y);
                segments.push(VectorSegment::Cubic(first, second, end));
                current = end;
            }
            PathSegment::Close => {
                segments.push(VectorSegment::Close);
                current = start;
            }
        }
    }
    if segments.is_empty() {
        return None;
    }

    let scale = (transform.sx * transform.sy - transform.kx * transform.ky)
        .abs()
        .sqrt();
    let fill = path
        .fill()
        .and_then(|fill| vector_paint(fill.paint(), fill.opacity().get() * group_alpha));
    let even_odd = path
        .fill()
        .is_some_and(|fill| fill.rule() == FillRule::EvenOdd);
    let stroke = path.stroke().and_then(|stroke| {
        vector_paint(stroke.paint(), stroke.opacity().get() * group_alpha)
            .map(|paint| (paint, stroke.width().get() * scale))
    });
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    Some(VectorPath {
        segments,
        fill,
        even_odd,
        stroke,
    })
}

fn vector_paint(paint: &resvg::usvg::Paint, alpha: f32) -> Option<VectorPaint> {
    use resvg::usvg::Paint;

    let color = match paint {
        Paint::Color(color) => *color,
        Paint::LinearGradient(gradient) => gradient.stops().first()?.color(),
        Paint::RadialGradient(gradient) => gradient.stops().first()?.color(),
        Paint::Pattern(_) => return None,
    };
    Some(VectorPaint {
        color: [
            color.red as f32 / 255.0,
            color.green as f32 / 255.0,
            color.blue as f32 / 255.0,
        ],
        alpha: alpha.clamp(0.0, 1.0),
    })
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_be_bytes());
}

fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_be_bytes());
}

fn decode_font_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.get(0..4)? {
        b"wOFF" => decode_woff1(bytes),
        b"wOF2" => decode_woff2(bytes),
        _ => Some(bytes.to_vec()),
    }
}

fn decode_woff1(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 44 {
        return None;
    }
    let flavor = read_u32(bytes, 4)?;
    let num_tables = read_u16(bytes, 12)? as usize;
    let total_sfnt_size = read_u32(bytes, 16)? as usize;
    let mut records = Vec::with_capacity(num_tables);

    for index in 0..num_tables {
        let base = 44 + index * 20;
        let tag = read_u32(bytes, base)?;
        let offset = read_u32(bytes, base + 4)? as usize;
        let compressed = read_u32(bytes, base + 8)? as usize;
        let original = read_u32(bytes, base + 12)? as usize;
        let checksum = read_u32(bytes, base + 16)?;
        let source = bytes.get(offset..offset.checked_add(compressed)?)?;
        let data = if compressed < original {
            let mut decoder = flate2::read::ZlibDecoder::new(source);
            let mut data = Vec::with_capacity(original);
            decoder.read_to_end(&mut data).ok()?;
            data
        } else {
            source.to_vec()
        };
        if data.len() != original {
            return None;
        }
        records.push((tag, checksum, data));
    }
    records.sort_by_key(|record| record.0);

    let mut search_range = 16usize;
    let mut entry_selector = 0u16;
    while search_range * 2 <= num_tables * 16 {
        search_range *= 2;
        entry_selector += 1;
    }
    let range_shift = (num_tables * 16).saturating_sub(search_range);
    let mut output = Vec::with_capacity(total_sfnt_size.max(12 + num_tables * 16));
    push_u32(&mut output, flavor);
    push_u16(&mut output, num_tables as u16);
    push_u16(&mut output, search_range as u16);
    push_u16(&mut output, entry_selector);
    push_u16(&mut output, range_shift as u16);

    let mut offset = 12 + num_tables * 16;
    for (tag, checksum, data) in &records {
        push_u32(&mut output, *tag);
        push_u32(&mut output, *checksum);
        push_u32(&mut output, offset as u32);
        push_u32(&mut output, data.len() as u32);
        offset += data.len() + (4 - data.len() % 4) % 4;
    }
    for (_, _, data) in &records {
        output.extend_from_slice(data);
        let padding = (4 - data.len() % 4) % 4;
        output.resize(output.len() + padding, 0);
    }

    Some(output)
}

struct Woff2Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Woff2Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn rest(&self) -> &'a [u8] {
        self.data.get(self.pos..).unwrap_or_default()
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        self.pos = self.pos.checked_add(count)?;
        if self.pos <= self.data.len() {
            Some(())
        } else {
            None
        }
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let slice = self.data.get(self.pos..self.pos.checked_add(count)?)?;
        self.pos += count;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    fn u16(&mut self) -> Option<u16> {
        let value = read_u16(self.data, self.pos)?;
        self.pos += 2;
        Some(value)
    }

    fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }

    fn u32(&mut self) -> Option<u32> {
        let value = read_u32(self.data, self.pos)?;
        self.pos += 4;
        Some(value)
    }

    fn u255(&mut self) -> Option<u16> {
        match self.u8()? {
            253 => Some(((self.u8()? as u16) << 8) | self.u8()? as u16),
            254 => self.u8().map(|value| value as u16 + 506),
            255 => self.u8().map(|value| value as u16 + 253),
            value => Some(value as u16),
        }
    }
}

type Woff2GlyfResult = (Vec<u8>, Vec<u8>, Vec<i16>, usize);

#[derive(Clone)]
struct Woff2Table {
    tag: u32,
    encoded_len: u32,
    transform: u8,
    data: Option<Vec<u8>>,
}

fn decode_woff2(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 48 {
        return None;
    }
    let flavor = read_u32(bytes, 4)?;
    let num_tables = read_u16(bytes, 12)? as usize;
    let total_compressed = read_u32(bytes, 20)? as usize;
    let mut dir_pos = 48usize;
    let mut tables = Vec::with_capacity(num_tables);

    for _ in 0..num_tables {
        let flags = *bytes.get(dir_pos)?;
        dir_pos += 1;
        let tag = if flags & 0x3f == 63 {
            let tag = read_u32(bytes, dir_pos)?;
            dir_pos += 4;
            tag
        } else {
            woff2_known_tag((flags & 0x3f) as usize)?
        };
        let transform = flags >> 6;
        let valid = match tag {
            tag if tag == tag::GLYF || tag == tag::LOCA => transform == 0 || transform == 3,
            tag if tag == tag::HMTX => transform == 0 || transform == 1,
            _ => transform == 0,
        };
        if !valid {
            return None;
        }
        let orig_len = read_woff2_base128(bytes, &mut dir_pos)?;
        let non_null = if tag == tag::GLYF || tag == tag::LOCA {
            transform != 3
        } else {
            transform != 0
        };
        let transform_len = if non_null {
            read_woff2_base128(bytes, &mut dir_pos)?
        } else {
            0
        };
        if tag == tag::LOCA && transform == 0 && transform_len != 0 {
            return None;
        }
        let encoded_len = if non_null { transform_len } else { orig_len };
        tables.push(Woff2Table {
            tag,
            encoded_len,
            transform,
            data: None,
        });
    }

    let compressed = bytes.get(dir_pos..dir_pos.checked_add(total_compressed)?)?;
    let mut decompressed = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .read_to_end(&mut decompressed)
        .ok()?;
    let mut stream = Woff2Reader::new(&decompressed);
    let mut glyf_result: Option<Woff2GlyfResult> = None;

    for table in &mut tables {
        if table.tag == tag::LOCA && table.transform == 0 {
            continue;
        }
        let encoded = stream.take(table.encoded_len as usize)?;
        if table.tag == tag::GLYF && table.transform == 0 {
            glyf_result = Some(inverse_woff2_glyf(encoded)?);
        } else {
            table.data = Some(encoded.to_vec());
        }
    }

    if let Some((glyf, loca, xmins, num_glyphs)) = glyf_result {
        for table in &mut tables {
            if table.tag == tag::GLYF {
                table.data = Some(glyf.clone());
            } else if table.tag == tag::LOCA {
                table.data = Some(loca.clone());
            }
        }
        let maxp = tables
            .iter()
            .find(|table| table.tag == tag::MAXP)
            .and_then(|table| table.data.as_deref())
            .and_then(|data| read_u16(data, 4))
            .unwrap_or(num_glyphs as u16) as usize;
        let hhea = tables
            .iter()
            .find(|table| table.tag == tag::HHEA)
            .and_then(|table| table.data.as_deref())
            .and_then(|data| read_u16(data, 34))
            .unwrap_or(maxp as u16) as usize;
        for table in &mut tables {
            if table.tag == tag::HMTX && table.transform == 1 {
                let encoded = table.data.take()?;
                table.data = Some(inverse_woff2_hmtx(&encoded, maxp, hhea, &xmins)?);
            }
        }
    }

    let output_tables = tables
        .into_iter()
        .filter_map(|table| table.data.map(|data| (table.tag, data)))
        .collect::<Vec<_>>();
    build_woff2_sfnt(flavor, output_tables)
}

fn inverse_woff2_glyf(data: &[u8]) -> Option<Woff2GlyfResult> {
    let mut reader = Woff2Reader::new(data);
    reader.u16()?;
    let option_flags = reader.u16()?;
    let num_glyphs = reader.u16()? as usize;
    let index_format = reader.u16()?;
    let sizes = [
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
    ];
    let contours = reader.take(sizes[0])?;
    let points = reader.take(sizes[1])?;
    let mut points_reader = Woff2Reader::new(points);
    let flags = reader.take(sizes[2])?;
    let glyphs = reader.take(sizes[3])?;
    let mut glyph_reader = Woff2Reader::new(glyphs);
    let composites = reader.take(sizes[4])?;
    let mut composite_reader = Woff2Reader::new(composites);
    let bbox_data = reader.take(sizes[5])?;
    let bitmap_len = num_glyphs.div_ceil(32) * 4;
    let bbox_bitmap = bbox_data.get(..bitmap_len)?;
    let mut bbox_reader = Woff2Reader::new(bbox_data.get(bitmap_len..)?);
    let instructions = reader.take(sizes[6])?;
    let overlap = if option_flags & 1 != 0 {
        reader.take(num_glyphs.div_ceil(8))?
    } else {
        &[]
    };

    let mut glyf = Vec::new();
    let mut offsets = Vec::with_capacity(num_glyphs + 1);
    let mut xmins = vec![0i16; num_glyphs];
    let mut flags_pos = 0usize;
    let mut instruction_pos = 0usize;
    let mut contour_pos = 0usize;

    for (glyph, xmin) in xmins.iter_mut().enumerate() {
        offsets.push(glyf.len() as u32);
        let mut contour_reader = Woff2Reader::new(contours.get(contour_pos..)?);
        let n_contours = contour_reader.i16()?;
        contour_pos += 2;
        let explicit_bbox = bbox_bitmap
            .get(glyph >> 3)
            .is_some_and(|byte| byte & (0x80 >> (glyph & 7)) != 0);
        let bbox = if explicit_bbox {
            [
                bbox_reader.i16()?,
                bbox_reader.i16()?,
                bbox_reader.i16()?,
                bbox_reader.i16()?,
            ]
        } else {
            [0, 0, 0, 0]
        };

        if n_contours == 0 {
            if explicit_bbox {
                return None;
            }
        } else if n_contours > 0 {
            let n_contours = n_contours as usize;
            let mut end_points = Vec::with_capacity(n_contours);
            let mut point_count = 0usize;
            for _ in 0..n_contours {
                point_count = point_count.checked_add(points_reader.u255()? as usize)?;
                end_points.push((point_count - 1) as u16);
            }
            let point_flags = flags.get(flags_pos..flags_pos.checked_add(point_count)?)?;
            flags_pos += point_count;
            let mut x = 0i32;
            let mut y = 0i32;
            let mut positions = Vec::with_capacity(point_count);
            let mut output_flags = Vec::with_capacity(point_count);
            let mut x_deltas = Vec::with_capacity(point_count);
            let mut y_deltas = Vec::with_capacity(point_count);
            for &point_flag in point_flags {
                let (dx, dy, consumed) =
                    decode_woff2_triplet(point_flag & 0x7f, glyph_reader.rest())?;
                glyph_reader.skip(consumed)?;
                x += dx;
                y += dy;
                positions.push((x, y));
                x_deltas.push(dx as i16);
                y_deltas.push(dy as i16);
                output_flags.push(if point_flag & 0x80 == 0 { 1 } else { 0 });
            }
            let instruction_length = glyph_reader.u255()? as usize;
            let instructions = instructions
                .get(instruction_pos..instruction_pos.checked_add(instruction_length)?)?;
            instruction_pos += instruction_length;
            let bbox = if explicit_bbox {
                bbox
            } else {
                let x_min = positions.iter().map(|point| point.0).min().unwrap_or(0);
                let x_max = positions.iter().map(|point| point.0).max().unwrap_or(0);
                let y_min = positions.iter().map(|point| point.1).min().unwrap_or(0);
                let y_max = positions.iter().map(|point| point.1).max().unwrap_or(0);
                [x_min as i16, y_min as i16, x_max as i16, y_max as i16]
            };
            if overlap
                .get(glyph >> 3)
                .is_some_and(|byte| byte & (0x80 >> (glyph & 7)) != 0)
                && !output_flags.is_empty()
            {
                output_flags[0] |= 0x40;
            }
            push_u16(&mut glyf, n_contours as u16);
            for value in bbox {
                push_i16(&mut glyf, value);
            }
            for end in end_points {
                push_u16(&mut glyf, end);
            }
            push_u16(&mut glyf, instruction_length as u16);
            glyf.extend_from_slice(instructions);
            glyf.extend_from_slice(&output_flags);
            for delta in x_deltas {
                push_i16(&mut glyf, delta);
            }
            for delta in y_deltas {
                push_i16(&mut glyf, delta);
            }
            *xmin = bbox[0];
        } else if n_contours == -1 {
            if !explicit_bbox {
                return None;
            }
            let component_start = composite_reader.pos;
            let mut have_instructions = false;
            loop {
                let flags = composite_reader.u16()?;
                composite_reader.u16()?;
                let argument_bytes = if flags & 1 != 0 { 4 } else { 2 };
                composite_reader.skip(argument_bytes)?;
                if flags & 8 != 0 {
                    composite_reader.skip(2)?;
                } else if flags & 0x40 != 0 {
                    composite_reader.skip(4)?;
                } else if flags & 0x80 != 0 {
                    composite_reader.skip(8)?;
                }
                have_instructions |= flags & 0x100 != 0;
                if flags & 0x20 == 0 {
                    break;
                }
            }
            let component = composites.get(component_start..composite_reader.pos)?;
            let instruction_length = if have_instructions {
                glyph_reader.u255()? as usize
            } else {
                0
            };
            let instructions = instructions
                .get(instruction_pos..instruction_pos.checked_add(instruction_length)?)?;
            instruction_pos += instruction_length;
            push_u16(&mut glyf, 0xffff);
            for value in bbox {
                push_i16(&mut glyf, value);
            }
            glyf.extend_from_slice(component);
            if have_instructions {
                push_u16(&mut glyf, instruction_length as u16);
                glyf.extend_from_slice(instructions);
            }
            *xmin = bbox[0];
        } else {
            return None;
        }

        while glyf.len() % 4 != 0 {
            glyf.push(0);
        }
    }
    offsets.push(glyf.len() as u32);

    let loca = if index_format == 0 {
        let mut loca = Vec::with_capacity(offsets.len() * 2);
        for offset in offsets {
            push_u16(&mut loca, (offset / 2) as u16);
        }
        loca
    } else {
        let mut loca = Vec::with_capacity(offsets.len() * 4);
        for offset in offsets {
            push_u32(&mut loca, offset);
        }
        loca
    };
    Some((glyf, loca, xmins, num_glyphs))
}

fn decode_woff2_triplet(index: u8, data: &[u8]) -> Option<(i32, i32, usize)> {
    let index = index as usize;
    let (x, y, consumed) = match index {
        0..=9 => (0usize, 256 * (index / 2) + *data.first()? as usize, 1),
        10..=19 => (
            256 * ((index - 10) / 2) + *data.first()? as usize,
            0usize,
            1,
        ),
        20..=83 => {
            let byte = *data.first()?;
            let group = (index - 20) / 16;
            let sub = (index - 20) % 16;
            (
                1 + 16 * group + (byte >> 4) as usize,
                1 + 16 * (sub / 4) + (byte & 0x0f) as usize,
                1,
            )
        }
        84..=119 => {
            let group = (index - 84) / 12;
            let sub = (index - 84) % 12;
            (
                1 + 256 * group + *data.first()? as usize,
                1 + 256 * (sub / 4) + *data.get(1)? as usize,
                2,
            )
        }
        120..=123 => (
            ((*data.first()? as usize) << 4) | (*data.get(1)? as usize >> 4),
            ((*data.get(1)? as usize & 0x0f) << 8) | *data.get(2)? as usize,
            3,
        ),
        124..=127 => (
            ((*data.first()? as usize) << 8) | *data.get(1)? as usize,
            ((*data.get(2)? as usize) << 8) | *data.get(3)? as usize,
            4,
        ),
        _ => return None,
    };
    let x_sign = if index & 1 != 0 { 1 } else { -1 };
    let y_sign = if index & 2 != 0 { 1 } else { -1 };
    Some((x as i32 * x_sign, y as i32 * y_sign, consumed))
}

fn inverse_woff2_hmtx(
    data: &[u8],
    num_glyphs: usize,
    num_hmetrics: usize,
    xmins: &[i16],
) -> Option<Vec<u8>> {
    let mut reader = Woff2Reader::new(data);
    let flags = reader.u8()?;
    if flags & 0xfc != 0 || flags & 0x03 == 0 || num_hmetrics == 0 {
        return None;
    }
    let advances = (0..num_hmetrics)
        .map(|_| reader.u16())
        .collect::<Option<Vec<_>>>()?;
    let mut bearings = vec![0i16; num_glyphs];
    if flags & 1 == 0 {
        for bearing in bearings.iter_mut().take(num_hmetrics) {
            *bearing = reader.i16()?;
        }
    } else {
        for (index, bearing) in bearings.iter_mut().take(num_hmetrics).enumerate() {
            *bearing = xmins.get(index).copied().unwrap_or(0);
        }
    }
    if flags & 2 == 0 {
        for bearing in bearings.iter_mut().skip(num_hmetrics) {
            *bearing = reader.i16()?;
        }
    } else {
        for (index, bearing) in bearings.iter_mut().enumerate().skip(num_hmetrics) {
            *bearing = xmins.get(index).copied().unwrap_or(0);
        }
    }
    let mut output = Vec::with_capacity(num_glyphs * 2 + num_hmetrics * 2);
    for (index, advance) in advances.iter().enumerate() {
        push_u16(&mut output, *advance);
        push_i16(&mut output, bearings[index]);
    }
    for bearing in bearings.iter().skip(num_hmetrics) {
        push_i16(&mut output, *bearing);
    }
    Some(output)
}

fn read_woff2_base128(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for index in 0..5 {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        if index == 0 && byte == 0x80 {
            return None;
        }
        if value & 0xfe00_0000 != 0 {
            return None;
        }
        value = (value << 7) | (byte & 0x7f) as u32;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

fn woff2_known_tag(index: usize) -> Option<u32> {
    let tag = match index {
        0 => b"cmap",
        1 => b"head",
        2 => b"hhea",
        3 => b"hmtx",
        4 => b"maxp",
        5 => b"name",
        6 => b"OS/2",
        7 => b"post",
        8 => b"cvt ",
        9 => b"fpgm",
        10 => b"glyf",
        11 => b"loca",
        12 => b"prep",
        13 => b"CFF ",
        14 => b"VORG",
        15 => b"EBDT",
        16 => b"EBLC",
        17 => b"gasp",
        18 => b"hdmx",
        19 => b"kern",
        20 => b"LTSH",
        21 => b"PCLT",
        22 => b"VDMX",
        23 => b"vhea",
        24 => b"vmtx",
        25 => b"BASE",
        26 => b"GDEF",
        27 => b"GPOS",
        28 => b"GSUB",
        29 => b"EBSC",
        30 => b"JSTF",
        31 => b"MATH",
        32 => b"CBDT",
        33 => b"CBLC",
        34 => b"COLR",
        35 => b"CPAL",
        36 => b"SVG ",
        37 => b"sbix",
        38 => b"acnt",
        39 => b"avar",
        40 => b"bdat",
        41 => b"bloc",
        42 => b"bsln",
        43 => b"cvar",
        44 => b"fdsc",
        45 => b"feat",
        46 => b"fmtx",
        47 => b"fvar",
        48 => b"gvar",
        49 => b"hsty",
        50 => b"just",
        51 => b"lcar",
        52 => b"mort",
        53 => b"morx",
        54 => b"opbd",
        55 => b"prop",
        56 => b"trak",
        57 => b"Zapf",
        58 => b"Silf",
        59 => b"Glat",
        60 => b"Gloc",
        61 => b"Feat",
        62 => b"Sill",
        _ => return None,
    };
    Some(u32::from_be_bytes(*tag))
}

/// Keeps only the glyphs in `wanted` (plus whatever composite glyphs reference)
/// in a TrueType font. Glyph IDs are unchanged, so the Identity CID mapping in
/// the PDF still points at the right outlines. Unused glyphs become empty.
/// Returns `None` for data that is not a parseable TrueType font.
pub(crate) fn subset_truetype(data: &[u8], wanted: &HashSet<u16>) -> Option<Vec<u8>> {
    let flavor = read_u32(data, 0)?;
    let table_count = read_u16(data, 4)? as usize;
    let mut tables: HashMap<u32, &[u8]> = HashMap::new();
    for index in 0..table_count {
        let record = 12 + index * 16;
        let tag = read_u32(data, record)?;
        let offset = read_u32(data, record + 8)? as usize;
        let length = read_u32(data, record + 12)? as usize;
        tables.insert(tag, data.get(offset..offset.checked_add(length)?)?);
    }

    let head = *tables.get(&tag::HEAD)?;
    let maxp = *tables.get(&tag::MAXP)?;
    let loca = *tables.get(&tag::LOCA)?;
    let glyf = *tables.get(&tag::GLYF)?;
    let short_loca = read_u16(head, 50)? == 0;
    let glyph_count = read_u16(maxp, 4)? as usize;

    let mut offsets = Vec::with_capacity(glyph_count + 1);
    for index in 0..=glyph_count {
        let offset = if short_loca {
            read_u16(loca, index * 2)? as usize * 2
        } else {
            read_u32(loca, index * 4)? as usize
        };
        offsets.push(offset.min(glyf.len()));
    }
    let glyph_bytes = |gid: usize| -> &[u8] {
        let start = offsets[gid];
        let end = offsets[gid + 1].max(start);
        &glyf[start..end]
    };

    // Keep composite components alive too.
    let mut needed = HashSet::new();
    let mut pending: Vec<u16> = wanted.iter().copied().collect();
    pending.push(0);
    while let Some(gid) = pending.pop() {
        if (gid as usize) >= glyph_count || !needed.insert(gid) {
            continue;
        }
        let glyph = glyph_bytes(gid as usize);
        if glyph.len() < 10 || read_u16(glyph, 0)? & 0x8000 == 0 {
            continue;
        }
        let mut position = 10;
        loop {
            let flags = read_u16(glyph, position)?;
            pending.push(read_u16(glyph, position + 2)?);
            position += 4 + if flags & 0x0001 != 0 { 4 } else { 2 };
            position += if flags & 0x0008 != 0 {
                2
            } else if flags & 0x0040 != 0 {
                4
            } else if flags & 0x0080 != 0 {
                8
            } else {
                0
            };
            if flags & 0x0020 == 0 {
                break;
            }
        }
    }

    // Rebuild with long offsets so every glyph can be padded to four bytes.
    let mut new_glyf = Vec::new();
    let mut new_loca = Vec::with_capacity((glyph_count + 1) * 4);
    for gid in 0..glyph_count {
        push_u32(&mut new_loca, new_glyf.len() as u32);
        if needed.contains(&(gid as u16)) {
            new_glyf.extend_from_slice(glyph_bytes(gid));
            let padding = (4 - new_glyf.len() % 4) % 4;
            new_glyf.resize(new_glyf.len() + padding, 0);
        }
    }
    push_u32(&mut new_loca, new_glyf.len() as u32);

    let mut new_head = head.to_vec();
    new_head[50..52].copy_from_slice(&1i16.to_be_bytes());

    let mut output = Vec::new();
    // Shaping tables (GPOS, GSUB, kern, ...) are unused once text is laid out, and dominate the size.
    let kept = [*b"cmap", *b"cvt ", *b"fpgm", *b"hhea", *b"hmtx", *b"maxp", *b"name", *b"OS/2", *b"post", *b"prep"]
        .map(u32::from_be_bytes);
    for (&tag_value, &table) in &tables {
        if tag_value == u32::from_be_bytes(*b"post") && table.len() >= 32 {
            // Format 3: same metrics header, no per-glyph names.
            let mut post = table[..32].to_vec();
            post[..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());
            output.push((tag_value, post));
        } else if kept.contains(&tag_value) {
            output.push((tag_value, table.to_vec()));
        }
    }
    output.push((tag::HEAD, new_head));
    output.push((tag::LOCA, new_loca));
    output.push((tag::GLYF, new_glyf));
    build_woff2_sfnt(flavor, output)
}

fn build_woff2_sfnt(flavor: u32, mut tables: Vec<(u32, Vec<u8>)>) -> Option<Vec<u8>> {
    tables.sort_by_key(|table| table.0);
    tables.dedup_by_key(|table| table.0);
    let num_tables = tables.len();
    let mut search_range = 16usize;
    let mut entry_selector = 0u16;
    while search_range * 2 <= num_tables * 16 {
        search_range *= 2;
        entry_selector += 1;
    }
    let range_shift = (num_tables * 16).saturating_sub(search_range);
    let mut prepared = Vec::with_capacity(num_tables);
    for (tag, data) in tables {
        let mut data = data;
        if tag == tag::HEAD && data.len() >= 12 {
            data[8..12].copy_from_slice(&0u32.to_be_bytes());
        }
        prepared.push((tag, data));
    }
    let mut offset = 12 + num_tables * 16;
    let mut directory = Vec::with_capacity(num_tables * 16);
    for (tag, data) in &prepared {
        push_u32(&mut directory, *tag);
        push_u32(&mut directory, sfnt_checksum(data));
        push_u32(&mut directory, offset as u32);
        push_u32(&mut directory, data.len() as u32);
        offset += data.len() + (4 - data.len() % 4) % 4;
    }
    let mut output = Vec::with_capacity(offset);
    push_u32(&mut output, flavor);
    push_u16(&mut output, num_tables as u16);
    push_u16(&mut output, search_range as u16);
    push_u16(&mut output, entry_selector);
    push_u16(&mut output, range_shift as u16);
    output.extend_from_slice(&directory);
    let mut head_offset = None;
    let mut current_offset = 12 + num_tables * 16;
    for (tag, data) in &prepared {
        if *tag == tag::HEAD {
            head_offset = Some(current_offset + 8);
        }
        output.extend_from_slice(data);
        let padding = (4 - data.len() % 4) % 4;
        output.resize(output.len() + padding, 0);
        current_offset += data.len() + padding;
    }
    if let Some(head_offset) = head_offset {
        let adjustment = 0xb1b0_afbau32.wrapping_sub(sfnt_checksum(&output));
        output[head_offset..head_offset + 4].copy_from_slice(&adjustment.to_be_bytes());
    }
    Some(output)
}

fn sfnt_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.as_chunks::<4>().0 {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    let remainder = &data[data.len() / 4 * 4..];
    if !remainder.is_empty() {
        let mut padded = [0u8; 4];
        padded[..remainder.len()].copy_from_slice(remainder);
        sum = sum.wrapping_add(u32::from_be_bytes(padded));
    }
    sum
}

fn push_i16(output: &mut Vec<u8>, value: i16) {
    output.extend_from_slice(&value.to_be_bytes());
}

mod tag {
    pub const GLYF: u32 = u32::from_be_bytes(*b"glyf");
    pub const LOCA: u32 = u32::from_be_bytes(*b"loca");
    pub const HMTX: u32 = u32::from_be_bytes(*b"hmtx");
    pub const HHEA: u32 = u32::from_be_bytes(*b"hhea");
    pub const MAXP: u32 = u32::from_be_bytes(*b"maxp");
    pub const HEAD: u32 = u32::from_be_bytes(*b"head");
}

const PDFA_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
const DEJAVU_SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");
const DEJAVU_SANS_OBLIQUE: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Oblique.ttf");
const DEJAVU_SANS_BOLD_OBLIQUE: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-BoldOblique.ttf");

pub(crate) fn load_pdf_a_font(bold: bool, italic: bool) -> Option<EmbeddedFont> {
    load_font("DejaVuSans", PDFA_FONT_BYTES, bold, italic)
}

fn load_font(family: &str, bytes: &[u8], bold: bool, italic: bool) -> Option<EmbeddedFont> {
    let font_bytes = decode_font_bytes(bytes)?;
    let face = Face::parse(&font_bytes, 0).ok()?;
    let units_per_em = face.units_per_em();
    let mut advance = HashMap::new();
    let mut glyphs = HashMap::new();
    let mut add_glyph = |ch: char| {
        let Some(glyph) = face.glyph_index(ch) else {
            return;
        };
        if glyph.0 == 0 {
            return;
        }
        let width = face.glyph_hor_advance(glyph).unwrap_or(0) as f32 / units_per_em as f32;
        advance.insert(ch, width);
        glyphs.insert(ch, glyph.0);
    };

    for code in (0x20u32..=0x7e).chain(0xa0u32..=0xff) {
        if let Some(ch) = char::from_u32(code) {
            add_glyph(ch);
        }
    }
    if let Some(cmap) = face.tables().cmap {
        for subtable in cmap.subtables {
            if !subtable.is_unicode() {
                continue;
            }
            subtable.codepoints(|code| {
                if let Some(ch) = char::from_u32(code) {
                    add_glyph(ch);
                }
            });
        }
    }

    let is_cff = face.tables().cff.is_some() || face.tables().cff2.is_some();
    let ascent = face.ascender() as f32 / units_per_em as f32;
    let descent = face.descender() as f32 / units_per_em as f32;
    Some(EmbeddedFont {
        family: family.to_string(),
        bold,
        italic,
        data: font_bytes,
        is_cff,
        advance,
        glyphs,
        units_per_em,
        ascent,
        descent,
    })
}

fn collect_links(items: &[InlineItem]) -> Vec<LinkRect> {
    let mut links = Vec::new();
    let mut cursor = 0.0;
    let mut active: Option<(String, f32, f32)> = None;

    for item in items {
        let (width, link) = match item {
            InlineItem::Text(run) => (run.width, run.link.as_ref()),
            InlineItem::Image(image) => (image.width, image.link.as_ref()),
            InlineItem::Form(form) => (form.width, None),
        };

        match (link, active.as_mut()) {
            (Some(uri), Some((current_uri, _, current_width))) if uri == current_uri => {
                *current_width += width;
            }
            (Some(uri), _) => {
                if let Some((old_uri, x, old_width)) = active.take() {
                    links.push(LinkRect {
                        x,
                        width: old_width,
                        uri: old_uri,
                    });
                }
                active = Some((uri.clone(), cursor, width));
            }
            (None, _) => {
                if let Some((old_uri, x, old_width)) = active.take() {
                    links.push(LinkRect {
                        x,
                        width: old_width,
                        uri: old_uri,
                    });
                }
            }
        }
        cursor += width;
    }

    if let Some((uri, x, width)) = active {
        links.push(LinkRect { x, width, uri });
    }

    links
}

/// Greek letter for `lower-greek`/`upper-greek`. Values past the 24th letter fall back to digits.
fn greek_letter(value: i64, upper: bool) -> String {
    const LOWER: &str = "αβγδεζηθικλμνξοπρστυφχψω";
    const UPPER: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ";
    let letters = if upper { UPPER } else { LOWER };
    match usize::try_from(value).ok().and_then(|n| n.checked_sub(1)).and_then(|i| letters.chars().nth(i)) {
        Some(letter) => letter.to_string(),
        None => value.to_string(),
    }
}

fn list_marker(style: &ListStyle, value: i64, styles: &[CounterStyle]) -> Option<String> {
    let marker = match style {
        ListStyle::Disc => "• ".to_string(),
        ListStyle::Circle => "○ ".to_string(),
        ListStyle::Square => "▪ ".to_string(),
        ListStyle::None => return None,
        ListStyle::Decimal => format!("{value}. "),
        ListStyle::LowerAlpha => format!("{}. ", dec2base26(value, true)),
        ListStyle::UpperAlpha => format!("{}. ", dec2base26(value, false)),
        ListStyle::LowerRoman => format!("{}. ", dec2roman(value).to_ascii_lowercase()),
        ListStyle::UpperRoman => format!("{}. ", dec2roman(value)),
        ListStyle::DecimalLeadingZero => format!("{value:02}. "),
        ListStyle::LowerGreek => format!("{}. ", greek_letter(value, false)),
        ListStyle::UpperGreek => format!("{}. ", greek_letter(value, true)),
        ListStyle::Custom(name) => format_counter_value(value as i32, name, styles),
    };

    (!marker.is_empty()).then_some(marker)
}

fn dec2base26(value: i64, lowercase: bool) -> String {
    let mut letters = Vec::new();
    let mut number = value.max(1) as u64;
    while number > 0 {
        let digit = ((number - 1) % 26) as u8;
        letters.push(if lowercase {
            b'a' + digit
        } else {
            b'A' + digit
        });
        number = (number - 1) / 26;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

fn dec2roman(value: i64) -> String {
    const NUMERALS: [(i64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];

    let mut remaining = value.max(1);
    let mut roman = String::new();
    for (amount, numeral) in NUMERALS {
        while remaining >= amount {
            roman.push_str(numeral);
            remaining -= amount;
        }
    }

    roman
}

fn custom_counter_symbol(value: i32, style: &CounterStyle) -> String {
    let base = style.symbols.len().max(1);
    let index = |value: i32| ((value - 1).rem_euclid(base as i32)) as usize;
    match style.system {
        CounterSystem::Cyclic | CounterSystem::Symbolic => style
            .symbols
            .get(index(value.max(1)))
            .cloned()
            .unwrap_or_default(),
        CounterSystem::Fixed => {
            if value >= 1 {
                style
                    .symbols
                    .get((value - 1) as usize)
                    .cloned()
                    .unwrap_or_else(|| value.to_string())
            } else {
                value.to_string()
            }
        }
        CounterSystem::Numeric => positional_symbol(value, base, &style.symbols, false),
        CounterSystem::Alphabetic => positional_symbol(value, base, &style.symbols, true),
    }
}

fn positional_symbol(value: i32, base: usize, symbols: &[String], bijective: bool) -> String {
    if value <= 0 || base <= 1 {
        return value.to_string();
    }
    let mut digits = Vec::new();
    let mut remaining = value as usize;
    while remaining > 0 {
        if bijective {
            remaining -= 1;
            digits.push(symbols[remaining % base].clone());
            remaining /= base;
        } else {
            digits.push(symbols[remaining % base].clone());
            remaining /= base;
        }
    }
    digits.reverse();
    digits.concat()
}

fn format_counter_value(value: i32, name: &str, styles: &[CounterStyle]) -> String {
    let name = name.trim().trim_matches(['"', '\'']);
    if let Some(style) = styles.iter().find(|style| style.name == name) {
        return format!(
            "{}{}{}",
            style.prefix,
            custom_counter_symbol(value, style),
            style.suffix
        );
    }

    match name {
        "disc" => "•".to_string(),
        "circle" => "○".to_string(),
        "square" => "▪".to_string(),
        "none" => String::new(),
        "lower-alpha" | "lower-latin" => dec2base26(value as i64, true),
        "upper-alpha" | "upper-latin" => dec2base26(value as i64, false),
        "lower-roman" => dec2roman(value as i64).to_ascii_lowercase(),
        "upper-roman" => dec2roman(value as i64),
        _ => value.to_string(),
    }
}

fn increment_counter(counters: &mut HashMap<String, Vec<i32>>, style: &Style) {
    for (name, delta) in &style.counter_increment {
        let values = counters.entry(name.clone()).or_insert_with(|| vec![0]);
        if let Some(last) = values.last_mut() {
            *last += delta;
        } else {
            values.push(*delta);
        }
    }
}

fn apply_counter_style(counters: &mut HashMap<String, Vec<i32>>, style: &Style) {
    for (name, value) in &style.counter_reset {
        if let Some(values) = counters.get_mut(name) {
            values.push(*value);
        } else {
            counters.insert(name.clone(), vec![*value]);
        }
    }
    for (name, value) in &style.counter_set {
        let values = counters.entry(name.clone()).or_default();
        if let Some(last) = values.last_mut() {
            *last = *value;
        } else {
            values.push(*value);
        }
    }
    increment_counter(counters, style);
}

fn format_counter(
    counters: &HashMap<String, Vec<i32>>,
    name: &str,
    style_name: &str,
    styles: &[CounterStyle],
) -> String {
    let value = counters
        .get(name)
        .and_then(|values| values.last())
        .copied()
        .unwrap_or(0);
    format_counter_value(value, style_name, styles)
}

fn format_counters(
    counters: &HashMap<String, Vec<i32>>,
    name: &str,
    separator: &str,
    style_name: &str,
    styles: &[CounterStyle],
) -> String {
    counters
        .get(name)
        .map(|values| {
            values
                .iter()
                .map(|value| format_counter_value(*value, style_name, styles))
                .collect::<Vec<_>>()
                .join(separator)
        })
        .unwrap_or_else(|| format_counter_value(0, style_name, styles))
}

fn resolve_generated_content(
    input: &str,
    element: &ElementRef,
    counters: &HashMap<String, Vec<i32>>,
    styles: &[CounterStyle],
    quotes: &[(String, String)],
    quote_depth: &mut usize,
) -> Option<String> {
    let mut output = String::new();
    let mut rest = input.trim();

    while !rest.is_empty() {
        let quote = rest.chars().next()?;
        if let Some(after) = rest.strip_prefix("counters(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let mut args = after[..end].split(',');
            let name = args.next().unwrap_or("").trim().trim_matches(['"', '\'']);
            let separator = args.next().unwrap_or(".").trim().trim_matches(['"', '\'']);
            let style_name = args.next().unwrap_or("decimal").trim();
            output.push_str(&format_counters(
                counters, name, separator, style_name, styles,
            ));
            rest = after[end + 1..].trim_start();
        } else if let Some(after) = rest.strip_prefix("counter(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let mut args = after[..end].split(',');
            let name = args.next().unwrap_or("").trim().trim_matches(['"', '\'']);
            let style_name = args.next().unwrap_or("decimal").trim();
            output.push_str(&format_counter(counters, name, style_name, styles));
            rest = after[end + 1..].trim_start();
        } else if quote == '"' || quote == '\'' {
            let Some(end) = rest[1..].find(quote) else {
                break;
            };
            output.push_str(&rest[1..end + 1]);
            rest = rest[end + 2..].trim_start();
        } else if let Some(after) = rest.strip_prefix("attr(") {
            let Some(end) = after.find(')') else {
                break;
            };
            let name = after[..end].trim().trim_matches(['"', '\'']);
            if let Some(value) = element.attr(name) {
                output.push_str(value);
            }
            rest = after[end + 1..].trim_start();
        } else if let Some(after) = rest.strip_prefix("no-open-quote") {
            // Emits nothing and leaves the nesting depth alone, as dompdf does.
            rest = after.trim_start();
        } else if let Some(after) = rest.strip_prefix("no-close-quote") {
            rest = after.trim_start();
        } else if rest.starts_with("open-quote") {
            if let Some((open, _)) = quotes.get(*quote_depth).or_else(|| quotes.last()) {
                output.push_str(open);
                *quote_depth += 1;
            }
            rest = rest["open-quote".len()..].trim_start();
        } else if rest.starts_with("close-quote") {
            let next_depth = quote_depth.saturating_sub(1);
            if let Some((_, close)) = quotes.get(next_depth).or_else(|| quotes.last()) {
                output.push_str(close);
                *quote_depth = next_depth;
            }
            rest = rest["close-quote".len()..].trim_start();
        } else {
            output.push(quote);
            rest = rest[quote.len_utf8()..].trim_start();
        }
    }

    (!output.is_empty()).then_some(output)
}

fn heading_level(tag: &str) -> Option<usize> {
    match tag {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

fn collect_element_text(element: ElementRef, output: &mut String) {
    for child in element.children() {
        if let Some(child_element) = ElementRef::wrap(child) {
            collect_element_text(child_element, output);
        } else if let Some(text) = child.value().as_text() {
            output.push_str(text);
        }
    }
}

fn normalize_title(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deeper elements are flattened to their text.
const MAX_DEPTH: usize = 1000;

fn walk(
    element: ElementRef,
    parent: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    previous_after: PageBreak,
) -> PageBreak {
    if collector.depth >= MAX_DEPTH {
        collector.push_text(&element.text().collect::<String>(), parent);
        return previous_after;
    }
    collector.depth += 1;
    let result = walk_element(element, parent, rules, collector, previous_after);
    collector.depth -= 1;
    result
}

fn walk_element(
    element: ElementRef,
    parent: &Style,
    rules: &[Rule],
    collector: &mut Collector,
    previous_after: PageBreak,
) -> PageBreak {
    let tag = element.value().name();

    if matches!(
        tag,
        "head" | "title" | "meta" | "link" | "script" | "style" | "noscript" | "template"
    ) {
        return previous_after;
    }

    let mut style = style_for(&element, parent, rules);
    let effective_after = if tag == "body" {
        PageBreak::Auto
    } else {
        style.page_break_after
    };

    if collector.page_name.is_none()
        && let Some(name) = &style.page_name
    {
        collector.page_name = Some(name.clone());
        let geometry = collector.geometry_for(0);
        collector.pages[0].geometry = geometry;
        collector.apply_geometry(geometry);
    }

    if tag == "table"
        && let Some(width) = element
            .attr("border")
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| *value > 0.0)
    {
        style.border = Some(BorderSpec {
            width,
            color: [0.0, 0.0, 0.0],
            alpha: 1.0,
            style: BorderStyle::Solid,
            top: true,
            right: true,
            bottom: true,
            left: true,
            edges: [BorderEdge::default(); 4],
        });
    }

    if let Some(name) = element
        .attr("id")
        .or_else(|| element.attr("name"))
        .filter(|name| !name.is_empty())
        && !collector.anchors.iter().any(|anchor| anchor.name == name)
    {
        collector.anchors.push(Anchor {
            name: name.to_string(),
            page: collector.pages.len() - 1,
            top: collector.cursor,
        });
    }

    if style.display == Display::None {
        return previous_after;
    }

    let break_before = if tag == "body"
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || style.float != Float::None
    {
        PageBreak::Auto
    } else {
        combined_page_break(previous_after, style.page_break_before)
    };
    collector.check_forced_page_break(tag, break_before);

    let previous_link = collector.link.clone();
    if tag == "a" {
        collector.link = element
            .attr("href")
            .map(|href| resolve_uri(href, &collector.base));
    }

    if style.clear != Clear::None {
        collector.flush_line();
        let cursor = collector.cursor;
        let matches = |float: &FloatRect| match style.clear {
            Clear::Left => float.side == Float::Left,
            Clear::Right => float.side == Float::Right,
            Clear::Both => float.side != Float::None,
            Clear::None => false,
        };
        let bottom = collector
            .floats
            .iter()
            .filter(|float| matches(float))
            .map(|float| float.bottom + float.margin_bottom)
            .fold(cursor, f32::max);
        collector.cursor = bottom;
        collector
            .floats
            .retain(|float| float.bottom + float.margin_bottom > collector.cursor);
    }

    if style.float != Float::None {
        layout_float(&element, &style, rules, collector);
        collector.link = previous_link;
        return effective_after;
    }

    if matches!(style.position, Position::Absolute | Position::Fixed) {
        layout_overlay(&element, &style, rules, collector, None);
        collector.link = previous_link;
        return effective_after;
    }

    if let Some(level) = heading_level(tag) {
        let mut text = String::new();
        collect_element_text(element, &mut text);
        let title = normalize_title(&text);
        if !title.is_empty() {
            collector.bookmarks.push(Bookmark {
                title,
                page: collector.pages.len() - 1,
                top: collector.cursor,
                level,
            });
        }
    }

    if tag == "br" {
        collector.flush_line();
        collector.link = previous_link;
        return effective_after;
    }

    if matches!(tag, "input" | "textarea" | "select" | "button") {
        let input_type = element.attr("type").unwrap_or("text").to_ascii_lowercase();
        if tag == "input" && input_type == "hidden" {
            collector.link = previous_link;
            return effective_after;
        }
        let mut width = 120.0;
        let mut height = 20.0;
        let control = form_control(&element, &style, collector, &mut width, &mut height);
        let width = style.width_pt().unwrap_or(width);
        let height = style.height_pt().unwrap_or(height);
        collector.form_count += 1;
        collector.push_form_item(control, width, height, &style);
        collector.link = previous_link;
        return effective_after;
    }

    if tag == "img" {
        let src = element.attr("src").unwrap_or_default();
        let alt = element.attr("alt").unwrap_or_default();
        let (css_width, css_height) = style.specified_size_pt();
        let width = css_width.or_else(|| {
            element
                .attr("width")
                .and_then(|value| parse_dimension(value, collector.px_scale))
        });
        let height = css_height.or_else(|| {
            element
                .attr("height")
                .and_then(|value| parse_dimension(value, collector.px_scale))
        });
        collector.push_image(src, alt, width, height, &style);
        collector.link = previous_link;
        return effective_after;
    }

    if tag == "svg" {
        if let Some(asset) = render_svg(&element.html()) {
            collector.images.push(asset);
            let index = collector.images.len() - 1;
            let width = style.width_pt().or_else(|| {
                element
                    .attr("width")
                    .and_then(|value| parse_dimension(value, collector.px_scale))
            });
            let height = style.height_pt().or_else(|| {
                element
                    .attr("height")
                    .and_then(|value| parse_dimension(value, collector.px_scale))
            });
            collector.push_image_item(index, width, height, &style);
        }
        collector.link = previous_link;
        return effective_after;
    }

    if style.display == Display::Table {
        // The table branch returns before start_block, so the table's left margin is
        // applied here; cells are placed from offset_x.
        let margin_left = style.margin_left_pt();
        collector.offset_x += margin_left;
        layout_table(&element, &style, rules, collector, break_before);
        collector.offset_x -= margin_left;
        // Like end_block for a box whose bottom edge does not collapse: the next sibling collapses with it.
        collector.flush_pending_after();
        collector.pending_after = style.margin_bottom_pt();
        collector.link = previous_link;
        return effective_after;
    }

    let starts_list = matches!(tag, "ul" | "ol");
    if starts_list {
        let start = element
            .attr("start")
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(1);
        let step = if element.attr("reversed").is_some() {
            -1
        } else {
            1
        };
        collector.lists.push(ListState {
            style: style.list_style.clone(),
            counter: start,
            step,
        });
    }

    let is_block = matches!(
        style.display,
        Display::Block
            | Display::ListItem
            | Display::TableRow
            | Display::TableCell
            | Display::TableHeaderGroup
    );
    if is_block {
        collector.start_block(&style, break_before);
        if let Some(width) = collector.block.content_width {
            style.containing_width = width;
        }
    }
    // An inline box paints behind its own text runs; blocks paint their own box.
    let previous_inline_box = collector.inline_box;
    let mut inline_edges = None;
    if is_block {
        collector.inline_box = None;
    } else if !matches!(tag, "img" | "input" | "select" | "textarea" | "br") {
        let top_border = style
            .border
            .filter(|border| border.top && border.side_width(0) > 0.0)
            .map(|border| (border.side_width(0), border.side_color(0)));
        let empty = element.children().next().is_none();
        let boxed = style.background.is_some() || top_border.is_some();
        let (mut left, mut right) = if boxed {
            (style.padding_left_pt(), style.padding_right_pt())
        } else {
            (0.0, 0.0)
        };
        // `width`/`min-width` of an inline box: spread around the (centred) text.
        let wanted = style.width_pt().filter(|_| boxed);
        if let Some(wanted) = wanted {
            let text = element.text().collect::<String>();
            let free = wanted - collector.text_width(text.trim(), &style);
            if free > 0.0 {
                left += free / 2.0;
                right += free / 2.0;
            }
        }
        let margins = (style.margin_left_pt(), style.margin_right_pt());
        if boxed || margins.0 > 0.0 || margins.1 > 0.0 {
            // The space before the element belongs to the text outside its box.
            if std::mem::take(&mut collector.pending_space) && !collector.current.is_empty() {
                let space = collector.space_width(&style);
                collector.push_run(" ", &style, space);
            }
            if margins.0 > 0.0 {
                collector.push_run("", &style, margins.0);
            }
            if boxed {
                // An empty box (a legend swatch) is exactly as tall as its `height`.
                let height = style.height_pt().filter(|_| empty);
                collector.inline_box = Some(InlineBox {
                    color: style.background.unwrap_or_default(),
                    alpha: if style.background.is_some() { style.color_alpha.min(style.background_alpha) } else { 0.0 },
                    padding_top: height.map_or(style.padding_top_pt(), |height| height - style.font_size * 1.1),
                    padding_bottom: if height.is_some() { 0.0 } else { style.padding_bottom_pt() },
                    top_border,
                });
            }
            if left > 0.0 {
                collector.push_run("", &style, left);
            }
            inline_edges = Some((right, margins.1));
        }
    }
    let previous_struct_role = collector.struct_role;
    collector.struct_role = match heading_level(tag) {
        Some(1) => StructureRole::Heading1,
        Some(2) => StructureRole::Heading2,
        Some(3) => StructureRole::Heading3,
        Some(4) => StructureRole::Heading4,
        Some(5) => StructureRole::Heading5,
        Some(6) => StructureRole::Heading6,
        _ if style.display == Display::ListItem => StructureRole::ListItem,
        _ => collector.struct_role,
    };

    if style.display == Display::ListItem {
        let prefix = collector
            .lists
            .last_mut()
            .and_then(|state| {
                let value = element
                    .attr("value")
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(state.counter);
                state.counter = value + state.step;
                list_marker(&state.style, value, &collector.counter_styles)
            })
            .unwrap_or_else(|| "• ".to_string());
        if let Some(index) = style
            .list_style_image
            .as_deref()
            .and_then(|url| collector.load_image_index(url))
        {
            let size = style.font_size * 0.75;
            collector.push_image_item(index, Some(size), Some(size), &style);
            collector.push_text(" ", &style);
        } else {
            collector.push_text(&prefix, &style);
        }
    }

    let before_style = pseudo_style_for(&element, &style, rules, PseudoElement::Before);
    let after_style = pseudo_style_for(&element, &style, rules, PseudoElement::After);
    let mut before_counters = collector.counters.clone();
    apply_counter_style(&mut before_counters, &before_style);
    increment_counter(&mut collector.counters, &before_style);
    let mut after_counters = collector.counters.clone();
    apply_counter_style(&mut after_counters, &after_style);
    increment_counter(&mut collector.counters, &after_style);
    let mut quote_depth = style.quote_depth;
    let before_content = before_style.content.as_deref().and_then(|content| {
        resolve_generated_content(
            content,
            &element,
            &before_counters,
            &collector.counter_styles,
            &before_style.quotes,
            &mut quote_depth,
        )
    });
    let after_content = after_style.content.as_deref().and_then(|content| {
        resolve_generated_content(
            content,
            &element,
            &after_counters,
            &collector.counter_styles,
            &after_style.quotes,
            &mut quote_depth,
        )
    });
    style.quote_depth = quote_depth;

    if let Some(content) = &before_content {
        collector.push_text(content, &before_style);
    }

    let mut previous_child_after = PageBreak::Auto;
    for child in element.children() {
        if let Some(child_element) = ElementRef::wrap(child) {
            previous_child_after = walk(
                child_element,
                &style,
                rules,
                collector,
                previous_child_after,
            );
        } else if let Some(text) = child.value().as_text() {
            collector.push_text(text, &style);
        }
    }

    if let Some(content) = &after_content {
        collector.push_text(content, &after_style);
    }

    if let Some((right, _)) = inline_edges
        && right > 0.0
    {
        collector.push_run("", &style, right);
    }
    collector.inline_box = previous_inline_box;
    if let Some((_, margin)) = inline_edges
        && margin > 0.0
    {
        collector.push_run("", &style, margin);
    }

    if is_block {
        collector.end_block(&style);
    }

    if starts_list {
        collector.lists.pop();
    }
    collector.struct_role = previous_struct_role;
    collector.link = previous_link;
    effective_after
}

#[derive(Clone)]
struct TableCell<'a> {
    element: ElementRef<'a>,
    colspan: usize,
    rowspan: usize,
    /// Row the cell starts in; later rows of a rowspan only hold its place.
    row: usize,
}

#[derive(Clone)]
struct PreparedCell {
    /// Height of the laid-out content, without padding.
    content_height: f32,
    column: usize,
    colspan: usize,
    style: Rc<Style>,
    lines: Vec<Line>,
    // Collapsed top and left border widths, which dompdf adds before the cell text.
    collapsed_top: f32,
    collapsed_left: f32,
}

#[derive(Clone)]
struct PreparedRow {
    height: f32,
    cells: Vec<PreparedCell>,
}

fn prepare_cell_style(
    cell: &TableCell<'_>,
    style: &Style,
    rules: &[Rule],
    background: Option<[f32; 3]>,
    border: Option<BorderSpec>,
    padding: [Length; 4],
    // Styles of cells and their rows/row groups by element address, so each is computed once per table.
    cache: &mut StyleCache,
) -> Rc<Style> {
    let key = cell.element.value() as *const _ as usize;
    if let Some(cached) = cache.get(&key) {
        return Rc::clone(cached);
    }
    // Cells inherit through their row and row group (tbody carries vertical-align: middle).
    let groups = cell
        .element
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|ancestor| ancestor.value().name() != "table")
        .collect::<Vec<_>>();
    let mut parent = None::<Rc<Style>>;
    for group in groups.iter().rev() {
        let group_key = group.value() as *const _ as usize;
        parent = Some(match cache.get(&group_key) {
            Some(cached) => Rc::clone(cached),
            None => {
                let group_style = style_for(group, parent.as_deref().unwrap_or(style), rules);
                cache.insert(group_key, group_style)
            }
        });
    }
    let mut cell_style = style_for(&cell.element, parent.as_deref().unwrap_or(style), rules);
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
    cache.insert(key, cell_style)
}

/// Computed styles of a table's cells and row groups by element address, so each is computed once.
/// Rows of one column mostly compute to the same style (about 0.9 KB each), so equal ones are shared.
#[derive(Default)]
struct StyleCache {
    by_element: HashMap<usize, Rc<Style>>,
    recent: VecDeque<Rc<Style>>,
}

impl StyleCache {
    fn get(&self, key: &usize) -> Option<&Rc<Style>> {
        self.by_element.get(key)
    }

    fn insert(&mut self, key: usize, style: Style) -> Rc<Style> {
        let shared = match self.recent.iter().find(|known| ***known == style) {
            Some(known) => Rc::clone(known),
            None => {
                if self.recent.len() == 64 {
                    self.recent.pop_back();
                }
                let new = Rc::new(style);
                self.recent.push_front(Rc::clone(&new));
                new
            }
        };
        self.by_element.insert(key, Rc::clone(&shared));
        shared
    }
}

fn emit_table_caption(caption: &ElementRef<'_>, style: &Style, collector: &mut Collector) {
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

fn column_offset(widths: &[f32], spacing: f32, column: usize) -> f32 {
    widths[..column].iter().copied().sum::<f32>() + spacing * column as f32
}

fn cell_span_width(widths: &[f32], spacing: f32, column: usize, colspan: usize) -> f32 {
    widths[column..(column + colspan).min(widths.len())]
        .iter()
        .copied()
        .sum::<f32>()
        + spacing * colspan.saturating_sub(1) as f32
}

fn emit_prepared_row(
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
        let content_height = cell.content_height;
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
            box_extend: [0.0; 2],
        };
        let enclosing_border = collector.block.border.take();
        collector.push_line(box_line);
        collector.block.border = enclosing_border;

        for line in &cell.lines {
            let mut line = line.clone();
            line.translate(
                base + x + padding_left + cell.collapsed_left,
                top + padding_top + cell.collapsed_top + content_offset,
            );
            if cell.style.overflow_hidden {
                let clip = Effect::Clip { left: base + x, top, width: cell_width, height: row.height };
                line.effects.insert(0, clip);
            }
            collector.push_line(line);
        }
    }
}

/// Auto-layout column widths when some columns have a percentage width, as dompdf does:
/// those take their share of `available` (never below their longest word), the other
/// columns split what is left by their desired width. All-percent columns that do not
/// add up to the table width are scaled to fill it.
fn percent_column_widths(percent: &[Option<f32>], desired: &[f32], minimum: &[f32], available: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = percent
        .iter()
        .zip(minimum)
        .map(|(share, min)| share.map_or(0.0, |share| (available * share / 100.0).max(*min)))
        .collect();
    let used: f32 = widths.iter().sum();
    let auto: Vec<usize> = (0..widths.len()).filter(|&column| percent[column].is_none()).collect();
    if auto.is_empty() {
        // Scaled both ways: four `width: 33.33%` cells must not run off the page.
        if used > 0.0 && used != available {
            for width in &mut widths {
                *width *= available / used;
            }
        }
    } else {
        let remaining = (available - used).max(0.0);
        let wanted: f32 = auto.iter().map(|&column| desired[column]).sum();
        for &column in &auto {
            let share = if wanted > 0.0 { desired[column] / wanted } else { 1.0 / auto.len() as f32 };
            widths[column] = (remaining * share).max(minimum[column]).max(1.0);
        }
    }
    widths
}

/// Width of a `<col>` or `<colgroup>` from CSS or its `width` attribute, if any.
fn column_element_width(element: &ElementRef, style: &Style, rules: &[Rule]) -> Option<f32> {
    let element_style = style_for(element, style, rules);
    element_style.width_pt().or_else(|| {
        element
            .attr("width")
            .and_then(|value| parse_dimension(value, element_style.px_scale))
    })
}

/// One entry per table column from `<col>` and `<colgroup>`. A `span` repeats the
/// width for each column it covers. `None` means the column has no `<col>` width.
fn column_specifications(table: &ElementRef, style: &Style, rules: &[Rule]) -> Vec<Option<f32>> {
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

fn layout_table<'a>(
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
            .or_insert_with(|| display_for(element, style, rules))
    };
    let mut cell_styles = StyleCache::default();
    let rows = table
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|row| {
            // Only ancestors below this table count: a table nested in a cell has the outer table above it too.
            display_of(row) == Display::TableRow
                && !row
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .take_while(|ancestor| !std::ptr::eq(ancestor.value(), table.value()))
                    .any(|ancestor| display_of(&ancestor) == Display::Table)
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
    // `width: 28%` on a cell: the column's share of the table, honoured before auto columns.
    let mut percent: Vec<Option<f32>> = vec![None; column_count];
    // Half of the outer left and right collapsed borders, which dompdf keeps out of the columns.
    let mut collapsed_outer = [0.0f32; 2];
    let mut measured = HashSet::new();
    // A table of boxes only (a photo grid) shrinks to fit them instead of spreading out.
    let mut text_free = true;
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
            text_free &= text.trim().is_empty();
            // The widest box of a fixed size inside the cell: a sized `div` or `img`.
            let box_width = cell
                .element
                .descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .filter(|element| matches!(element.value().name(), "div" | "img"))
                .filter_map(|element| {
                    let child = style_for(&element, &cell_style, rules);
                    child
                        .width
                        .or_else(|| element.attr("width").and_then(parse_length))
                        .filter(|length| length.unit != Unit::Percent)
                        .map(|length| length.resolve_with(child.font_size, child.px_scale))
                })
                .fold(0.0f32, f32::max);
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
            let needed = natural.max(box_width) + padding;
            if cell.colspan == 1 {
                // `nowrap` text cannot break, so all of it is the narrowest the column can be.
                let longest_word = if cell_style.white_space == WhiteSpace::Nowrap {
                    // Per `<br>` line, with the source's indentation collapsed.
                    cell.element
                        .descendants()
                        .fold(vec![String::new()], |mut lines, node| {
                            if let Some(text) = node.value().as_text() {
                                lines.last_mut().expect("line").push_str(text);
                            } else if node.value().as_element().is_some_and(|element| element.name() == "br") {
                                lines.push(String::new());
                            }
                            lines
                        })
                        .iter()
                        .map(|line| {
                            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
                            collector.text_width(&line, &cell_style)
                        })
                        .fold(0.0f32, f32::max)
                } else {
                    text.split_whitespace()
                        .map(|word| collector.text_width(word, &cell_style))
                        .fold(0.0f32, f32::max)
                };
                desired[column_index] = desired[column_index].max(needed);
                minimum[column_index] = minimum[column_index].max(longest_word.max(box_width) + padding);
                let cell_percent = cell_style
                    .width
                    .or_else(|| cell.element.attr("width").and_then(parse_length))
                    .filter(|length| length.unit == Unit::Percent)
                    .map(|length| length.value);
                if let Some(value) = cell_percent {
                    percent[column_index] = Some(percent[column_index].map_or(value, |old: f32| old.max(value)));
                }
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
    } else if percent.iter().any(Option::is_some) {
        percent_column_widths(&percent, &desired, &minimum, available)
    } else {
        let desired_total: f32 = desired.iter().sum();
        let minimum_total: f32 = minimum.iter().sum();
        if style.width.is_none() && text_free && desired_total > 0.0 && desired_total < available {
            desired.clone()
        } else if desired_total <= 0.0 {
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
        } else if available <= minimum_total {
            // Like dompdf: columns never go below their longest word; the table overflows instead of words overlapping.
            minimum.iter().map(|width| width.max(1.0)).collect::<Vec<_>>()
        } else {
            desired
                .iter()
                .map(|width| (width / desired_total * available).max(1.0))
                .collect::<Vec<_>>()
        }
    };
    // The margin, border and padding still pending from the blocks around the table go above it.
    // Left pending, they would move to the next line of text after the table.
    let pending = std::mem::take(&mut collector.pending_before);
    let table_space = if collector.block.border.is_some() || collector.block.padding_top > 0.0 {
        pending + style.margin_top_pt()
    } else {
        collapse_margin(pending, style.margin_top_pt())
    };
    let header_ptrs = rows
        .iter()
        .filter(|row| {
            row.ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|ancestor| !std::ptr::eq(ancestor.value(), table.value()))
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

            collector.cursor = 0.0;
            // Cell lines are laid out from zero and moved to the cell box later, which
            // already includes the table's offset.
            let saved_offset_x = std::mem::replace(&mut collector.offset_x, 0.0);
            collector.new_page();
            // new_page resets max_width and page_height to the page's, so both are set after it.
            // A nested table must not paginate here: only one scratch page is taken back.
            collector.page_height = f32::MAX;
            collector.max_width = content_width;
            collector.align = cell_style.text_align;
            collector.pending_before = 0.0;
            // The margin before the table belongs to the table, not to the cell text.
            collector.pending_after = 0.0;
            collector.block = BlockStyle::default();

            collector.suppress_breaks += 1;
            // Percent widths inside the cell (a nested `width:100%` table) are of the cell, not the page.
            let mut cell_parent = (*cell_style).clone();
            cell_parent.containing_width = content_width;
            for child in cell.element.children() {
                if let Some(child_element) = ElementRef::wrap(child) {
                    walk(
                        child_element,
                        &cell_parent,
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
            // The cursor is the content height. Summing lines double-counts a nested table,
            // whose cell boxes and their text are separate lines at the same height.
            let content_height = collector.cursor;
            // `height` on a cell is its minimum: an empty cell used as a colour stripe has no content.
            let min_content_height = cell_style.height_pt().unwrap_or(0.0);

            let mut lines = collector.pages.pop().expect("cell page").lines;
            // Borders and backgrounds here belong to the cell's children (a heading rule, a nested
            // table); the cell's own box is drawn by emit_prepared_row.
            for line in &mut lines {
                line.opacity *= cell_style.opacity;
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

            // dompdf places collapsed cell text one top border below the row top, and that border adds to the row height.
            let (collapsed_top, collapsed_left) = match (&cell_style.border, style.border_collapse) {
                (Some(border), BorderCollapse::Collapse) => (border.side_width(0), border.side_width(3)),
                _ => (0.0, 0.0),
            };
            let prepared_cell = PreparedCell {
                content_height,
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
                    .max(content_height.max(min_content_height) + padding_top + padding_bottom + collapsed_top);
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

fn layout_float<'a>(
    element: &ElementRef<'a>,
    style: &Style,
    rules: &[Rule],
    collector: &mut Collector,
) {
    layout_overlay(element, style, rules, collector, Some(style.float));
}

fn layout_overlay<'a>(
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
    collector.cursor = 0.0;
    collector.new_page();
    // new_page resets max_width to the page width, so the box width is set after it.
    collector.page_height = f32::MAX;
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

    // Lines already carry style.opacity: push_line multiplies in the overlay's BlockStyle opacity.
    let lines = collector.pages.pop().expect("overlay page").lines;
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

    // Percent offsets are of the containing block: its width for left/right, its height for top/bottom.
    let resolve_in = |value: Option<Length>, containing: f32| {
        value
            .map(|length| length.resolve_with_size(style.font_size, containing, style.px_scale))
            .unwrap_or(0.0)
    };
    let resolve = |value: Option<Length>| resolve_in(value, saved_max);
    let resolve_y = |value: Option<Length>| resolve_in(value, saved_page_height);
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
            resolve_y(Some(top))
        } else if style.offset_bottom.is_some() {
            saved_page_height - box_height - resolve_y(style.offset_bottom)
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
            box_extend: [0.0; 2],
        },
    });

    let overlays = &mut collector.pages[page_index].overlays;
    for mut line in lines {
        line.translate(x + padding_left, y + padding_top);
        line.visible &= !style.visibility_hidden;
        overlays.push(Overlay {
            z: style.z_index,
            line,
        });
    }
    // Positioned boxes skip apply_block_effects, so their `transform` is attached here.
    if !style.transform.is_empty() {
        let matrix = transform_matrix(&style.transform, box_width, box_height, style.font_size, style.px_scale);
        let origin_x = style.transform_origin[0].resolve_with_size(style.font_size, box_width, style.px_scale);
        let origin_y = style.transform_origin[1].resolve_with_size(style.font_size, box_height, style.px_scale);
        let effect = Effect::Transform {
            origin: [x + origin_x, y + origin_y],
            matrix,
        };
        for overlay in &mut overlays[first_new..] {
            overlay.line.effects.insert(0, effect.clone());
        }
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

fn parse_positive_attr(value: Option<&str>) -> Option<usize> {
    value?.parse::<usize>().ok().filter(|value| *value > 0)
}

/// Parses an HTML size attribute (`width`, `height`). Unitless values are pixels,
/// as in HTML, so they scale like `px`.
fn parse_dimension(value: &str, px_scale: f32) -> Option<f32> {
    let text = value.trim().to_ascii_lowercase();
    let (number, scale) = if let Some(number) = text.strip_suffix("pt") {
        (number, 1.0)
    } else {
        (text.strip_suffix("px").unwrap_or(text.as_str()), px_scale)
    };

    number.trim().parse::<f32>().ok().map(|value| value * scale)
}

pub fn measure(text: &str, size: f32, font: FontId, fonts: &[EmbeddedFont]) -> f32 {
    let units = text
        .chars()
        .map(|ch| match font {
            FontId::Builtin(kind) => kind.char_width_units(ch),
            FontId::Embedded(index) => fonts
                .get(index)
                .and_then(|embedded| embedded.advance.get(&ch))
                .map(|advance| (advance * 1000.0).round() as u32)
                .unwrap_or(556),
        })
        .sum::<u32>();

    units as f32 / 1000.0 * size
}

#[cfg(test)]
mod woff2_tests {
    use super::*;

    #[test]
    fn decodes_woff2_triplets() {
        assert_eq!(decode_woff2_triplet(21, &[0x21]), Some((3, -2, 1)));
        assert_eq!(decode_woff2_triplet(84, &[0x05, 0x0a]), Some((-6, -11, 2)));
        assert_eq!(
            decode_woff2_triplet(125, &[0x01, 0x02, 0x03, 0x04]),
            Some((258, -772, 4))
        );
    }

    #[test]
    fn reconstructs_empty_transformed_glyf() {
        let mut data = Vec::new();
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);
        push_u16(&mut data, 2);
        push_u16(&mut data, 0);
        for size in [4u32, 0, 0, 0, 0, 4, 0] {
            push_u32(&mut data, size);
        }
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);
        data.extend_from_slice(&[0u8; 4]);

        let (glyf, loca, xmins, count) = inverse_woff2_glyf(&data).unwrap();
        assert!(glyf.is_empty());
        assert_eq!(loca, vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(xmins, vec![0, 0]);
        assert_eq!(count, 2);
    }

    #[test]
    fn reconstructs_transformed_hmtx() {
        let mut data = vec![2u8];
        push_u16(&mut data, 500);
        push_u16(&mut data, 600);
        push_i16(&mut data, -10);
        push_i16(&mut data, 20);
        let output = inverse_woff2_hmtx(&data, 3, 2, &[100, 200, 30]).unwrap();
        let mut expected = Vec::new();
        push_u16(&mut expected, 500);
        push_i16(&mut expected, -10);
        push_u16(&mut expected, 600);
        push_i16(&mut expected, 20);
        push_i16(&mut expected, 30);
        assert_eq!(output, expected);
    }
}

#[cfg(test)]
mod font_tests {
    use super::*;

    #[test]
    fn loads_unicode_cmap_glyphs() {
        let font = load_font("DejaVuSans", PDFA_FONT_BYTES, false, false).unwrap();

        assert!(font.glyphs.len() > 1000);
        assert!(font.glyphs.contains_key(&'α'));
        assert!(font.glyphs.contains_key(&'Ж'));
        assert!(font.glyphs.contains_key(&'✓'));
    }
}

fn builtin_afm(kind: FontKind) -> &'static str {
    match kind {
        FontKind::HelveticaRegular => AFM_HELVETICA_REGULAR,
        FontKind::HelveticaBold => AFM_HELVETICA_BOLD,
        FontKind::HelveticaOblique => AFM_HELVETICA_OBLIQUE,
        FontKind::HelveticaBoldOblique => AFM_HELVETICA_BOLD_OBLIQUE,
        FontKind::TimesRegular => AFM_TIMES_REGULAR,
        FontKind::TimesBold => AFM_TIMES_BOLD,
        FontKind::TimesOblique => AFM_TIMES_OBLIQUE,
        FontKind::TimesBoldOblique => AFM_TIMES_BOLD_OBLIQUE,
        FontKind::CourierRegular => AFM_COURIER_REGULAR,
        FontKind::CourierBold => AFM_COURIER_BOLD,
        FontKind::CourierOblique => AFM_COURIER_OBLIQUE,
        FontKind::CourierBoldOblique => AFM_COURIER_BOLD_OBLIQUE,
        FontKind::Symbol => AFM_SYMBOL,
        FontKind::ZapfDingbats => AFM_ZAPF_DINGBATS,
    }
}

/// (ascent, descent) in em for a built-in font, from its AFM `Ascender` and `Descender`.
fn builtin_vertical_metrics(kind: FontKind) -> (f32, f32) {
    static TABLE: std::sync::OnceLock<Vec<(f32, f32)>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        FontKind::all()
            .iter()
            .map(|kind| afm_vertical_metrics(builtin_afm(*kind)))
            .collect()
    });
    let index = FontKind::all().iter().position(|k| *k == kind).unwrap_or(0);
    table[index]
}

fn afm_vertical_metrics(afm: &str) -> (f32, f32) {
    let mut ascender = 0.0;
    let mut descender = 0.0;
    for line in afm.lines() {
        if let Some(value) = line.strip_prefix("Ascender ") {
            ascender = value.trim().parse::<f32>().unwrap_or(0.0) / 1000.0;
        } else if let Some(value) = line.strip_prefix("Descender ") {
            descender = value.trim().parse::<f32>().unwrap_or(0.0) / 1000.0;
        }
    }
    (ascender, descender)
}
