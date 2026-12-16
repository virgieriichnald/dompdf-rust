use super::*;

pub(super) fn build_srgb_icc() -> Vec<u8> {
    fn xyz(x: u32, y: u32, z: u32) -> Vec<u8> {
        let mut data = b"XYZ ".to_vec();
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&x.to_be_bytes());
        data.extend_from_slice(&y.to_be_bytes());
        data.extend_from_slice(&z.to_be_bytes());
        data
    }

    fn trc() -> Vec<u8> {
        let mut data = b"para".to_vec();
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&157_286u32.to_be_bytes());
        data
    }

    let description = b"sRGB IEC61966-2.1";
    let mut desc = b"desc".to_vec();
    desc.extend_from_slice(&0u32.to_be_bytes());
    desc.extend_from_slice(&((description.len() + 1) as u32).to_be_bytes());
    desc.extend_from_slice(description);
    desc.push(0);

    let tags = [
        (*b"desc", desc),
        (*b"wtpt", xyz(63_190, 65_536, 54_029)),
        (*b"rXYZ", xyz(28_574, 14_584, 911)),
        (*b"gXYZ", xyz(25_247, 46_988, 6_366)),
        (*b"bXYZ", xyz(9_380, 3_974, 46_810)),
        (*b"rTRC", trc()),
        (*b"gTRC", trc()),
        (*b"bTRC", trc()),
    ];
    let data_start = 128 + 4 + tags.len() * 12;
    let mut entries = Vec::new();
    let mut data = Vec::new();
    for (signature, bytes) in &tags {
        entries.push((
            *signature,
            (data_start + data.len()) as u32,
            bytes.len() as u32,
        ));
        data.extend_from_slice(bytes);
        while data.len() % 4 != 0 {
            data.push(0);
        }
    }

    let mut header = vec![0u8; 128];
    header[8..12].copy_from_slice(&0x0210_0000u32.to_be_bytes());
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"RGB ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");
    header[68..72].copy_from_slice(&63_190u32.to_be_bytes());
    header[72..76].copy_from_slice(&65_536u32.to_be_bytes());
    header[76..80].copy_from_slice(&54_029u32.to_be_bytes());

    let mut output = header;
    output.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    for (signature, offset, size) in entries {
        output.extend_from_slice(&signature);
        output.extend_from_slice(&offset.to_be_bytes());
        output.extend_from_slice(&size.to_be_bytes());
    }
    output.extend_from_slice(&data);
    let profile_size = output.len() as u32;
    output[0..4].copy_from_slice(&profile_size.to_be_bytes());
    output
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub(super) fn build_xmp(document: &Document) -> Vec<u8> {
    let title = xml_escape(document.metadata.title.as_deref().unwrap_or("Document"));
    let author = xml_escape(document.metadata.author.as_deref().unwrap_or(""));
    let subject = xml_escape(document.metadata.subject.as_deref().unwrap_or(""));
    let keywords_part = document
        .metadata
        .keywords
        .as_deref()
        .map(|keywords| format!("<pdf:Keywords>{}</pdf:Keywords>", xml_escape(keywords)))
        .unwrap_or_default();
    let creator = "html2pdf-rs";
    let pdfua_ns = if document.pdf_ua {
        " xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\""
    } else {
        ""
    };
    let pdfua_part = if document.pdf_ua {
        "<pdfuaid:part>1</pdfuaid:part>"
    } else {
        ""
    };
    let pdfaid_part = if document.pdf_a {
        "<pdfaid:part>1</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>"
    } else {
        ""
    };
    format!(
        "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{title}</rdf:li></rdf:Alt></dc:title>\
         <dc:creator><rdf:Seq><rdf:li>{author}</rdf:li></rdf:Seq></dc:creator>\
         <dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{subject}</rdf:li></rdf:Alt></dc:description>\
         </rdf:Description>\
         <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" \
          xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
          xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"{pdfua_ns}>\
           <pdf:Producer>{creator}</pdf:Producer>\
           <xmp:CreatorTool>{creator}</xmp:CreatorTool>\
           {keywords_part}\
           {pdfaid_part}\
           {pdfua_part}\
         </rdf:Description>\
         </rdf:RDF></x:xmpmeta>\
         <?xpacket end=\"w\"?>"
    )
    .into_bytes()
}

pub(super) fn pdf_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}
