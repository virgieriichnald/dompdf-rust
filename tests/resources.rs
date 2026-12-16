mod common;

#[test]
fn loads_external_css_and_imports() {
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-css-{}", std::process::id()));
    let css_directory = directory.join("css");
    fs::create_dir_all(&css_directory).unwrap();
    fs::write(
        css_directory.join("main.css"),
        "@import url('import.css'); p { color: green; }",
    )
    .unwrap();
    fs::write(css_directory.join("import.css"), "h1 { color: red; }").unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<link rel=\"stylesheet\" href=\"css/main.css\"><h1>Judul</h1><p>Paragraf</p>",
        &directory,
    );
    let raw = String::from_utf8_lossy(&pdf);
    fs::remove_dir_all(&directory).unwrap();

    assert!(raw.contains("Judul"));
    assert!(raw.contains("Paragraf"));
    assert!(raw.contains("1 0 0 rg"));
    assert!(raw.contains("0 0.5019608 0 rg"));
}

#[test]
fn resolves_base_href_and_image_link() {
    use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-base-{}", std::process::id()));
    let sub = directory.join("sub");
    fs::create_dir_all(&sub).unwrap();

    let mut png = Vec::new();
    let pixels = [0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0];
    PngEncoder::new(&mut png)
        .write_image(&pixels, 2, 2, ExtendedColorType::Rgb8)
        .unwrap();
    fs::write(sub.join("g.png"), &png).unwrap();

    let pdf = html2pdf_rs::render_html_with_base(
        "<base href=\"sub/\"><a href=\"next.html\"><img src=\"g.png\" width=\"30\"></a>",
        &directory,
    );
    let raw = String::from_utf8_lossy(&pdf);
    fs::remove_dir_all(&directory).unwrap();

    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("Im1 Do"));
    assert!(raw.contains("/Subtype /Link"));
    assert!(raw.contains("next.html"));
}

#[test]
fn restricts_local_resources_with_chroot() {
    use html2pdf_rs::{ResourcePolicy, read_bytes};
    use std::fs;

    let directory = std::env::temp_dir().join(format!("html2pdf-rs-chroot-{}", std::process::id()));
    let root = directory.join("root");
    let outside = directory.join("outside");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(root.join("allowed.txt"), "allowed").unwrap();
    fs::write(outside.join("secret.txt"), "secret").unwrap();

    let policy = ResourcePolicy::default().chroot(&root.to_string_lossy());
    let allowed = read_bytes("allowed.txt", &root, &policy);
    let blocked = read_bytes("../outside/secret.txt", &root, &policy);
    fs::remove_dir_all(&directory).unwrap();

    assert_eq!(allowed.as_deref(), Some(b"allowed".as_slice()));
    assert!(blocked.is_none());
}

#[test]
fn self_importing_stylesheet_does_not_loop() {
    let dir = std::env::temp_dir().join(format!("html2pdf-import-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("loop.css"),
        "@import \"loop.css\"; p { color: red }",
    )
    .unwrap();
    let pdf = html2pdf_rs::render_html_with_base(
        "<link rel=\"stylesheet\" href=\"loop.css\"><p>Looped</p>",
        &dir,
    );
    let raw = String::from_utf8_lossy(&pdf);

    assert!(raw.contains("(Looped)"));
    assert!(raw.contains("1 0 0 rg"));
}

#[test]
fn local_files_outside_the_document_folder_need_a_chroot() {
    let directory =
        std::env::temp_dir().join(format!("html2pdf-default-chroot-{}", std::process::id()));
    let document = directory.join("doc");
    std::fs::create_dir_all(&document).unwrap();
    // A 3x2 PNG, told apart from the broken-image placeholder by its width.
    let mut image = Vec::new();
    image::RgbImage::new(3, 2)
        .write_to(
            &mut std::io::Cursor::new(&mut image),
            image::ImageFormat::Png,
        )
        .unwrap();
    std::fs::write(document.join("inside.png"), &image).unwrap();
    std::fs::write(directory.join("outside.png"), &image).unwrap();
    let images = |options: &html2pdf_rs::Options, src: &str| {
        let pdf = html2pdf_rs::render_html_with_options(
            &format!("<img src=\"{src}\">"),
            &document,
            options,
        );
        String::from_utf8_lossy(&pdf).matches("/Width 3").count()
    };
    let default = html2pdf_rs::Options::default();
    let widened = html2pdf_rs::Options::default().chroot(&directory.to_string_lossy());

    let inside = images(&default, "inside.png");
    let outside = images(&default, "../outside.png");
    let outside_widened = images(&widened, "../outside.png");
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((inside, outside, outside_widened), (1, 0, 1));
}
