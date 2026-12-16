use crate::css::paper_size;
use crate::resources::ResourcePolicy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTextLocation {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl PageTextLocation {
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "topleft" => Some(Self::TopLeft),
            "topcenter" => Some(Self::TopCenter),
            "topright" => Some(Self::TopRight),
            "bottomleft" => Some(Self::BottomLeft),
            "bottomcenter" => Some(Self::BottomCenter),
            "bottomright" => Some(Self::BottomRight),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub default_font: String,
    pub dpi: f32,
    pub image_byte_limit: Option<usize>,
    pub resource: ResourcePolicy,
    pub page_text: Option<String>,
    pub page_text_location: PageTextLocation,
    pub user_password: Option<String>,
    pub owner_password: Option<String>,
    pub aes_encrypt: bool,
    pub pdf_a: bool,
    pub pdf_ua: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub no_javascript: bool,
    pub encoding: String,
    pub media_type: String,
    pub font_dir: Option<String>,
    pub font_height_ratio: f32,
    pub debug_layout: bool,
    pub font_subsetting: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width: 595.28,
            height: 841.89,
            margin: 54.0,
            default_font: "Helvetica".to_string(),
            dpi: crate::css::DEFAULT_DPI,
            image_byte_limit: None,
            resource: ResourcePolicy::default(),
            page_text: None,
            page_text_location: PageTextLocation::BottomCenter,
            user_password: None,
            owner_password: None,
            aes_encrypt: true,
            pdf_a: false,
            pdf_ua: false,
            title: None,
            author: None,
            subject: None,
            keywords: None,
            no_javascript: false,
            encoding: "UTF-8".to_string(),
            media_type: "print".to_string(),
            font_dir: None,
            font_height_ratio: 1.1,
            debug_layout: false,
            font_subsetting: true,
        }
    }
}

impl Options {
    pub fn paper(name: &str) -> Option<Self> {
        let (width, height) = paper_size(name)?;
        Some(Self {
            width,
            height,
            ..Self::default()
        })
    }

    pub fn landscape(mut self) -> Self {
        std::mem::swap(&mut self.width, &mut self.height);
        self
    }

    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin.max(0.0);
        self
    }

    pub fn font(mut self, family: &str) -> Self {
        if !family.trim().is_empty() {
            self.default_font = family.trim().to_string();
        }
        self
    }

    pub fn dpi(mut self, dpi: f32) -> Self {
        self.dpi = dpi.max(1.0);
        self
    }

    pub fn image_byte_limit(mut self, limit: usize) -> Self {
        self.image_byte_limit = Some(limit);
        self
    }

    pub fn remote_resources(mut self) -> Self {
        self.resource = self.resource.remote_enabled();
        self
    }

    pub fn allow_remote_host(mut self, host: &str) -> Self {
        self.resource = self.resource.allow_remote_host(host);
        self
    }

    /// Confines local files to `path`. Without it, rendering confines them to the document's folder.
    pub fn chroot(mut self, path: &str) -> Self {
        self.resource = self.resource.chroot(path);
        self
    }

    pub fn page_text(mut self, text: &str) -> Self {
        self.page_text = Some(text.to_string());
        self
    }

    pub fn page_text_location(mut self, location: PageTextLocation) -> Self {
        self.page_text_location = location;
        self
    }

    pub fn encrypt(mut self, user_password: &str) -> Self {
        self.user_password = Some(user_password.to_string());
        self
    }

    pub fn encrypt_aes(mut self, user_password: &str) -> Self {
        self.user_password = Some(user_password.to_string());
        self.aes_encrypt = true;
        self
    }

    pub fn owner_password(mut self, owner_password: &str) -> Self {
        self.owner_password = Some(owner_password.to_string());
        self
    }

    /// AES-128 encryption; the default.
    pub fn aes(mut self) -> Self {
        self.aes_encrypt = true;
        self
    }

    /// Legacy 40-bit RC4 encryption (dompdf's default). It can be brute-forced; prefer AES.
    pub fn rc4(mut self) -> Self {
        self.aes_encrypt = false;
        self
    }

    pub fn pdf_a(mut self) -> Self {
        self.pdf_a = true;
        self
    }

    pub fn pdf_ua(mut self) -> Self {
        self.pdf_ua = true;
        self
    }

    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_string());
        self
    }

    pub fn author(mut self, author: &str) -> Self {
        self.author = Some(author.to_string());
        self
    }

    pub fn subject(mut self, subject: &str) -> Self {
        self.subject = Some(subject.to_string());
        self
    }

    pub fn keywords(mut self, keywords: &str) -> Self {
        self.keywords = Some(keywords.to_string());
        self
    }

    pub fn no_javascript(mut self) -> Self {
        self.no_javascript = true;
        self
    }

    pub fn encoding(mut self, encoding: &str) -> Self {
        if !encoding.trim().is_empty() {
            self.encoding = encoding.trim().to_string();
        }
        self
    }

    /// Media type used for `@media` rules and `@import` conditions. The default is
    /// `print`; dompdf defaults to `screen` instead.
    pub fn media_type(mut self, media_type: &str) -> Self {
        if !media_type.trim().is_empty() {
            self.media_type = media_type.trim().to_ascii_lowercase();
        }
        self
    }

    /// Directory of TrueType/OpenType/WOFF fonts registered by their family name.
    pub fn font_dir(mut self, dir: &str) -> Self {
        if !dir.trim().is_empty() {
            self.font_dir = Some(dir.trim().to_string());
        }
        self
    }

    /// Multiplier for the normal line height. dompdf defaults to 1.1; this crate
    /// keeps dompdf's 1.1 unless set.
    pub fn font_height_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.font_height_ratio = ratio;
        }
        self
    }

    /// Outlines lines and their boxes in red over the rendered content.
    pub fn debug_layout(mut self) -> Self {
        self.debug_layout = true;
        self
    }

    /// Embeds only the glyphs that are used (the default). Use this to embed whole fonts.
    pub fn no_font_subsetting(mut self) -> Self {
        self.font_subsetting = false;
        self
    }
}
