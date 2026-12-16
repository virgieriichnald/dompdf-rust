use super::postprocess::{next_top_keyword, stream_layout};
use super::*;

pub(super) struct Encryption {
    pub(super) object_id: u32,
    pub(super) file_key: Vec<u8>,
    pub(super) aes: bool,
    pub(super) body: Vec<u8>,
}

pub(super) fn build_encryption(
    user_password: &str,
    owner_password: &str,
    file_id: &[u8; 16],
    object_id: u32,
    aes: bool,
) -> Encryption {
    const PASSWORD_PAD: [u8; 32] = [
        0x28, 0xbf, 0x4e, 0x5e, 0x4e, 0x75, 0x8a, 0x41, 0x64, 0x00, 0x4e, 0x56, 0xff, 0xfa, 0x01,
        0x08, 0x2e, 0x2e, 0x00, 0xb6, 0xd0, 0x68, 0x3e, 0x80, 0x2f, 0x0c, 0xa9, 0xfe, 0x64, 0x53,
        0x69, 0x7a,
    ];
    let padded_user = pad_password(user_password, &PASSWORD_PAD);
    let padded_owner = pad_password(owner_password, &PASSWORD_PAD);
    let (_, file_key, _, body) = if aes {
        let mut owner_digest = md5(&padded_owner);
        for _ in 0..50 {
            owner_digest = md5(&owner_digest);
        }
        let owner_entry = rc4_rounds(&padded_user, &owner_digest[..16]);
        let mut key_input = Vec::new();
        key_input.extend_from_slice(&padded_user);
        key_input.extend_from_slice(&owner_entry);
        key_input.extend_from_slice(&(-1i32).to_le_bytes());
        key_input.extend_from_slice(file_id);
        let mut key_digest = md5(&key_input);
        for _ in 0..50 {
            key_digest = md5(&key_digest[..16]);
        }
        let file_key = key_digest[..16].to_vec();
        let mut digest_input = Vec::new();
        digest_input.extend_from_slice(&PASSWORD_PAD);
        digest_input.extend_from_slice(file_id);
        let mut user_entry = rc4_rounds(&md5(&digest_input), &file_key);
        user_entry.extend_from_slice(&[0u8; 16]);
        let body = format!(
            "<< /Filter /Standard /V 4 /R 4 /Length 128 /P -1 /CF << /StdCF << /CFM /AESV2 /AuthEvent /DocOpen /Length 16 >> >> /StmF /StdCF /StrF /StdCF /EncryptMetadata true /O <{}> /U <{}> >>\n",
            hex_string(&owner_entry),
            hex_string(&user_entry)
        )
        .into_bytes();
        (owner_entry, file_key, user_entry, body)
    } else {
        let owner_digest = md5(&padded_owner);
        let owner_entry = rc4(&padded_user, &owner_digest[..5]);
        let mut key_input = Vec::new();
        key_input.extend_from_slice(&padded_user);
        key_input.extend_from_slice(&owner_entry);
        key_input.extend_from_slice(&(-1i32).to_le_bytes());
        key_input.extend_from_slice(file_id);
        let file_key = md5(&key_input)[..5].to_vec();
        let user_entry = rc4(&PASSWORD_PAD, &file_key);
        let body = format!(
            "<< /Filter /Standard /V 1 /R 2 /Length 40 /P -1 /O <{}> /U <{}> >>\n",
            hex_string(&owner_entry),
            hex_string(&user_entry)
        )
        .into_bytes();
        (owner_entry, file_key, user_entry, body)
    };
    Encryption {
        object_id,
        file_key,
        aes,
        body,
    }
}

fn pad_password(password: &str, pad: &[u8; 32]) -> Vec<u8> {
    let mut bytes = password.as_bytes().to_vec();
    bytes.truncate(32);
    bytes.extend_from_slice(&pad[..32 - bytes.len()]);
    bytes
}

fn rc4_rounds(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut out = rc4(data, key);
    for round in 1..=19u8 {
        let round_key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
        out = rc4(&out, &round_key);
    }
    out
}

fn object_key(file_key: &[u8], id: u32, aes: bool) -> Vec<u8> {
    let mut input = Vec::new();
    input.extend_from_slice(file_key);
    input.extend_from_slice(&id.to_le_bytes()[..3]);
    input.extend_from_slice(&0u16.to_le_bytes());
    if aes {
        input.extend_from_slice(b"sAlT");
    }
    let length = if aes { 16 } else { 10 };
    md5(&input)[..length].to_vec()
}

fn encrypt_bytes(data: &[u8], key: &[u8], aes: bool) -> Vec<u8> {
    if aes {
        aes_cbc_encrypt(data, key)
    } else {
        rc4(data, key)
    }
}

fn aes_cbc_encrypt(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut iv = [0u8; 16];
    rand::rng().fill_bytes(&mut iv);
    aes_cbc_encrypt_with_iv(data, key, &iv)
}

