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

pub(super) struct Woff2Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Woff2Reader<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(super) fn rest(&self) -> &'a [u8] {
        self.data.get(self.pos..).unwrap_or_default()
    }

    pub(super) fn skip(&mut self, count: usize) -> Option<()> {
        self.pos = self.pos.checked_add(count)?;
        if self.pos <= self.data.len() {
            Some(())
        } else {
            None
        }
    }

    pub(super) fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let slice = self.data.get(self.pos..self.pos.checked_add(count)?)?;
        self.pos += count;
        Some(slice)
    }

    pub(super) fn u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    pub(super) fn u16(&mut self) -> Option<u16> {
        let value = read_u16(self.data, self.pos)?;
        self.pos += 2;
        Some(value)
    }

    pub(super) fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }

    pub(super) fn u32(&mut self) -> Option<u32> {
        let value = read_u32(self.data, self.pos)?;
        self.pos += 4;
        Some(value)
    }

    pub(super) fn u255(&mut self) -> Option<u16> {
        match self.u8()? {
            253 => Some(((self.u8()? as u16) << 8) | self.u8()? as u16),
            254 => self.u8().map(|value| value as u16 + 506),
            255 => self.u8().map(|value| value as u16 + 253),
            value => Some(value as u16),
        }
    }
}

pub(super) type Woff2GlyfResult = (Vec<u8>, Vec<u8>, Vec<i16>, usize);

#[derive(Clone)]
pub(super) struct Woff2Table {
    tag: u32,
    encoded_len: u32,
    transform: u8,
    data: Option<Vec<u8>>,
}

pub(super) fn decode_woff2(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 48 {
        return None;
    }
    let flavor = read_u32(bytes, 4)?;
    let num_tables = read_u16(bytes, 12)? as usize;
    let total_compressed = read_u32(bytes, 20)? as usize;
    let mut dir_pos = 48usize;
    let mut tables = Vec::with_capacity(num_tables);

    for _ in 0..num_tables {
        let flags = *bytes.get(dir_pos)?;
        dir_pos += 1;
        let tag = if flags & 0x3f == 63 {
            let tag = read_u32(bytes, dir_pos)?;
            dir_pos += 4;
            tag
        } else {
            woff2_known_tag((flags & 0x3f) as usize)?
        };
        let transform = flags >> 6;
        let valid = match tag {
            tag if tag == tag::GLYF || tag == tag::LOCA => transform == 0 || transform == 3,
            tag if tag == tag::HMTX => transform == 0 || transform == 1,
            _ => transform == 0,
        };
        if !valid {
            return None;
        }
        let orig_len = read_woff2_base128(bytes, &mut dir_pos)?;
        let non_null = if tag == tag::GLYF || tag == tag::LOCA {
            transform != 3
        } else {
            transform != 0
        };
        let transform_len = if non_null {
            read_woff2_base128(bytes, &mut dir_pos)?
        } else {
            0
        };
        if tag == tag::LOCA && transform == 0 && transform_len != 0 {
            return None;
        }
        let encoded_len = if non_null { transform_len } else { orig_len };
        tables.push(Woff2Table {
            tag,
            encoded_len,
            transform,
            data: None,
        });
    }

    let compressed = bytes.get(dir_pos..dir_pos.checked_add(total_compressed)?)?;
    let mut decompressed = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .read_to_end(&mut decompressed)
        .ok()?;
    let mut stream = Woff2Reader::new(&decompressed);
    let mut glyf_result: Option<Woff2GlyfResult> = None;

    for table in &mut tables {
        if table.tag == tag::LOCA && table.transform == 0 {
            continue;
        }
        let encoded = stream.take(table.encoded_len as usize)?;
        if table.tag == tag::GLYF && table.transform == 0 {
            glyf_result = Some(inverse_woff2_glyf(encoded)?);
        } else {
            table.data = Some(encoded.to_vec());
        }
    }

    if let Some((glyf, loca, xmins, num_glyphs)) = glyf_result {
        for table in &mut tables {
            if table.tag == tag::GLYF {
                table.data = Some(glyf.clone());
            } else if table.tag == tag::LOCA {
                table.data = Some(loca.clone());
            }
        }
        let maxp = tables
            .iter()
            .find(|table| table.tag == tag::MAXP)
            .and_then(|table| table.data.as_deref())
            .and_then(|data| read_u16(data, 4))
            .unwrap_or(num_glyphs as u16) as usize;
        let hhea = tables
            .iter()
            .find(|table| table.tag == tag::HHEA)
            .and_then(|table| table.data.as_deref())
            .and_then(|data| read_u16(data, 34))
            .unwrap_or(maxp as u16) as usize;
        for table in &mut tables {
            if table.tag == tag::HMTX && table.transform == 1 {
                let encoded = table.data.take()?;
                table.data = Some(inverse_woff2_hmtx(&encoded, maxp, hhea, &xmins)?);
            }
        }
    }

    let output_tables = tables
        .into_iter()
        .filter_map(|table| table.data.map(|data| (table.tag, data)))
        .collect::<Vec<_>>();
    build_woff2_sfnt(flavor, output_tables)
}

