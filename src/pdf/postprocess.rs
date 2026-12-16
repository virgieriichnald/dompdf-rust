use super::encrypt::{
    build_encryption, encrypt_object, encrypts, hex_string, md5, refuse_plaintext,
    refuse_plaintext_panic,
};
use super::meta::{build_srgb_icc, build_xmp, pdf_escape};
use super::*;

#[derive(Clone)]
struct PdfObject {
    id: u32,
    body: Vec<u8>,
}

struct TrailerInfo {
    size: u32,
    root: u32,
    info: Option<u32>,
}

pub(super) fn postprocess_pdf(mut bytes: Vec<u8>, document: &Document) -> Vec<u8> {
    let (mut prefix, mut objects, trailer) = match parse_pdf_parts(&bytes) {
        Some(parts) => parts,
        None => return refuse_plaintext(bytes, document),
    };
    let trailer_info = match parse_trailer(&trailer) {
        Some(info) => info,
        None => return refuse_plaintext(bytes, document),
    };
    let mut size = trailer_info.size;
    if document.pdf_a && prefix.starts_with(b"%PDF-1.") {
        prefix[..8].copy_from_slice(b"%PDF-1.4");
    }

    let mut extras = Vec::new();
    let mut output_intent_id = None;
    let mut output_profile_id = None;
    let mut metadata_id = None;
    if document.pdf_a {
        output_intent_id = Some(size);
        size += 1;
        output_profile_id = Some(size);
        size += 1;
    }
    if document.pdf_a || document.pdf_ua {
        metadata_id = Some(size);
        size += 1;
    }
    let encrypt_id = if encrypts(document) {
        let id = size;
        size += 1;
        Some(id)
    } else {
        None
    };

    let user_password = document.user_password.as_deref().unwrap_or("");
    let owner_password = document.owner_password.as_deref().unwrap_or(user_password);
    let file_id = md5(&[bytes.as_slice(), user_password.as_bytes()].concat());
    let encryption = encrypt_id.map(|id| {
        build_encryption(
            user_password,
            owner_password,
            &file_id,
            id,
            document.aes_encrypt,
        )
    });

    if let Some(id) = metadata_id {
        let xmp = build_xmp(document);
        let mut body = format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n",
            xmp.len()
        )
        .into_bytes();
        body.extend_from_slice(&xmp);
        body.extend_from_slice(b"\nendstream\n");
        extras.push(PdfObject { id, body });
    }
    if let Some(id) = output_profile_id {
        let profile = build_srgb_icc();
        let mut body = format!("<< /N 3 /Length {} >>\nstream\n", profile.len()).into_bytes();
        body.extend_from_slice(&profile);
        body.extend_from_slice(b"\nendstream\n");
        extras.push(PdfObject { id, body });
    }
    if let Some(id) = output_intent_id {
        let profile_id = output_profile_id.unwrap_or(0);
        let body = format!(
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB IEC61966-2.1) /RegistryName (http://www.color.org) /Info (sRGB IEC61966-2.1) /DestOutputProfile {profile_id} 0 R >>\n"
        );
        extras.push(PdfObject {
            id,
            body: body.into_bytes(),
        });
    }

    if let Some(metadata) = metadata_id {
        let entry = format!("/Metadata {metadata} 0 R\n");
        insert_dict_entry(&mut objects, trailer_info.root, &entry);
    }
    if let Some(output_intent) = output_intent_id {
        let entry = format!("/OutputIntents [{output_intent} 0 R]\n");
        insert_dict_entry(&mut objects, trailer_info.root, &entry);
    }
    if let Some(lang) = &document.lang
        && !dict_contains_key(&objects, trailer_info.root, b"/Lang")
    {
        let entry = format!("/Lang ({})\n", pdf_escape(lang));
        insert_dict_entry(&mut objects, trailer_info.root, &entry);
    }

    if let Some(encryption) = &encryption {
        for object in objects.iter_mut().chain(extras.iter_mut()) {
            if object.id == encryption.object_id {
                continue;
            }
            object.body = encrypt_object(
                &object.body,
                &encryption.file_key,
                object.id,
                encryption.aes,
            )
            .unwrap_or_else(|| refuse_plaintext_panic());
        }
    }
    objects.extend(extras);
    if let Some(encryption) = &encryption {
        objects.push(PdfObject {
            id: encryption.object_id,
            body: encryption.body.clone(),
        });
    }
    objects.sort_by_key(|object| object.id);

    let mut out = prefix;
    let mut offsets = vec![0usize; size as usize];
    for object in &objects {
        offsets[object.id as usize] = out.len();
        out.extend_from_slice(format!("{} 0 obj\n", object.id).as_bytes());
        out.extend_from_slice(&object.body);
        out.extend_from_slice(b"endobj\n");
    }
    let xref_offset = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", size).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets.iter().skip(1) {
        if *offset == 0 {
            out.extend_from_slice(b"0000000000 65535 f \n");
        } else {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
    }
    out.extend_from_slice(b"trailer\n<<\n");
    out.extend_from_slice(format!("/Size {}\n", size).as_bytes());
    out.extend_from_slice(format!("/Root {} 0 R\n", trailer_info.root).as_bytes());
    if let Some(info) = trailer_info.info {
        out.extend_from_slice(format!("/Info {info} 0 R\n").as_bytes());
    }
    if let Some(encryption) = &encryption {
        out.extend_from_slice(format!("/Encrypt {} 0 R\n", encryption.object_id).as_bytes());
    }
    if encryption.is_some() || document.pdf_a {
        let id = hex_string(&file_id);
        out.extend_from_slice(format!("/ID [<{id}><{id}>]\n").as_bytes());
    }
    out.extend_from_slice(b">>\nstartxref\n");
    out.extend_from_slice(format!("{xref_offset}\n%%EOF\n").as_bytes());
    bytes = out;
    bytes
}