fn aes_cbc_encrypt_with_iv(data: &[u8], key: &[u8], iv: &[u8; 16]) -> Vec<u8> {
    let mut block = data.to_vec();
    let padding = 16 - (block.len() % 16);
    block.extend(std::iter::repeat_n(padding as u8, padding));
    let key: [u8; 16] = key.try_into().expect("AES-128 key");
    let mut cipher = Encryptor::<Aes128>::new((&key).into(), iv.into());
    for chunk in block.as_chunks_mut::<16>().0 {
        cipher.encrypt_block_mut(GenericArray::from_mut_slice(chunk));
    }
    let mut out = iv.to_vec();
    out.extend_from_slice(&block);
    out
}

fn replace_pdf_length(dict: &[u8], length: usize) -> Vec<u8> {
    let Some((pos, _)) = next_top_keyword(dict, 0, &[b"/Length"]) else {
        return dict.to_vec();
    };
    let mut start = pos + b"/Length".len();
    while start < dict.len() && dict[start].is_ascii_whitespace() {
        start += 1;
    }
    let digits_start = start;
    while start < dict.len() && dict[start].is_ascii_digit() {
        start += 1;
    }
    if start == digits_start {
        return dict.to_vec();
    }
    let mut out = dict.to_vec();
    out.splice(
        digits_start..start,
        length.to_string().as_bytes().iter().copied(),
    );
    out
}

pub(super) fn encrypt_object(body: &[u8], file_key: &[u8], id: u32, aes: bool) -> Option<Vec<u8>> {
    let key = object_key(file_key, id, aes);
    let Some((stream_pos, _)) = next_top_keyword(body, 0, &[b"stream"]) else {
        return Some(encrypt_pdf_strings(body, &key, aes));
    };
    let (data_start, data_end, _) = stream_layout(body, 0, stream_pos)?;
    let payload = if aes {
        aes_cbc_encrypt(&body[data_start..data_end], &key)
    } else {
        rc4(&body[data_start..data_end], &key)
    };
    let mut out = replace_pdf_length(
        &encrypt_pdf_strings(&body[..stream_pos], &key, aes),
        payload.len(),
    );
    out.extend_from_slice(&body[stream_pos..data_start]);
    out.extend_from_slice(&payload);
    out.extend_from_slice(&body[data_end..]);
    Some(out)
}

fn encrypt_pdf_strings(body: &[u8], key: &[u8], aes: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        if body[i] == b'(' {
            let (raw, end) = decode_literal_string(body, i);
            out.extend_from_slice(b"<");
            out.extend_from_slice(&hex(&encrypt_bytes(&raw, key, aes)));
            out.extend_from_slice(b">");
            i = end;
        } else if body[i] == b'<' && body.get(i + 1) == Some(&b'<') {
            out.extend_from_slice(b"<<");
            i += 2;
        } else if body[i] == b'<' {
            if let Some(rel) = body[i..].iter().position(|byte| *byte == b'>') {
                let end = i + rel;
                let raw = decode_hex_string(&body[i + 1..end]);
                out.extend_from_slice(b"<");
                out.extend_from_slice(&hex(&encrypt_bytes(&raw, key, aes)));
                out.extend_from_slice(b">");
                i = end + 1;
                continue;
            }
            out.push(body[i]);
            i += 1;
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    out
}

fn decode_literal_string(body: &[u8], start: usize) -> (Vec<u8>, usize) {
    let mut raw = Vec::new();
    let mut depth = 1usize;
    let mut i = start + 1;
    while i < body.len() {
        match body[i] {
            b'\\' => {
                i += 1;
                if i >= body.len() {
                    break;
                }
                match body[i] {
                    b'n' => raw.push(b'\n'),
                    b'r' => raw.push(b'\r'),
                    b't' => raw.push(b'\t'),
                    b'b' => raw.push(0x08),
                    b'f' => raw.push(0x0c),
                    b'\r' => {
                        if body.get(i + 1) == Some(&b'\n') {
                            i += 1;
                        }
                    }
                    b'\n' => {}
                    digit @ b'0'..=b'7' => {
                        let mut value = (digit - b'0') as u32;
                        let mut count = 1;
                        while count < 3 {
                            match body.get(i + 1) {
                                Some(next @ b'0'..=b'7') => {
                                    value = value * 8 + (next - b'0') as u32;
                                    i += 1;
                                    count += 1;
                                }
                                _ => break,
                            }
                        }
                        raw.push(value as u8);
                    }
                    other => raw.push(other),
                }
                i += 1;
            }
            b'(' => {
                depth += 1;
                raw.push(b'(');
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    break;
                }
                raw.push(b')');
            }
            other => {
                raw.push(other);
                i += 1;
            }
        }
    }
    (raw, i)
}

fn decode_hex_string(body: &[u8]) -> Vec<u8> {
    let mut digits = Vec::new();
    for &byte in body {
        let value = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => continue,
        };
        digits.push(value);
    }
    if digits.len() % 2 == 1 {
        digits.push(0);
    }
    digits
        .chunks(2)
        .map(|pair| pair[0] * 16 + pair[1])
        .collect()
}

// An owner password alone also encrypts (with an empty user password); otherwise it would be ignored silently.
pub(super) fn encrypts(document: &Document) -> bool {
    document.user_password.is_some() || document.owner_password.is_some()
}

