use std::path::PathBuf;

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

