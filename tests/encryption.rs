mod common;

#[test]
fn encrypts_pdf_with_standard_security() {
    let options = html2pdf_rs::Options::default().encrypt("secret");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>Halaman terenkripsi</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Encrypt "), "missing Encrypt entry");
    assert!(raw.contains("/Filter /Standard"), "missing standard filter");
    assert!(raw.contains("/ID [<"), "missing file ID");
    assert!(raw.contains("startxref"), "missing xref");
}

#[test]
fn encrypts_pdf_with_aes_128() {
    let options = html2pdf_rs::Options::default().encrypt_aes("secret");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>Halaman terenkripsi AES</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/V 4"), "missing AES revision");
    assert!(raw.contains("/R 4"), "missing security revision 4");
    assert!(raw.contains("/AESV2"), "missing AESV2 crypt filter");
    assert!(raw.contains("/Length 128"), "wrong key length");
    assert!(
        raw.contains("/EncryptMetadata true"),
        "missing metadata flag"
    );
}

#[test]
fn writes_pdf_a_output_intent_and_metadata() {
    let options = html2pdf_rs::Options::default().pdf_a();
    let pdf = html2pdf_rs::render_html_with_options(
        "<html lang=\"id\"><head><title>PDF A</title></head><body><p>Halo</p></body></html>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.starts_with("%PDF-1.4"), "wrong PDF version");
    assert!(raw.contains("/GTS_PDFA1"), "missing PDF/A output intent");
    assert!(
        raw.contains("/DestOutputProfile"),
        "missing ICC output profile"
    );
    assert!(raw.contains("/N 3"), "wrong ICC profile color space");
    assert!(
        raw.contains("/OutputIntents ["),
        "missing catalog output intents"
    );
    assert!(raw.contains("/Type /Metadata"), "missing XMP metadata");
    assert!(raw.contains("/Lang (id)"), "missing document language");
    assert_eq!(
        raw.matches("/Lang (id)").count(),
        1,
        "duplicate language entry"
    );
}

#[test]
fn encryption_defaults_to_aes_and_rc4_is_opt_in() {
    let render = |options: html2pdf_rs::Options| {
        let pdf =
            html2pdf_rs::render_html_with_options("<p>x</p>", std::path::Path::new("."), &options);
        String::from_utf8_lossy(&pdf).into_owned()
    };

    assert!(render(html2pdf_rs::Options::default().encrypt("secret")).contains("/CFM /AESV2"));
    assert!(render(html2pdf_rs::Options::default().encrypt("secret").rc4()).contains("/V 1 /R 2"));
}

#[test]
fn encryption_hides_text_when_content_contains_endobj() {
    let options = html2pdf_rs::Options::default()
        .encrypt_aes("secret")
        .title("endobj obj SECRETTITLEONE");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>endobj obj SECRETBODYONE</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Encrypt "), "missing Encrypt entry");
    assert!(
        !raw.contains("SECRETBODYONE"),
        "page text left in plaintext"
    );
    assert!(!raw.contains("SECRETTITLEONE"), "title left in plaintext");
}

#[test]
fn encryption_hides_text_after_endstream_in_page_text() {
    let options = html2pdf_rs::Options::default().encrypt_aes("secret");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>endstream SECRETBODYTWO</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(
        !raw.contains("SECRETBODYTWO"),
        "page text left in plaintext"
    );
}

#[test]
fn encryption_hides_metadata_strings_when_keywords_contain_stream() {
    let options = html2pdf_rs::Options::default()
        .encrypt_aes("secret")
        .title("SECRETTITLE")
        .keywords("stream endstream SECRETKEYWORD");
    let pdf =
        html2pdf_rs::render_html_with_options("<p>Halo</p>", std::path::Path::new("."), &options);
    let raw = String::from_utf8_lossy(&pdf);

    assert!(!raw.contains("SECRETTITLE"), "title left in plaintext");
    assert!(!raw.contains("SECRETKEYWORD"), "keywords left in plaintext");
}

#[test]
fn encryption_rc4_hides_text_when_content_contains_endstream() {
    let options = html2pdf_rs::Options::default()
        .encrypt("secret")
        .rc4()
        .title("endobj obj SECRETTITLETHREE");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>endstream SECRETBODYTHREE</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/V 1 /R 2"), "missing RC4 revision");
    assert!(
        !raw.contains("SECRETBODYTHREE"),
        "page text left in plaintext"
    );
    assert!(!raw.contains("SECRETTITLETHREE"), "title left in plaintext");
}

#[test]
fn pdf_a_output_is_reproducible() {
    let html = "<h1>Heading</h1><p>Teks dengan glyph beragam: ABCabc 0123 ßüé</p><table border=1><tr><td>1</td><td>2</td></tr></table>";
    let options = html2pdf_rs::Options::default().pdf_a();
    let first = html2pdf_rs::render_html_with_options(html, std::path::Path::new("."), &options);
    for _ in 0..3 {
        let again =
            html2pdf_rs::render_html_with_options(html, std::path::Path::new("."), &options);
        assert!(first == again, "PDF/A output changed between runs");
    }
}

#[test]
fn owner_password_alone_still_encrypts() {
    let options = html2pdf_rs::Options::default().owner_password("ownerOnly");
    let pdf = html2pdf_rs::render_html_with_options(
        "<p>SECRETOWNERONLY</p>",
        std::path::Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Encrypt "), "owner password did not encrypt");
    assert!(
        !raw.contains("SECRETOWNERONLY"),
        "page text left in plaintext"
    );
}

#[test]
fn encrypted_names_hide_destinations_and_radio_values() {
    let html = "<p><a id=\"ZQDEST21\">x</a></p><p><a href=\"#ZQDEST21\">go</a></p>\
                <p><input type=\"radio\" name=\"g\" value=\"ZQRAD22\" checked></p>";
    let options = html2pdf_rs::Options::default().encrypt_aes("secret");
    let pdf = html2pdf_rs::render_html_with_options(html, std::path::Path::new("."), &options);
    let raw = String::from_utf8_lossy(&pdf);

    assert!(
        !raw.contains("ZQDEST21"),
        "destination name left in plaintext"
    );
    assert!(!raw.contains("ZQRAD22"), "radio value left in plaintext");
}
