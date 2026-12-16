use super::*;
use super::encrypt::{hex_string, md5};
use super::outline::FontRefs;

pub(super) fn write_embedded_font(
    pdf: &mut Pdf,
    font: &crate::layout::EmbeddedFont,
    refs: &FontRefs,
    used_chars: &HashSet<char>,
    subset: bool,
    hide_names: bool,
) {
    let family = if hide_names {
        hidden_name("Font", &font.family)
    } else {
        font.family.clone()
    };
    let info = SystemInfo {
        registry: Str(b"Adobe"),
        ordering: Str(b"Identity"),
        supplement: 0,
    };

    // Subsetting keeps glyph IDs, so the Identity CID mapping still applies.
    // CFF fonts are embedded whole.
    let data = if subset && !font.is_cff {
        let wanted: HashSet<u16> = used_chars
            .iter()
            .filter_map(|ch| font.glyphs.get(ch).copied())
            .collect();
        crate::layout::subset_truetype(&font.data, &wanted).unwrap_or_else(|| font.data.clone())
    } else {
        font.data.clone()
    };

    if font.is_cff {
        pdf.stream(refs.file, data.as_slice())
            .pair(Name(b"Subtype"), Name(b"CIDFontType0C"))
            .finish();
    } else {
        pdf.stream(refs.file, data.as_slice())
            .pair(Name(b"Length1"), data.len() as i32)
            .finish();
    }

    let mut cmap = UnicodeCmap::<u16>::new(Name(b"Custom"), info);
    for (ch, glyph) in sorted_glyphs(font) {
        if used_chars.contains(&ch) {
            cmap.pair(glyph, ch);
        }
    }
    pdf.stream(refs.to_unicode, cmap.finish().as_slice())
        .finish();

    let mut descriptor = pdf.font_descriptor(refs.descriptor);
    descriptor
        .name(Name(family.as_bytes()))
        .flags(FontFlags::NON_SYMBOLIC)
        .bbox(Rect::new(
            0.0,
            font.descent * 1000.0,
            1000.0,
            font.ascent * 1000.0,
        ))
        .italic_angle(0.0)
        .ascent(font.ascent * 1000.0)
        .descent(font.descent * 1000.0)
        .cap_height(font.ascent * 700.0)
        .stem_v(50.0);
    if font.is_cff {
        descriptor.font_file3(refs.file);
    } else {
        descriptor.font_file2(refs.file);
    }
    descriptor.finish();

    let mut cid = pdf.cid_font(refs.cid);
    cid.subtype(if font.is_cff {
        CidFontType::Type0
    } else {
        CidFontType::Type2
    })
    .base_font(Name(family.as_bytes()))
    .system_info(info)
    .font_descriptor(refs.descriptor)
    .cid_to_gid_map_predefined(Name(b"Identity"));
    {
        let mut widths = cid.widths();
        // /W entries must be in ascending CID (glyph id) order, so sort by glyph, not char
        let mut by_glyph: Vec<(u16, f32)> = sorted_glyphs(font)
            .into_iter()
            .filter(|(ch, _)| used_chars.contains(ch))
            .map(|(ch, glyph)| {
                let width = font.advance.get(&ch).copied().unwrap_or(0.5) * 1000.0;
                (glyph, width)
            })
            .collect();
        by_glyph.sort_by_key(|&(glyph, _)| glyph);
        // shortcut: dedup assumes advance depends only on the glyph (true for load_font), revisit if per-char advances appear
        by_glyph.dedup_by_key(|&mut (glyph, _)| glyph);
        for (glyph, width) in by_glyph {
            widths.consecutive(glyph, [width]);
        }
        widths.finish();
    }
    cid.finish();

    pdf.type0_font(refs.type0)
        .base_font(Name(family.as_bytes()))
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(refs.cid)
        .to_unicode(refs.to_unicode)
        .finish();
}

// HashMap order varies between runs; sorted order keeps the output reproducible.
// Encryption does not cover PDF names, so with encryption on, names built from document text are hashed.
pub(super) fn hidden_name(prefix: &str, text: &str) -> String {
    format!("{prefix}{}", hex_string(&md5(text.as_bytes())))
}

fn sorted_glyphs(font: &crate::layout::EmbeddedFont) -> Vec<(char, u16)> {
    let mut glyphs: Vec<(char, u16)> = font
        .glyphs
        .iter()
        .map(|(&ch, &glyph)| (ch, glyph))
        .collect();
    glyphs.sort_unstable();
    glyphs
}

pub(super) fn collect_used_chars(document: &Document) -> HashSet<char> {
    let mut chars = HashSet::from(['?']);
    for page in &document.pages {
        for line in page
            .lines
            .iter()
            .chain(page.overlays.iter().map(|o| &o.line))
        {
            for item in &line.items {
                match item {
                    InlineItem::Text(run) => chars.extend(run.text.chars()),
                    InlineItem::Form(form) => {
                        chars.extend(form.control.display_text().chars());
                        chars.extend(form.control.field_name().chars());
                    }
                    InlineItem::Image(_) => {}
                }
            }
        }
    }
    if let Some(page_text) = &document.page_text {
        chars.extend(page_text.chars());
    }
    chars
}

pub(super) fn font_resource(font: FontId) -> Vec<u8> {
    match font {
        FontId::Builtin(kind) => kind.resource_name().to_vec(),
        FontId::Embedded(index) => format!("E{}", index + 1).into_bytes(),
    }
}

pub(super) fn to_cids(text: &str, font: &crate::layout::EmbeddedFont) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.chars().count() * 2);
    for ch in text.chars() {
        let glyph = font
            .glyphs
            .get(&ch)
            .or_else(|| font.glyphs.get(&'?'))
            .copied()
            .unwrap_or(0);
        bytes.extend_from_slice(&glyph.to_be_bytes());
    }
    bytes
}

pub(super) fn encode_font_text(
    text: &str,
    font: FontId,
    embedded: Option<&crate::layout::EmbeddedFont>,
) -> Vec<u8> {
    match font {
        FontId::Builtin(kind) => kind.encode(text),
        FontId::Embedded(_) => embedded.map(|font| to_cids(text, font)).unwrap_or_default(),
    }
}