pub(super) fn inverse_woff2_glyf(data: &[u8]) -> Option<Woff2GlyfResult> {
    let mut reader = Woff2Reader::new(data);
    reader.u16()?;
    let option_flags = reader.u16()?;
    let num_glyphs = reader.u16()? as usize;
    let index_format = reader.u16()?;
    let sizes = [
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
    ];
    let contours = reader.take(sizes[0])?;
    let points = reader.take(sizes[1])?;
    let mut points_reader = Woff2Reader::new(points);
    let flags = reader.take(sizes[2])?;
    let glyphs = reader.take(sizes[3])?;
    let mut glyph_reader = Woff2Reader::new(glyphs);
    let composites = reader.take(sizes[4])?;
    let mut composite_reader = Woff2Reader::new(composites);
    let bbox_data = reader.take(sizes[5])?;
    let bitmap_len = num_glyphs.div_ceil(32) * 4;
    let bbox_bitmap = bbox_data.get(..bitmap_len)?;
    let mut bbox_reader = Woff2Reader::new(bbox_data.get(bitmap_len..)?);
    let instructions = reader.take(sizes[6])?;
    let overlap = if option_flags & 1 != 0 {
        reader.take(num_glyphs.div_ceil(8))?
    } else {
        &[]
    };

    let mut glyf = Vec::new();
    let mut offsets = Vec::with_capacity(num_glyphs + 1);
    let mut xmins = vec![0i16; num_glyphs];
    let mut flags_pos = 0usize;
    let mut instruction_pos = 0usize;
    let mut contour_pos = 0usize;

    for (glyph, xmin) in xmins.iter_mut().enumerate() {
        offsets.push(glyf.len() as u32);
        let mut contour_reader = Woff2Reader::new(contours.get(contour_pos..)?);
        let n_contours = contour_reader.i16()?;
        contour_pos += 2;
        let explicit_bbox = bbox_bitmap
            .get(glyph >> 3)
            .is_some_and(|byte| byte & (0x80 >> (glyph & 7)) != 0);
        let bbox = if explicit_bbox {
            [
                bbox_reader.i16()?,
                bbox_reader.i16()?,
                bbox_reader.i16()?,
                bbox_reader.i16()?,
            ]
        } else {
            [0, 0, 0, 0]
        };

        if n_contours == 0 {
            if explicit_bbox {
                return None;
            }
        } else if n_contours > 0 {
            let n_contours = n_contours as usize;
            let mut end_points = Vec::with_capacity(n_contours);
            let mut point_count = 0usize;
            for _ in 0..n_contours {
                point_count = point_count.checked_add(points_reader.u255()? as usize)?;
                end_points.push((point_count - 1) as u16);
            }
            let point_flags = flags.get(flags_pos..flags_pos.checked_add(point_count)?)?;
            flags_pos += point_count;
            let mut x = 0i32;
            let mut y = 0i32;
            let mut positions = Vec::with_capacity(point_count);
            let mut output_flags = Vec::with_capacity(point_count);
            let mut x_deltas = Vec::with_capacity(point_count);
            let mut y_deltas = Vec::with_capacity(point_count);
            for &point_flag in point_flags {
                let (dx, dy, consumed) =
                    decode_woff2_triplet(point_flag & 0x7f, glyph_reader.rest())?;
                glyph_reader.skip(consumed)?;
                x += dx;
                y += dy;
                positions.push((x, y));
                x_deltas.push(dx as i16);
                y_deltas.push(dy as i16);
                output_flags.push(if point_flag & 0x80 == 0 { 1 } else { 0 });
            }
            let instruction_length = glyph_reader.u255()? as usize;
            let instructions = instructions
                .get(instruction_pos..instruction_pos.checked_add(instruction_length)?)?;
            instruction_pos += instruction_length;
            let bbox = if explicit_bbox {
                bbox
            } else {
                let x_min = positions.iter().map(|point| point.0).min().unwrap_or(0);
                let x_max = positions.iter().map(|point| point.0).max().unwrap_or(0);
                let y_min = positions.iter().map(|point| point.1).min().unwrap_or(0);
                let y_max = positions.iter().map(|point| point.1).max().unwrap_or(0);
                [x_min as i16, y_min as i16, x_max as i16, y_max as i16]
            };
            if overlap
                .get(glyph >> 3)
                .is_some_and(|byte| byte & (0x80 >> (glyph & 7)) != 0)
                && !output_flags.is_empty()
            {
                output_flags[0] |= 0x40;
            }
            push_u16(&mut glyf, n_contours as u16);
            for value in bbox {
                push_i16(&mut glyf, value);
            }
            for end in end_points {
                push_u16(&mut glyf, end);
            }
            push_u16(&mut glyf, instruction_length as u16);
            glyf.extend_from_slice(instructions);
            glyf.extend_from_slice(&output_flags);
            for delta in x_deltas {
                push_i16(&mut glyf, delta);
            }
            for delta in y_deltas {
                push_i16(&mut glyf, delta);
            }
            *xmin = bbox[0];
        } else if n_contours == -1 {
            if !explicit_bbox {
                return None;
            }
            let component_start = composite_reader.pos;
            let mut have_instructions = false;
            loop {
                let flags = composite_reader.u16()?;
                composite_reader.u16()?;
                let argument_bytes = if flags & 1 != 0 { 4 } else { 2 };
                composite_reader.skip(argument_bytes)?;
                if flags & 8 != 0 {
                    composite_reader.skip(2)?;
                } else if flags & 0x40 != 0 {
                    composite_reader.skip(4)?;
                } else if flags & 0x80 != 0 {
                    composite_reader.skip(8)?;
                }
                have_instructions |= flags & 0x100 != 0;
                if flags & 0x20 == 0 {
                    break;
                }
            }
            let component = composites.get(component_start..composite_reader.pos)?;
            let instruction_length = if have_instructions {
                glyph_reader.u255()? as usize
            } else {
                0
            };
            let instructions = instructions
                .get(instruction_pos..instruction_pos.checked_add(instruction_length)?)?;
            instruction_pos += instruction_length;
            push_u16(&mut glyf, 0xffff);
            for value in bbox {
                push_i16(&mut glyf, value);
            }
            glyf.extend_from_slice(component);
            if have_instructions {
                push_u16(&mut glyf, instruction_length as u16);
                glyf.extend_from_slice(instructions);
            }
            *xmin = bbox[0];
        } else {
            return None;
        }

        while glyf.len() % 4 != 0 {
            glyf.push(0);
        }
    }
    offsets.push(glyf.len() as u32);

    let loca = if index_format == 0 {
        let mut loca = Vec::with_capacity(offsets.len() * 2);
        for offset in offsets {
            push_u16(&mut loca, (offset / 2) as u16);
        }
        loca
    } else {
        let mut loca = Vec::with_capacity(offsets.len() * 4);
        for offset in offsets {
            push_u32(&mut loca, offset);
        }
        loca
    };
    Some((glyf, loca, xmins, num_glyphs))
}

