mod common;

#[test]
fn renders_additional_builtin_font_families() {
    let pdf = html2pdf_rs::render_html(
        "<p style=\"font-family:Times,serif\">Satu</p>\
         <p style=\"font-family:Courier,monospace\">Dua</p>\
         <p style=\"font-family:Symbol\">&#x221E;</p>\
         <p style=\"font-family:ZapfDingbats\">&#x2714;</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/BaseFont /Times-Roman"));
    assert!(raw.contains("/BaseFont /Courier"));
    assert!(raw.contains("/BaseFont /Symbol"));
    assert!(raw.contains("/BaseFont /ZapfDingbats"));
}

#[test]
fn decodes_windows_1252_html_bytes() {
    let decoded =
        html2pdf_rs::decode_html_bytes(b"<title>Caf\xe9 \x93Tes\x94</title>", "windows-1252");

    assert_eq!(decoded, "<title>Caf\u{e9} \u{201c}Tes\u{201d}</title>");
}

#[test]
fn decodes_ascii_with_replacement_for_high_bytes() {
    let decoded = html2pdf_rs::decode_html_bytes(b"abc\xe9", "ASCII");

    assert_eq!(decoded, "abc\u{fffd}");
}

#[test]
fn renders_pdf_with_text() {
    let pdf = html2pdf_rs::render_html("<h1>Halo</h1><p>Dunia dompdf</p>");
    assert!(pdf.starts_with(b"%PDF-"));

    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("Halo"));
    assert!(raw.contains("Dunia"));
}

#[test]
fn applies_font_shorthand() {
    use html2pdf_rs::css::{Style, apply_declarations, parse_declarations};

    let mut style = Style::default();
    apply_declarations(
        &mut style,
        &parse_declarations("font:italic bold 16px/1.5 \"Times New Roman\", serif"),
        12.0,
    );
    assert!(style.bold);
    assert!(style.italic);
    assert_eq!(style.font_family, "Times New Roman");
    assert!((style.font_size - 12.0).abs() < 0.001);
    assert!((style.line_height - 1.5).abs() < 0.001);

    let mut style = Style {
        bold: true,
        ..Style::default()
    };
    apply_declarations(&mut style, &parse_declarations("font:12pt Arial"), 12.0);
    assert!(!style.bold);
    assert!(!style.italic);
    assert_eq!(style.font_family, "Arial");
    assert!((style.font_size - 12.0).abs() < 0.001);
    assert!((style.line_height - 1.2).abs() < 0.001);
}

#[test]
fn embeds_bold_face_for_bold_text() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:F;src:url('DejaVuSans.ttf');}\
         @font-face{font-family:F;src:url('DejaVuSans-Bold.ttf');font-weight:bold;}\
         p{font-family:F}</style><p>A <strong>B</strong></p>",
        &base,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert_eq!(raw.matches("/FontFile2").count(), 2);
}

#[test]
fn embeds_ttf_font() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.ttf');}\
         p{font-family:DejaVu}</style><p>Halo Unicode</p>",
        &base,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Subtype /Type0"));
    assert!(raw.contains("/Identity-H"));
    assert!(raw.contains("/FontFile2"));
    assert!(raw.contains("Tj"));
}

