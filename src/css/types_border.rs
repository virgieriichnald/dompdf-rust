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