pub(super) fn decode_woff2_triplet(index: u8, data: &[u8]) -> Option<(i32, i32, usize)> {
    let index = index as usize;
    let (x, y, consumed) = match index {
        0..=9 => (0usize, 256 * (index / 2) + *data.first()? as usize, 1),
        10..=19 => (
            256 * ((index - 10) / 2) + *data.first()? as usize,
            0usize,
            1,
        ),
        20..=83 => {
            let byte = *data.first()?;
            let group = (index - 20) / 16;
            let sub = (index - 20) % 16;
            (
                1 + 16 * group + (byte >> 4) as usize,
                1 + 16 * (sub / 4) + (byte & 0x0f) as usize,
                1,
            )
        }
        84..=119 => {
            let group = (index - 84) / 12;
            let sub = (index - 84) % 12;
            (
                1 + 256 * group + *data.first()? as usize,
                1 + 256 * (sub / 4) + *data.get(1)? as usize,
                2,
            )
        }
        120..=123 => (
            ((*data.first()? as usize) << 4) | (*data.get(1)? as usize >> 4),
            ((*data.get(1)? as usize & 0x0f) << 8) | *data.get(2)? as usize,
            3,
        ),
        124..=127 => (
            ((*data.first()? as usize) << 8) | *data.get(1)? as usize,
            ((*data.get(2)? as usize) << 8) | *data.get(3)? as usize,
            4,
        ),
        _ => return None,
    };
    let x_sign = if index & 1 != 0 { 1 } else { -1 };
    let y_sign = if index & 2 != 0 { 1 } else { -1 };
    Some((x as i32 * x_sign, y as i32 * y_sign, consumed))
}