fn parse_pdf_parts(bytes: &[u8]) -> Option<(Vec<u8>, Vec<PdfObject>, Vec<u8>)> {
    let mut objects = Vec::new();
    let mut pos = 0usize;
    let mut prefix_end = 0usize;
    while let Some(rel) = find_subslice(&bytes[pos..], b" obj") {
        let marker = pos + rel;
        let line_start = bytes[..marker]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let header = String::from_utf8_lossy(&bytes[line_start..marker]);
        let mut fields = header.split_whitespace();
        let id = fields.next()?.parse::<u32>().ok()?;
        let generation = fields.next()?.parse::<u32>().ok()?;
        if generation != 0 {
            pos = marker + 4;
            continue;
        }
        let body_start = marker + 4;
        let body_end = object_body_end(bytes, body_start)?;
        let body = bytes[body_start..body_end].to_vec();
        if objects.is_empty() {
            prefix_end = line_start;
        }
        objects.push(PdfObject { id, body });
        pos = body_end + 6;
    }
    if objects.is_empty() {
        return None;
    }
    let trailer_start = pos + find_subslice(&bytes[pos..], b"trailer")?;
    let dict_start = trailer_start + 7;
    let dict_rel = find_subslice(&bytes[dict_start..], b"startxref")?;
    let dict_end = dict_start + dict_rel;
    Some((
        bytes[..prefix_end].to_vec(),
        objects,
        bytes[dict_start..dict_end].to_vec(),
    ))
}

fn parse_trailer(dict: &[u8]) -> Option<TrailerInfo> {
    fn value_after<'a>(dict: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
        let pos = find_subslice(dict, key)? + key.len();
        let rest = &dict[pos..];
        let start = rest.iter().position(|byte| !byte.is_ascii_whitespace())?;
        let end = rest[start..]
            .iter()
            .position(|byte| byte.is_ascii_whitespace() || *byte == b'>' || *byte == b'/')
            .map(|index| start + index)
            .unwrap_or(rest.len());
        Some(&rest[start..end])
    }
    let size = std::str::from_utf8(value_after(dict, b"/Size")?)
        .ok()?
        .parse::<u32>()
        .ok()?;
    fn reference(dict: &[u8], key: &[u8]) -> Option<u32> {
        let value = value_after(dict, key)?;
        let text = std::str::from_utf8(value).ok()?;
        text.split_whitespace().next()?.parse::<u32>().ok()
    }
    Some(TrailerInfo {
        size,
        root: reference(dict, b"/Root")?,
        info: reference(dict, b"/Info"),
    })
}

fn dict_contains_key(objects: &[PdfObject], id: u32, key: &[u8]) -> bool {
    objects
        .iter()
        .find(|object| object.id == id)
        .is_some_and(|object| find_subslice(&object.body, key).is_some())
}

