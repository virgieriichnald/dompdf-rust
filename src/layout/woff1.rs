use super::*;

pub(super) fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

pub(super) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

pub(super) fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_be_bytes());
}

pub(super) fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_be_bytes());
}

pub(super) fn decode_font_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.get(0..4)? {
        b"wOFF" => decode_woff1(bytes),
        b"wOF2" => decode_woff2(bytes),
        _ => Some(bytes.to_vec()),
    }
}

pub(super) fn decode_woff1(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 44 {
        return None;
    }
    let flavor = read_u32(bytes, 4)?;
    let num_tables = read_u16(bytes, 12)? as usize;
    let total_sfnt_size = read_u32(bytes, 16)? as usize;
    let mut records = Vec::with_capacity(num_tables);

    for index in 0..num_tables {
        let base = 44 + index * 20;
        let tag = read_u32(bytes, base)?;
        let offset = read_u32(bytes, base + 4)? as usize;
        let compressed = read_u32(bytes, base + 8)? as usize;
        let original = read_u32(bytes, base + 12)? as usize;
        let checksum = read_u32(bytes, base + 16)?;
        let source = bytes.get(offset..offset.checked_add(compressed)?)?;
        let data = if compressed < original {
            let mut decoder = flate2::read::ZlibDecoder::new(source);
            let mut data = Vec::with_capacity(original);
            decoder.read_to_end(&mut data).ok()?;
            data
        } else {
            source.to_vec()
        };
        if data.len() != original {
            return None;
        }
        records.push((tag, checksum, data));
    }
    records.sort_by_key(|record| record.0);

    let mut search_range = 16usize;
    let mut entry_selector = 0u16;
    while search_range * 2 <= num_tables * 16 {
        search_range *= 2;
        entry_selector += 1;
    }
    let range_shift = (num_tables * 16).saturating_sub(search_range);
    let mut output = Vec::with_capacity(total_sfnt_size.max(12 + num_tables * 16));
    push_u32(&mut output, flavor);
    push_u16(&mut output, num_tables as u16);
    push_u16(&mut output, search_range as u16);
    push_u16(&mut output, entry_selector);
    push_u16(&mut output, range_shift as u16);

    let mut offset = 12 + num_tables * 16;
    for (tag, checksum, data) in &records {
        push_u32(&mut output, *tag);
        push_u32(&mut output, *checksum);
        push_u32(&mut output, offset as u32);
        push_u32(&mut output, data.len() as u32);
        offset += data.len() + (4 - data.len() % 4) % 4;
    }
    for (_, _, data) in &records {
        output.extend_from_slice(data);
        let padding = (4 - data.len() % 4) % 4;
        output.resize(output.len() + padding, 0);
    }

    Some(output)
}