pub(super) fn inverse_woff2_hmtx(
    data: &[u8],
    num_glyphs: usize,
    num_hmetrics: usize,
    xmins: &[i16],
) -> Option<Vec<u8>> {
    let mut reader = Woff2Reader::new(data);
    let flags = reader.u8()?;
    if flags & 0xfc != 0 || flags & 0x03 == 0 || num_hmetrics == 0 {
        return None;
    }
    let advances = (0..num_hmetrics)
        .map(|_| reader.u16())
        .collect::<Option<Vec<_>>>()?;
    let mut bearings = vec![0i16; num_glyphs];
    if flags & 1 == 0 {
        for bearing in bearings.iter_mut().take(num_hmetrics) {
            *bearing = reader.i16()?;
        }
    } else {
        for (index, bearing) in bearings.iter_mut().take(num_hmetrics).enumerate() {
            *bearing = xmins.get(index).copied().unwrap_or(0);
        }
    }
    if flags & 2 == 0 {
        for bearing in bearings.iter_mut().skip(num_hmetrics) {
            *bearing = reader.i16()?;
        }
    } else {
        for (index, bearing) in bearings.iter_mut().enumerate().skip(num_hmetrics) {
            *bearing = xmins.get(index).copied().unwrap_or(0);
        }
    }
    let mut output = Vec::with_capacity(num_glyphs * 2 + num_hmetrics * 2);
    for (index, advance) in advances.iter().enumerate() {
        push_u16(&mut output, *advance);
        push_i16(&mut output, bearings[index]);
    }
    for bearing in bearings.iter().skip(num_hmetrics) {
        push_i16(&mut output, *bearing);
    }
    Some(output)
}