fn encode_woff2_base128(value: u32, output: &mut Vec<u8>) {
    let mut value = value;
    let mut bytes = Vec::new();
    loop {
        bytes.push((value & 0x7f) as u8);
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    bytes.reverse();
    let count = bytes.len();
    for (index, byte) in bytes.into_iter().enumerate() {
        output.push(if index + 1 == count {
            byte
        } else {
            byte | 0x80
        });
    }
}

fn make_test_woff2(ttf: &[u8]) -> Vec<u8> {
    fn u16be(bytes: &[u8], offset: usize) -> usize {
        u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize
    }
    fn u32be(bytes: &[u8], offset: usize) -> usize {
        u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize
    }
    fn known_index(tag: &[u8; 4]) -> Option<u8> {
        let tags = [
            b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ",
            b"fpgm", b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp",
            b"hdmx", b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF",
            b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL",
            b"SVG ", b"sbix", b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc",
            b"feat", b"fmtx", b"fvar", b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx",
            b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat", b"Gloc", b"Feat", b"Sill",
        ];
        tags.iter()
            .position(|candidate| **candidate == *tag)
            .map(|index| index as u8)
    }

    let num_tables = u16be(ttf, 4);
    let mut directory = Vec::new();
    let mut font_data = Vec::new();
    for index in 0..num_tables {
        let record = 12 + index * 16;
        let tag = &ttf[record..record + 4];
        let tag = <&[u8; 4]>::try_from(tag).unwrap();
        let offset = u32be(ttf, record + 8);
        let length = u32be(ttf, record + 12);
        let data = &ttf[offset..offset + length];
        let known = known_index(tag);
        let mut flags = known.unwrap_or(63);
        if tag == b"glyf" || tag == b"loca" {
            flags |= 3 << 6;
        }
        if known.is_none() {
            directory.push(flags);
            directory.extend_from_slice(tag);
        } else {
            directory.push(flags);
        }
        encode_woff2_base128(length as u32, &mut directory);
        font_data.extend_from_slice(data);
    }

    let mut compressed = Vec::new();
    {
        let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 11, 22);
        std::io::Write::write_all(&mut writer, &font_data).unwrap();
    }
    let mut output = Vec::new();
    output.extend_from_slice(b"wOF2");
    output.extend_from_slice(&ttf[0..4]);
    let total_len = 48 + directory.len() + compressed.len();
    output.extend_from_slice(&(total_len as u32).to_be_bytes());
    output.extend_from_slice(&(num_tables as u16).to_be_bytes());
    output.extend_from_slice(&0u16.to_be_bytes());
    output.extend_from_slice(&(ttf.len() as u32).to_be_bytes());
    output.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    output.extend_from_slice(&1u16.to_be_bytes());
    output.extend_from_slice(&0u16.to_be_bytes());
    output.extend_from_slice(&[0u8; 20]);
    output.extend_from_slice(&directory);
    output.extend_from_slice(&compressed);
    output
}

#[test]
fn embeds_woff2_font() {
    use std::fs;

    let source =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/DejaVuSans.ttf");
    let ttf = fs::read(source).unwrap();
    let woff2 = make_test_woff2(&ttf);
    let directory = std::env::temp_dir().join(format!("html2pdf-rs-woff2-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("DejaVuSans.woff2");
    fs::write(&path, &woff2).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.woff2');}\
         p{font-family:DejaVu}</style><p>Halo WOFF2</p>",
        &directory,
    );
    fs::remove_dir_all(&directory).unwrap();
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/FontFile2"), "missing embedded font");
    assert!(raw.contains("Tj"), "missing text");
}

#[test]
fn embeds_production_woff2_font() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.woff2');}\
         p{font-family:DejaVu}</style><p>Halo WOFF2 produksi</p>",
        &base,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/FontFile2"), "missing embedded font");
    assert!(raw.contains("Tj"), "missing text");
}

fn encode_woff1(sfnt: &[u8]) -> Vec<u8> {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    let get_u16 = |offset: usize| u16::from_be_bytes(sfnt[offset..offset + 2].try_into().unwrap());
    let get_u32 = |offset: usize| u32::from_be_bytes(sfnt[offset..offset + 4].try_into().unwrap());
    let flavor = get_u32(0);
    let num_tables = get_u16(4) as usize;
    let mut directory = Vec::new();
    let mut payload = Vec::new();

    for index in 0..num_tables {
        let base = 12 + index * 16;
        let tag = get_u32(base);
        let checksum = get_u32(base + 4);
        let offset = get_u32(base + 8) as usize;
        let length = get_u32(base + 12) as usize;
        let original = &sfnt[offset..offset + length];
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(original).unwrap();
        let encoded = encoder.finish().unwrap();
        let compressed = if encoded.len() < original.len() {
            encoded
        } else {
            original.to_vec()
        };
        let table_offset = 44 + num_tables * 20 + payload.len();
        directory.extend_from_slice(&tag.to_be_bytes());
        directory.extend_from_slice(&(table_offset as u32).to_be_bytes());
        directory.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        directory.extend_from_slice(&(length as u32).to_be_bytes());
        directory.extend_from_slice(&checksum.to_be_bytes());
        payload.extend_from_slice(&compressed);
        let padding = (4 - payload.len() % 4) % 4;
        payload.resize(payload.len() + padding, 0);
    }

    let mut woff = Vec::new();
    woff.extend_from_slice(b"wOFF");
    woff.extend_from_slice(&flavor.to_be_bytes());
    woff.extend_from_slice(&((44 + directory.len() + payload.len()) as u32).to_be_bytes());
    woff.extend_from_slice(&(num_tables as u16).to_be_bytes());
    woff.extend_from_slice(&0u16.to_be_bytes());
    woff.extend_from_slice(&(sfnt.len() as u32).to_be_bytes());
    woff.extend_from_slice(&1u16.to_be_bytes());
    woff.extend_from_slice(&0u16.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&0u32.to_be_bytes());
    woff.extend_from_slice(&directory);
    woff.extend_from_slice(&payload);
    woff
}

