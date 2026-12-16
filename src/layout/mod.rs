use std::collections::{HashMap, HashSet};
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
    TextAlign, TextTransform, TransformOp, VerticalAlign, WhiteSpace, WordBreak,
    parse_counter_styles,
    parse_font_faces, parse_length, parse_page_rules, parse_styles, pseudo_style_for, px_scale,
    style_for,
};
use crate::{Options, PageTextLocation, ResourcePolicy, read_bytes};

mod collect;
mod document;
mod font;
mod form;
mod helpers;
mod svg;
mod table;
mod table_cells;
mod table_float;
mod types;
mod walk;
mod walk_content;
mod walk_counters;
mod woff1;
mod woff2;
mod woff2_sfnt;

pub use document::*;
pub use font::*;
pub use helpers::measure;
pub use types::*;
use form::*;
use helpers::*;
use svg::*;
use table::*;
use table_cells::*;
use table_float::*;
use walk::*;
use walk_content::*;
use walk_counters::*;
use woff1::*;
use woff2::*;
pub(crate) use woff2_sfnt::*;

const SOFT_HYPHEN: char = '\u{AD}';
/// dompdf's placeholder for images that cannot be loaded.
const BROKEN_IMAGE_PNG: &[u8] = include_bytes!("../../assets/res/broken_image.png");
/// Lowercase letters in `font-variant: small-caps` render at this fraction of the font size.
const SMALL_CAPS_SCALE: f32 = 0.8;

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

struct Collector {
    /// dompdf's fontHeightRatio; scales font height into line boxes and baselines.
    font_height_ratio: f32,
    // Current element nesting depth in `walk`, capped so hostile HTML cannot overflow the stack.
    depth: usize,
    pages: Vec<Page>,
    /// `position: fixed` overlays with the index of the page they were laid out on.
    /// They are copied to every later page when the document is finished.
    fixed_overlays: Vec<(usize, Vec<Overlay>)>,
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