pub(super) fn read_woff2_base128(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for index in 0..5 {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        if index == 0 && byte == 0x80 {
            return None;
        }
        if value & 0xfe00_0000 != 0 {
            return None;
        }
        value = (value << 7) | (byte & 0x7f) as u32;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

pub(super) fn woff2_known_tag(index: usize) -> Option<u32> {
    let tag = match index {
        0 => b"cmap",
        1 => b"head",
        2 => b"hhea",
        3 => b"hmtx",
        4 => b"maxp",
        5 => b"name",
        6 => b"OS/2",
        7 => b"post",
        8 => b"cvt ",
        9 => b"fpgm",
        10 => b"glyf",
        11 => b"loca",
        12 => b"prep",
        13 => b"CFF ",
        14 => b"VORG",
        15 => b"EBDT",
        16 => b"EBLC",
        17 => b"gasp",
        18 => b"hdmx",
        19 => b"kern",
        20 => b"LTSH",
        21 => b"PCLT",
        22 => b"VDMX",
        23 => b"vhea",
        24 => b"vmtx",
        25 => b"BASE",
        26 => b"GDEF",
        27 => b"GPOS",
        28 => b"GSUB",
        29 => b"EBSC",
        30 => b"JSTF",
        31 => b"MATH",
        32 => b"CBDT",
        33 => b"CBLC",
        34 => b"COLR",
        35 => b"CPAL",
        36 => b"SVG ",
        37 => b"sbix",
        38 => b"acnt",
        39 => b"avar",
        40 => b"bdat",
        41 => b"bloc",
        42 => b"bsln",
        43 => b"cvar",
        44 => b"fdsc",
        45 => b"feat",
        46 => b"fmtx",
        47 => b"fvar",
        48 => b"gvar",
        49 => b"hsty",
        50 => b"just",
        51 => b"lcar",
        52 => b"mort",
        53 => b"morx",
        54 => b"opbd",
        55 => b"prop",
        56 => b"trak",
        57 => b"Zapf",
        58 => b"Silf",
        59 => b"Glat",
        60 => b"Gloc",
        61 => b"Feat",
        62 => b"Sill",
        _ => return None,
    };
    Some(u32::from_be_bytes(*tag))
}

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

mod tag {
    pub const GLYF: u32 = u32::from_be_bytes(*b"glyf");
    pub const LOCA: u32 = u32::from_be_bytes(*b"loca");
    pub const HMTX: u32 = u32::from_be_bytes(*b"hmtx");
    pub const HHEA: u32 = u32::from_be_bytes(*b"hhea");
    pub const MAXP: u32 = u32::from_be_bytes(*b"maxp");
    pub const HEAD: u32 = u32::from_be_bytes(*b"head");
}

#[cfg(test)]
mod woff2_tests {
    use super::*;

    #[test]
    fn decodes_woff2_triplets() {
        assert_eq!(decode_woff2_triplet(21, &[0x21]), Some((3, -2, 1)));
        assert_eq!(decode_woff2_triplet(84, &[0x05, 0x0a]), Some((-6, -11, 2)));
        assert_eq!(
            decode_woff2_triplet(125, &[0x01, 0x02, 0x03, 0x04]),
            Some((258, -772, 4))
        );
    }

    #[test]
    fn reconstructs_empty_transformed_glyf() {
        let mut data = Vec::new();
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);
        push_u16(&mut data, 2);
        push_u16(&mut data, 0);
        for size in [4u32, 0, 0, 0, 0, 4, 0] {
            push_u32(&mut data, size);
        }
        push_u16(&mut data, 0);
        push_u16(&mut data, 0);
        data.extend_from_slice(&[0u8; 4]);

        let (glyf, loca, xmins, count) = inverse_woff2_glyf(&data).unwrap();
        assert!(glyf.is_empty());
        assert_eq!(loca, vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(xmins, vec![0, 0]);
        assert_eq!(count, 2);
    }

    #[test]
    fn reconstructs_transformed_hmtx() {
        let mut data = vec![2u8];
        push_u16(&mut data, 500);
        push_u16(&mut data, 600);
        push_i16(&mut data, -10);
        push_i16(&mut data, 20);
        let output = inverse_woff2_hmtx(&data, 3, 2, &[100, 200, 30]).unwrap();
        let mut expected = Vec::new();
        push_u16(&mut expected, 500);
        push_i16(&mut expected, -10);
        push_u16(&mut expected, 600);
        push_i16(&mut expected, 20);
        push_i16(&mut expected, 30);
        assert_eq!(output, expected);
    }
}