fn insert_dict_entry(objects: &mut [PdfObject], id: u32, entry: &str) {
    if let Some(object) = objects.iter_mut().find(|object| object.id == id)
        && let Some(pos) = object
            .body
            .windows(2)
            .rposition(|window| window == b">>")
            .or_else(|| object.body.iter().rposition(|byte| *byte == b'>'))
    {
        object
            .body
            .splice(pos..pos, entry.as_bytes().iter().copied());
    }
}

fn is_token_boundary(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"()<>[]{}/%".contains(&byte)
}

// First top-level keyword (outside strings and hex strings) at or after `start`:
// its index and its position in `kws`. Names such as /stream are not matched.
pub(super) fn next_top_keyword(
    bytes: &[u8],
    start: usize,
    kws: &[&[u8]],
) -> Option<(usize, usize)> {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => {
                i = skip_literal_string(bytes, i)?;
                continue;
            }
            b'<' if bytes.get(i + 1) == Some(&b'<') => {
                i += 2;
                continue;
            }
            b'<' => {
                i = bytes[i..].iter().position(|byte| *byte == b'>')? + i + 1;
                continue;
            }
            _ => {}
        }
        for (index, kw) in kws.iter().enumerate() {
            let before_ok =
                i == 0 || bytes[i - 1].is_ascii_whitespace() || b">])}<".contains(&bytes[i - 1]);
            if bytes[i..].starts_with(kw)
                && before_ok
                && bytes
                    .get(i + kw.len())
                    .is_none_or(|byte| is_token_boundary(*byte))
            {
                return Some((i, index));
            }
        }
        i += 1;
    }
    None
}

// Index just after the literal string that starts at `start`, honouring escapes and nesting.
fn skip_literal_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

// Data range of the stream whose `stream` keyword is at `keyword`, and the index after its
// `endstream`. The length comes from /Length, so content such as 'endstream' cannot end it.
pub(super) fn stream_layout(
    bytes: &[u8],
    dict_start: usize,
    keyword: usize,
) -> Option<(usize, usize, usize)> {
    let (length_pos, _) = next_top_keyword(&bytes[..keyword], dict_start, &[b"/Length"])?;
    let mut p = length_pos + b"/Length".len();
    while p < keyword && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    let digits_start = p;
    while p < keyword && bytes[p].is_ascii_digit() {
        p += 1;
    }
    let length: usize = std::str::from_utf8(&bytes[digits_start..p])
        .ok()?
        .parse()
        .ok()?;
    let mut data_start = keyword + b"stream".len();
    if bytes.get(data_start) == Some(&b'\r') {
        data_start += 1;
    }
    if bytes.get(data_start) == Some(&b'\n') {
        data_start += 1;
    }
    let data_end = data_start.checked_add(length)?;
    if data_end > bytes.len() {
        return None;
    }
    let mut after = data_end;
    while after < bytes.len() && bytes[after].is_ascii_whitespace() {
        after += 1;
    }
    if !bytes[after..].starts_with(b"endstream") {
        return None;
    }
    Some((data_start, data_end, after + b"endstream".len()))
}

// Index of the `endobj` that closes the object body starting at `start`.
// Stream data is skipped by its /Length, so 'endobj' inside it does not end the object.
fn object_body_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    loop {
        let (keyword, which) = next_top_keyword(bytes, i, &[b"stream", b"endobj"])?;
        if which == 1 {
            return Some(keyword);
        }
        let (_, _, after) = stream_layout(bytes, i, keyword)?;
        i = after;
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_dict_entry_preserves_dictionary_delimiters() {
        let mut objects = vec![PdfObject {
            id: 1,
            body: b"<< /MarkInfo << /Marked true >> >>\n".to_vec(),
        }];
        insert_dict_entry(&mut objects, 1, "/Lang (id)\n");
        assert_eq!(
            objects[0].body,
            b"<< /MarkInfo << /Marked true >> /Lang (id)\n>>\n"
        );
    }

    #[test]
    fn object_body_end_skips_endobj_in_stream_data_and_strings() {
        let object = b"<< /Title (x endobj y) /Length 20 >>\nstream\n(endobj) endobj junk\nendstream\nendobj\n";
        assert_eq!(object_body_end(object, 0), Some(object.len() - 7));
    }

    #[test]
    fn next_top_keyword_ignores_names_and_strings() {
        assert_eq!(
            next_top_keyword(b"/stream (stream) stream", 0, &[b"stream"]),
            Some((17, 0))
        );
    }
}
