use super::*;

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
    pub(super) fn uniform(width: f32, height: f32, margin: f32) -> Self {
        Self {
            width,
            height,
            margin_top: margin,
            margin_right: margin,
            margin_bottom: margin,
            margin_left: margin,
        }
    }

    pub(super) fn content_width(&self) -> f32 {
        (self.width - self.margin_left - self.margin_right).max(1.0)
    }

    pub(super) fn content_height(&self) -> f32 {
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
