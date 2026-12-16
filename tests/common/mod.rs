// Each tests/*.rs file is its own crate and uses only some helpers, so unused ones are expected here.
#![allow(dead_code)]

pub fn text_matrices(raw: &str) -> Vec<(f32, f32)> {
    raw.match_indices("1 0 0 1 ")
        .filter_map(|(index, _)| {
            let rest = &raw[index + "1 0 0 1 ".len()..];
            let end = rest.find(" Tm")?;
            let values = rest[..end]
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            if values.len() >= 2 {
                Some((values[0], values[1]))
            } else {
                None
            }
        })
        .collect()
}

pub fn pdf_rects(raw: &str) -> Vec<[f32; 4]> {
    raw.match_indices(" re")
        .filter_map(|(index, _)| {
            let start = raw[..index].rfind('\n').map_or(0, |newline| newline + 1);
            let values = raw[start..index]
                .split_whitespace()
                .filter_map(|value| value.parse::<f32>().ok())
                .collect::<Vec<_>>();
            values.try_into().ok()
        })
        .collect()
}
