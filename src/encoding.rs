pub(crate) const CP1252_HIGH: [char; 32] = [
    '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{0192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02c6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{fffd}', '\u{017d}', '\u{fffd}',
    '\u{fffd}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02dc}', '\u{2122}', '\u{0161}', '\u{203a}', '\u{0153}', '\u{fffd}', '\u{017e}', '\u{0178}',
];

pub fn decode_html_bytes(bytes: &[u8], encoding: &str) -> String {
    match encoding
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '_'], "")
        .as_str()
    {
        "ascii" | "usascii" => bytes
            .iter()
            .map(|&byte| {
                if byte < 0x80 {
                    byte as char
                } else {
                    '\u{fffd}'
                }
            })
            .collect(),
        "windows1252" | "cp1252" | "iso88591" | "latin1" => bytes
            .iter()
            .map(|&byte| {
                if byte < 0x80 {
                    byte as char
                } else if byte < 0xa0 {
                    CP1252_HIGH[(byte - 0x80) as usize]
                } else {
                    char::from_u32(byte as u32).unwrap_or('\u{fffd}')
                }
            })
            .collect(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}