// Encryption was requested, so the plaintext must never leave: stop instead.
pub(super) fn refuse_plaintext(bytes: Vec<u8>, document: &Document) -> Vec<u8> {
    if encrypts(document) {
        refuse_plaintext_panic();
    }
    bytes
}

pub(super) fn refuse_plaintext_panic() -> ! {
    panic!("html2pdf-rs: encrypted PDF could not be rewritten safely; refusing to emit plaintext")
}

fn hex(bytes: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize]);
        out.push(DIGITS[(byte & 0x0f) as usize]);
    }
    out
}

pub(super) fn hex_string(bytes: &[u8]) -> String {
    String::from_utf8(hex(bytes)).unwrap_or_default()
}

fn rc4(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut state: Vec<u8> = (0..=255).collect();
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + state[i] as usize + key[i % key.len()] as usize) & 0xff;
        state.swap(i, j);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0usize;
    j = 0usize;
    for &byte in data {
        i = (i + 1) & 0xff;
        j = (j + state[i] as usize) & 0xff;
        state.swap(i, j);
        let k = state[(state[i] as usize + state[j] as usize) & 0xff];
        out.push(byte ^ k);
    }
    out
}

pub(super) fn md5(data: &[u8]) -> [u8; 16] {
    let mut message = data.to_vec();
    let bit_length = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_le_bytes());

    let shifts = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let mut a0 = 0x67452301u32;
    let mut b0 = 0xefcdab89u32;
    let mut c0 = 0x98badcfeu32;
    let mut d0 = 0x10325476u32;

    let (chunks, _) = message.as_chunks::<64>();
    for chunk in chunks {
        let mut words = [0u32; 16];
        for (index, word) in words.iter_mut().enumerate() {
            let offset = index * 4;
            *word = u32::from_le_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for (index, shift) in shifts.iter().copied().enumerate() {
            let (f, g) = match index {
                0..=15 => ((b & c) | (!b & d), index),
                16..=31 => ((d & b) | (!d & c), (5 * index + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * index + 5) % 16),
                _ => (c ^ (b | !d), (7 * index) % 16),
            };
            let constant = (((index + 1) as f64).sin().abs() * 4_294_967_296.0).floor() as u32;
            let next = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(constant)
                    .wrapping_add(words[g])
                    .rotate_left(shift),
            );
            a = d;
            d = c;
            c = b;
            b = next;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_known_digest() {
        assert_eq!(hex_string(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn rc4_matches_known_ciphertext() {
        assert_eq!(hex_string(&rc4(b"Plaintext", b"Key")), "bbf316e8d940af0ad3");
    }

    #[test]
    fn encrypt_pdf_strings_round_trip() {
        let key = b"secretkey";
        let encrypted = encrypt_pdf_strings(b"(halo)", key, false);
        let text = String::from_utf8(encrypted).unwrap();
        let body = text.trim_start_matches('<').trim_end_matches('>');
        let mut digits = Vec::new();
        for pair in body.as_bytes().chunks(2) {
            digits.push(u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap());
        }
        assert_eq!(rc4(&digits, key), b"halo");
    }

    #[test]
    fn encrypt_pdf_strings_preserves_dictionary_delimiters() {
        let encrypted = encrypt_pdf_strings(b"<< /Type /Catalog >>", b"secretkey", false);
        assert_eq!(encrypted, b"<< /Type /Catalog >>");
    }

    #[test]
    fn aes_cbc_round_trip() {
        use aes::Aes128;
        use cbc::Decryptor;
        use cbc::cipher::BlockDecryptMut;
        use cbc::cipher::generic_array::GenericArray;

        let key = [0u8; 16];
        let iv = [0u8; 16];
        let encrypted = aes_cbc_encrypt_with_iv(b"halo", &key, &iv);
        assert_eq!(encrypted.len(), 32);

        let mut cipher = Decryptor::<Aes128>::new((&key).into(), (&iv).into());
        let mut block = encrypted[16..].to_vec();
        for chunk in block.as_chunks_mut::<16>().0 {
            cipher.decrypt_block_mut(GenericArray::from_mut_slice(chunk));
        }
        let padding = block[block.len() - 1] as usize;
        assert_eq!(&block[..block.len() - padding], b"halo");
    }

    #[test]
    fn encrypt_object_refuses_a_stream_whose_length_is_wrong() {
        let body = b"<< /Length 99 >>\nstream\nabc\nendstream";
        assert!(encrypt_object(body, b"secretkey", 1, true).is_none());
        assert!(encrypt_object(body, b"secretkey", 1, false).is_none());
    }

    #[test]
    fn encrypt_object_replaces_length_and_keeps_endstream() {
        let body = b"<< /Length 3 >>\nstream\nabc\nendstream";
        let out = encrypt_object(body, b"secretkey", 1, true).unwrap();
        assert!(out.starts_with(b"<< /Length 32 >>\nstream\n"));
        assert!(out.ends_with(b"\nendstream"));
        assert!(!out.windows(3).any(|window| window == b"abc"));
    }
}
