use super::*;

/// Keeps only the glyphs in `wanted` (plus whatever composite glyphs reference)
/// in a TrueType font. Glyph IDs are unchanged, so the Identity CID mapping in
/// the PDF still points at the right outlines. Unused glyphs become empty.
/// Returns `None` for data that is not a parseable TrueType font.
pub(crate) fn subset_truetype(data: &[u8], wanted: &HashSet<u16>) -> Option<Vec<u8>> {
    let flavor = read_u32(data, 0)?;
    let table_count = read_u16(data, 4)? as usize;
    let mut tables: HashMap<u32, &[u8]> = HashMap::new();
    for index in 0..table_count {
        let record = 12 + index * 16;
        let tag = read_u32(data, record)?;
        let offset = read_u32(data, record + 8)? as usize;
        let length = read_u32(data, record + 12)? as usize;
        tables.insert(tag, data.get(offset..offset.checked_add(length)?)?);
    }

    let head = *tables.get(&tag::HEAD)?;
    let maxp = *tables.get(&tag::MAXP)?;
    let loca = *tables.get(&tag::LOCA)?;
    let glyf = *tables.get(&tag::GLYF)?;
    let short_loca = read_u16(head, 50)? == 0;
    let glyph_count = read_u16(maxp, 4)? as usize;

    let mut offsets = Vec::with_capacity(glyph_count + 1);
    for index in 0..=glyph_count {
        let offset = if short_loca {
            read_u16(loca, index * 2)? as usize * 2
        } else {
            read_u32(loca, index * 4)? as usize
        };
        offsets.push(offset.min(glyf.len()));
    }
    let glyph_bytes = |gid: usize| -> &[u8] {
        let start = offsets[gid];
        let end = offsets[gid + 1].max(start);
        &glyf[start..end]
    };

    // Keep composite components alive too.
    let mut needed = HashSet::new();
    let mut pending: Vec<u16> = wanted.iter().copied().collect();
    pending.push(0);
    while let Some(gid) = pending.pop() {
        if (gid as usize) >= glyph_count || !needed.insert(gid) {
            continue;
        }
        let glyph = glyph_bytes(gid as usize);
        if glyph.len() < 10 || read_u16(glyph, 0)? & 0x8000 == 0 {
            continue;
        }
        let mut position = 10;
        loop {
            let flags = read_u16(glyph, position)?;
            pending.push(read_u16(glyph, position + 2)?);
            position += 4 + if flags & 0x0001 != 0 { 4 } else { 2 };
            position += if flags & 0x0008 != 0 {
                2
            } else if flags & 0x0040 != 0 {
                4
            } else if flags & 0x0080 != 0 {
                8
            } else {
                0
            };
            if flags & 0x0020 == 0 {
                break;
            }
        }
    }

    // Rebuild with long offsets so every glyph can be padded to four bytes.
    let mut new_glyf = Vec::new();
    let mut new_loca = Vec::with_capacity((glyph_count + 1) * 4);
    for gid in 0..glyph_count {
        push_u32(&mut new_loca, new_glyf.len() as u32);
        if needed.contains(&(gid as u16)) {
            new_glyf.extend_from_slice(glyph_bytes(gid));
            let padding = (4 - new_glyf.len() % 4) % 4;
            new_glyf.resize(new_glyf.len() + padding, 0);
        }
    }
    push_u32(&mut new_loca, new_glyf.len() as u32);

    let mut new_head = head.to_vec();
    new_head[50..52].copy_from_slice(&1i16.to_be_bytes());

    let mut output = Vec::new();
    for (&tag_value, &table) in &tables {
        match tag_value {
            tag::HEAD | tag::LOCA | tag::GLYF => {}
            _ => output.push((tag_value, table.to_vec())),
        }
    }
    output.push((tag::HEAD, new_head));
    output.push((tag::LOCA, new_loca));
    output.push((tag::GLYF, new_glyf));
    build_woff2_sfnt(flavor, output)
}

pub(super) fn build_woff2_sfnt(flavor: u32, mut tables: Vec<(u32, Vec<u8>)>) -> Option<Vec<u8>> {
    tables.sort_by_key(|table| table.0);
    tables.dedup_by_key(|table| table.0);
    let num_tables = tables.len();
    let mut search_range = 16usize;
    let mut entry_selector = 0u16;
    while search_range * 2 <= num_tables * 16 {
        search_range *= 2;
        entry_selector += 1;
    }
    let range_shift = (num_tables * 16).saturating_sub(search_range);
    let mut prepared = Vec::with_capacity(num_tables);
    for (tag, data) in tables {
        let mut data = data;
        if tag == tag::HEAD && data.len() >= 12 {
            data[8..12].copy_from_slice(&0u32.to_be_bytes());
        }
        prepared.push((tag, data));
    }
    let mut offset = 12 + num_tables * 16;
    let mut directory = Vec::with_capacity(num_tables * 16);
    for (tag, data) in &prepared {
        push_u32(&mut directory, *tag);
        push_u32(&mut directory, sfnt_checksum(data));
        push_u32(&mut directory, offset as u32);
        push_u32(&mut directory, data.len() as u32);
        offset += data.len() + (4 - data.len() % 4) % 4;
    }
    let mut output = Vec::with_capacity(offset);
    push_u32(&mut output, flavor);
    push_u16(&mut output, num_tables as u16);
    push_u16(&mut output, search_range as u16);
    push_u16(&mut output, entry_selector);
    push_u16(&mut output, range_shift as u16);
    output.extend_from_slice(&directory);
    let mut head_offset = None;
    let mut current_offset = 12 + num_tables * 16;
    for (tag, data) in &prepared {
        if *tag == tag::HEAD {
            head_offset = Some(current_offset + 8);
        }
        output.extend_from_slice(data);
        let padding = (4 - data.len() % 4) % 4;
        output.resize(output.len() + padding, 0);
        current_offset += data.len() + padding;
    }
    if let Some(head_offset) = head_offset {
        let adjustment = 0xb1b0_afbau32.wrapping_sub(sfnt_checksum(&output));
        output[head_offset..head_offset + 4].copy_from_slice(&adjustment.to_be_bytes());
    }
    Some(output)
}

pub(super) fn sfnt_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.as_chunks::<4>().0 {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    let remainder = &data[data.len() / 4 * 4..];
    if !remainder.is_empty() {
        let mut padded = [0u8; 4];
        padded[..remainder.len()].copy_from_slice(remainder);
        sum = sum.wrapping_add(u32::from_be_bytes(padded));
    }
    sum
}

pub(super) fn push_i16(output: &mut Vec<u8>, value: i16) {
    output.extend_from_slice(&value.to_be_bytes());
}
