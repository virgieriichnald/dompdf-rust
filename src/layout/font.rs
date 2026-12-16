use super::*;

pub(super) const AFM_HELVETICA_REGULAR: &str = include_str!("../../assets/fonts/Helvetica.afm");
pub(super) const AFM_HELVETICA_BOLD: &str = include_str!("../../assets/fonts/Helvetica-Bold.afm");
pub(super) const AFM_HELVETICA_OBLIQUE: &str =
    include_str!("../../assets/fonts/Helvetica-Oblique.afm");
pub(super) const AFM_HELVETICA_BOLD_OBLIQUE: &str =
    include_str!("../../assets/fonts/Helvetica-BoldOblique.afm");
pub(super) const AFM_TIMES_REGULAR: &str = include_str!("../../assets/fonts/Times-Roman.afm");
pub(super) const AFM_TIMES_BOLD: &str = include_str!("../../assets/fonts/Times-Bold.afm");
pub(super) const AFM_TIMES_OBLIQUE: &str = include_str!("../../assets/fonts/Times-Italic.afm");
pub(super) const AFM_TIMES_BOLD_OBLIQUE: &str =
    include_str!("../../assets/fonts/Times-BoldItalic.afm");
pub(super) const AFM_COURIER_REGULAR: &str = include_str!("../../assets/fonts/Courier.afm");
pub(super) const AFM_COURIER_BOLD: &str = include_str!("../../assets/fonts/Courier-Bold.afm");
pub(super) const AFM_COURIER_OBLIQUE: &str = include_str!("../../assets/fonts/Courier-Oblique.afm");
pub(super) const AFM_COURIER_BOLD_OBLIQUE: &str =
    include_str!("../../assets/fonts/Courier-BoldOblique.afm");
pub(super) const AFM_SYMBOL: &str = include_str!("../../assets/fonts/Symbol.afm");
pub(super) const AFM_ZAPF_DINGBATS: &str = include_str!("../../assets/fonts/ZapfDingbats.afm");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BuiltinFamily {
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

    pub(super) fn index(self) -> usize {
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

    pub(super) fn family(self) -> BuiltinFamily {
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

    pub(super) fn afm(self) -> &'static str {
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

    pub(super) fn widths(self) -> &'static [u16; 256] {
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

    pub(super) fn encode_char(self, ch: char) -> Option<u8> {
        match self.family() {
            BuiltinFamily::Symbol => symbol_code(ch).or_else(|| win_ansi_code(ch)),
            BuiltinFamily::ZapfDingbats => dingbat_code(ch).or_else(|| win_ansi_code(ch)),
            _ => win_ansi_code(ch),
        }
    }

    pub(super) fn char_width_units(self, ch: char) -> u32 {
        self.encode_char(ch)
            .map(|code| self.widths()[code as usize] as u32)
            .unwrap_or(556)
    }
}

pub(super) fn parse_afm_widths(afm: &str) -> [u16; 256] {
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

pub(super) fn symbol_code(ch: char) -> Option<u8> {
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

pub(super) fn dingbat_code(ch: char) -> Option<u8> {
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

pub(super) const PDFA_FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");
pub(super) const DEJAVU_SANS_BOLD: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");
pub(super) const DEJAVU_SANS_OBLIQUE: &[u8] =
    include_bytes!("../../assets/fonts/DejaVuSans-Oblique.ttf");
pub(super) const DEJAVU_SANS_BOLD_OBLIQUE: &[u8] =
    include_bytes!("../../assets/fonts/DejaVuSans-BoldOblique.ttf");

pub(crate) fn load_pdf_a_font(bold: bool, italic: bool) -> Option<EmbeddedFont> {
    load_font("DejaVuSans", PDFA_FONT_BYTES, bold, italic)
}

pub(super) fn load_font(
    family: &str,
    bytes: &[u8],
    bold: bool,
    italic: bool,
) -> Option<EmbeddedFont> {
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

pub(super) fn builtin_afm(kind: FontKind) -> &'static str {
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
pub(super) fn builtin_vertical_metrics(kind: FontKind) -> (f32, f32) {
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

pub(super) fn afm_vertical_metrics(afm: &str) -> (f32, f32) {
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

    #[test]
    fn render_svg_rejects_oversized_and_blocks_file_hrefs() {
        let side = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16385" height="1"/>"#;
        assert!(render_svg(side).is_none());
        let pixels = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="10000"/>"#;
        assert!(render_svg(pixels).is_none());

        let file = std::env::temp_dir().join("html2pdf_svg_href_probe.png");
        std::fs::write(&file, b"not really a png").expect("write probe");
        let options = svg_options();
        let href = file.to_string_lossy().into_owned();
        assert!((options.image_href_resolver.resolve_string)(&href, &options).is_none());
        let _ = std::fs::remove_file(&file);
    }
}
