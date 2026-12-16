mod common;

#[test]
fn writes_pdf_metadata() {
    let pdf = html2pdf_rs::render_html(
        "<title>Judul Dokumen</title>\
         <meta name=\"author\" content=\"Budi\">\
         <meta name=\"description\" content=\"Ringkasan\">\
         <p>Isi</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Title (Judul Dokumen)"));
    assert!(raw.contains("/Author (Budi)"));
    assert!(raw.contains("/Subject (Ringkasan)"));
}

#[test]
fn options_override_pdf_metadata() {
    use std::path::Path;

    let options = html2pdf_rs::Options::default()
        .title("Judul Opsi")
        .author("Penulis Opsi")
        .subject("Subjek Opsi")
        .keywords("satu, dua");
    let pdf = html2pdf_rs::render_html_with_options(
        "<title>Judul HTML</title><meta name=\"author\" content=\"Penulis HTML\"><p>Isi</p>",
        Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Title (Judul Opsi)"));
    assert!(raw.contains("/Author (Penulis Opsi)"));
    assert!(raw.contains("/Subject (Subjek Opsi)"));
    assert!(raw.contains("/Keywords (satu, dua)"));
}

#[test]
fn no_javascript_option_omits_scripts() {
    use std::path::Path;

    let options = html2pdf_rs::Options::default().no_javascript();
    let pdf = html2pdf_rs::render_html_with_options(
        "<script>document.title='X'</script><script>app.alert('Y')</script><p>Isi</p>",
        Path::new("."),
        &options,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(!raw.contains("/JavaScript"));
    assert!(!raw.contains("/Names"));
}

#[test]
fn applies_page_options() {
    use html2pdf_rs::Options;
    use std::path::Path;

    let options = Options::paper("letter").unwrap().landscape().margin(20.0);
    let pdf = html2pdf_rs::render_html_with_options("<p>Halaman</p>", Path::new("."), &options);
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("792 612"));
}

#[test]
fn adds_link_annotation() {
    let pdf = html2pdf_rs::render_html("<a href=\"https://example.com\">Klik</a>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Subtype /Link"));
    assert!(raw.contains("/URI (https://example.com)"));
    assert!(raw.contains("/Annots"));
}

#[test]
fn resolves_extended_paper_sizes_and_dpi() {
    use html2pdf_rs::Options;
    use html2pdf_rs::css::{Length, Unit, paper_size, px_scale};

    assert_eq!(paper_size("B5"), Some((498.90, 708.66)));
    assert_eq!(paper_size("commercial #10 envelope"), Some((684.0, 297.0)));

    let options = Options::paper("b5").unwrap().dpi(192.0);
    assert_eq!((options.width, options.height), (498.90, 708.66));
    assert!((px_scale(192.0) - 0.375).abs() < 0.0001);
    assert_eq!(
        Length {
            value: 192.0,
            unit: Unit::Px
        }
        .resolve_with(12.0, px_scale(192.0)),
        72.0
    );
}

#[test]
fn writes_internal_anchor_destinations() {
    let pdf =
        html2pdf_rs::render_html("<a href=\"#tujuan\">Ke tujuan</a><h2 id=\"tujuan\">Tujuan</h2>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Dests"));
    assert!(raw.contains("/GoTo"));
    assert!(raw.contains("tujuan"));
    assert!(raw.contains("/XYZ"));
}

#[test]
fn overlays_page_text_with_tokens() {
    use html2pdf_rs::{Options, PageTextLocation};
    use std::path::Path;

    let options = Options::default()
        .page_text("Hal {PAGE_NUM}/{PAGE_COUNT}")
        .page_text_location(PageTextLocation::BottomRight);
    let pdf = html2pdf_rs::render_html_with_options("<p>Isi</p>", Path::new("."), &options);
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(Hal 1/1)"));
}

#[test]
fn renders_hierarchical_bookmarks_from_headings() {
    let pdf = html2pdf_rs::render_html(
        "<h1>Bab Satu</h1><p>Isi</p><h2>Bagian A</h2><p>A</p>\
         <h1>Bab Dua</h1><p>B</p>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/Type /Outlines"));
    assert!(raw.contains("/PageMode /UseOutlines"));
    assert!(raw.contains("/Count 3"));
    let object_id = |title: &str| {
        let marker = format!("/Title ({title})");
        let lines = raw.lines().collect::<Vec<_>>();
        let position = lines.iter().position(|line| line.contains(&marker))?;
        lines[..position]
            .iter()
            .rev()
            .find(|line| line.contains(" obj"))?
            .split_whitespace()
            .next()
            .map(str::to_string)
    };
    let first = object_id("Bab Satu").expect("first heading object");
    let nested = object_id("Bagian A").expect("nested heading object");

    assert!(raw.contains(&format!("/Parent {first} 0 R")));
    assert!(nested != first);
}

#[test]
fn omits_outlines_without_headings() {
    let pdf = html2pdf_rs::render_html("<p>Tanpa judul</p>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(!raw.contains("/Type /Outlines"));
    assert!(!raw.contains("/PageMode /UseOutlines"));
}

#[test]
fn writes_tagged_pdf_structure() {
    let pdf = html2pdf_rs::render_html("<html lang='id'><h1>Judul</h1><p>Isi</p></html>");
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/StructTreeRoot"));
    assert!(raw.contains("/MarkInfo"));
    assert!(raw.contains("/Marked true"));
    assert!(raw.contains("/Lang (id)"));
    assert!(raw.contains("/S /H1"));
    assert!(raw.contains("/ParentTree"));
    assert!(raw.contains("/MCID"));
}

#[test]
fn renders_acroform_fields() {
    let pdf = html2pdf_rs::render_html(
        "<form><input name='q' value='Halo'><input type='checkbox' name='ok' checked>\
         <select name='kota'><option>Jakarta</option><option selected>Bandung</option></select>\
         </form>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/AcroForm"));
    assert!(raw.contains("/FT /Tx"));
    assert!(raw.contains("/FT /Btn"));
    assert!(raw.contains("/FT /Ch"));
    assert!(raw.contains("/T (q)"));
    assert!(raw.contains("/T (ok)"));
    assert!(raw.contains("/V (Halo)"));
    assert!(raw.contains("/Opt [(Jakarta) (Bandung)]"));
    assert!(raw.contains("/AP <<"));
    assert!(raw.contains("/Subtype /Form"));
}

#[test]
fn embeds_document_and_inline_javascript() {
    let pdf = html2pdf_rs::render_html(
        "<script>app.alert('halo');</script><button onclick='app.alert(\"klik\")'>Klik</button>",
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("/JavaScript <<"));
    assert!(raw.contains("/S /JavaScript"));
    assert!(raw.contains("app.alert('halo')"));
    assert!(raw.contains("app.alert(\"klik\")"));
}

#[test]
fn cli_paper_keeps_earlier_options() {
    let dir = std::env::temp_dir().join(format!("html2pdf-cli-paper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("in.html");
    let output = dir.join("out.pdf");
    std::fs::write(&input, "<p>x</p>").unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_html2pdf-rs"))
        .args(["--encrypt", "secret", "--landscape", "--paper", "letter"])
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap();
    let raw = String::from_utf8_lossy(&std::fs::read(&output).unwrap()).into_owned();

    assert!(status.success());
    assert!(raw.contains("/Encrypt"));
    assert!(raw.contains("/MediaBox [0 0 792 612]"));
}