#[test]
fn embeds_woff_font() {
    use std::fs;

    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let woff = encode_woff1(&fs::read(source.join("DejaVuSans.ttf")).unwrap());
    let directory = std::env::temp_dir().join(format!("html2pdf-rs-woff-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("DejaVu.woff"), woff).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:W;src:url('DejaVu.woff')}\
         p{font-family:W}</style><p>Halo WOFF</p>",
        &directory,
    );
    fs::remove_dir_all(&directory).ok();
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/FontFile2"));
    assert!(raw.contains("Tj"));
}

#[test]
fn font_subsetting_shrinks_embedded_truetype() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let html = "<style>@font-face{font-family:F;src:url('DejaVuSans.woff2');}\
                p{font-family:F}</style><p>Hi</p>";
    let subset = html2pdf_rs::render_html_with_options(
        html,
        &fixtures,
        &html2pdf_rs::Options::default(),
    );
    let full = html2pdf_rs::render_html_with_options(
        html,
        &fixtures,
        &html2pdf_rs::Options::default().no_font_subsetting(),
    );
    assert!(subset.len() < full.len());
}

#[test]
fn dejavu_sans_renders_unicode_without_a_font_file() {
    let pdf = html2pdf_rs::render_html("<p style=\"font-family:'DejaVu Sans'\">שלום</p>");
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("/FontFile2"));
    assert!(!raw.contains("(????)"));
}

#[test]
fn cid_font_widths_are_sorted_by_glyph_id() {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let pdf = html2pdf_rs::render_html_with_base(
        "<style>@font-face{font-family:DejaVu;src:url('DejaVuSans.ttf');}\
         p{font-family:DejaVu}</style><p>zyx Halo Жж ABC Halo</p>",
        &base,
    );
    let raw = String::from_utf8_lossy(&pdf);
    let glyph_ids = cid_width_glyph_ids(&raw);

    assert!(glyph_ids.len() > 3, "expected several glyph widths, got {glyph_ids:?}");
    assert!(
        glyph_ids.windows(2).all(|pair| pair[0] < pair[1]),
        "/W glyph ids must be strictly ascending (sorted, no duplicates): {glyph_ids:?}"
    );
}

// Expands the CIDFont /W array into the glyph ids it covers, in written order.
fn cid_width_glyph_ids(raw: &str) -> Vec<u32> {
    let body = &raw[raw.find("/W [").expect("CIDFont /W array") + 4..];
    // Find the bracket that closes /W, so nested width arrays do not end the scan early.
    let mut depth = 1;
    let end = body
        .char_indices()
        .find_map(|(index, ch)| {
            match ch {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        })
        .expect("unterminated /W array");
    let mut tokens = body[..end].split_whitespace();
    let mut ids = Vec::new();
    while let Some(first) = tokens.next() {
        let first: u32 = first.parse().expect("glyph id");
        let mut count = 0;
        let mut token = tokens.next().expect("width array");
        loop {
            if !token.trim_matches(['[', ']']).is_empty() {
                count += 1;
            }
            if token.ends_with(']') {
                break;
            }
            token = tokens.next().expect("width array");
        }
        ids.extend(first..first + count);
    }
    ids
}
