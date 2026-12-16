use super::*;

impl Collector {
    /// Loads the bundled DejaVu Sans family the first time text asks for it, so
    /// `font-family: "DejaVu Sans"` works without a font file. Other families are not bundled.
    pub(in crate::layout) fn ensure_bundled_font(&mut self, family: &str) {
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

    pub(in crate::layout) fn load_pdf_a_fonts(&mut self) {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            if let Some(font) = load_pdf_a_font(bold, italic) {
                self.fonts.push(font);
            }
        }
    }

    /// Registers every font file in `dir` under the family name stored in the
    /// font. Fonts already loaded through `@font-face` keep precedence.
    pub(in crate::layout) fn load_font_dir(&mut self, dir: &Path) {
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

    pub(in crate::layout) fn load_fonts(&mut self, faces: &[FontFace]) {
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
