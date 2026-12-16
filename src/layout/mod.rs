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
mod font;
mod svg;
mod table;
mod walk;
mod woff2;

pub use font::*;
use svg::*;
use table::*;
use walk::*;
pub(crate) use woff2::*;

const SOFT_HYPHEN: char = '\u{AD}';
/// dompdf's placeholder for images that cannot be loaded.
const BROKEN_IMAGE_PNG: &[u8] = include_bytes!("../../assets/res/broken_image.png");
/// Lowercase letters in `font-variant: small-caps` render at this fraction of the font size.
const SMALL_CAPS_SCALE: f32 = 0.8;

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
}

impl Document {
    pub fn from_html(html: &str) -> Self {
        Self::from_html_with_base(html, Path::new("."))
    }

    pub fn from_html_with_base(html: &str, base: &Path) -> Self {
        Self::from_html_with_options(html, base, &Options::default())
    }

    pub fn from_html_with_options(html: &str, base: &Path, options: &Options) -> Self {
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
        || href.starts_with(['/', '\\'])
        || crate::is_prefixed_path(href)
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

    fn flush_line(&mut self) {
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
    fn push_soft_hyphen_word(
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

    fn push_wrapped_word(&mut self, word: &str, style: &Style, line_height: f32) {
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
                    self.flush_line();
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
                if src.to_ascii_lowercase().ends_with(".svg") {
                    String::from_utf8(bytes)
                        .ok()
                        .and_then(|text| render_svg(&text))
                } else {
                    load_image_bytes(&bytes)
                }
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

        self.push_image_item(index, attr_width, attr_height, style);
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
            self.flush_line();
            self.prepare_line(line_height);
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
            self.flush_line();
            self.prepare_line(line_height);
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
