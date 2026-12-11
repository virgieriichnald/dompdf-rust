use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use html2pdf_rs::Options;

fn help() {
    println!("Usage: html2pdf-rs [options] [input.html|-] [output.pdf]");
    println!();
    println!("Options:");
    println!("  --paper NAME   Named paper size (a4, letter, legal, b5, ...; default: a4)");
    println!("  --landscape    Swap paper width and height");
    println!("  --margin PT    Page margin in points (default: 54)");
    println!("  --font NAME    Default font family (default: Helvetica)");
    println!("  --dpi NUMBER   Pixels per inch for px units (default: 96)");
    println!("  --max-image-bytes N  Ignore images larger than N bytes");
    println!("  --remote       Allow remote CSS/font/image URLs");
    println!("  --allow-host HOST  Restrict remote URLs to this host (repeatable)");
    println!("  --chroot DIR   Confine local resources to DIR");
    println!("  --page-text TEXT  Overlay text; supports {{PAGE_NUM}} and {{PAGE_COUNT}}");
    println!(
        "  --page-text-location POS  top-left|top-center|top-right|bottom-left|bottom-center|bottom-right"
    );
    println!("  --encrypt PASSWORD  Encrypt output with RC4 40-bit standard security");
    println!("  --aes-128       Use AES-128 encryption with --encrypt");
    println!("  --owner-password PASSWORD  Separate owner password");
    println!("  --pdf-a        Add basic PDF/A-1b output intent and XMP metadata");
    println!("  --pdf-ua       Mark output as tagged PDF/UA-1");
    println!("  --title TEXT   Override PDF title metadata");
    println!("  --author TEXT  Override PDF author metadata");
    println!("  --subject TEXT  Override PDF subject metadata");
    println!("  --keywords TEXT  Override PDF keywords metadata");
    println!("  --no-javascript  Omit document and inline JavaScript");
    println!("  --encoding NAME  Input encoding: UTF-8, ASCII, Windows-1252 (default: UTF-8)");
    println!("  --media-type NAME  CSS media type for @media rules (default: print)");
    println!("  --font-dir DIR  Load every .ttf/.otf/.woff/.woff2 file in DIR as a font");
    println!("  --font-height-ratio N  Font height ratio, dompdf fontHeightRatio (default: 1.1)");
    println!("  --debug-layout  Draw red boxes around each laid-out line");
    println!("  --no-font-subsetting  Embed full fonts instead of only the used glyphs");
    println!("  --help         Show this help");
}

fn parse_args() -> io::Result<(Options, String, String)> {
    let mut options = Options::default();
    let mut positional = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                help();
                std::process::exit(0);
            }
            "--landscape" => options = options.landscape(),
            "--paper" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--paper needs a value")
                })?;
                let paper = Options::paper(&value).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("unknown paper: {value}"),
                    )
                })?;
                // Only the size changes; options given earlier (and --landscape) stay.
                let landscape = options.width > options.height;
                (options.width, options.height) = (paper.width, paper.height);
                if landscape {
                    options = options.landscape();
                }
            }
            "--margin" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--margin needs a value")
                })?;
                let margin = value.parse::<f32>().map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("invalid margin: {value}"),
                    )
                })?;
                options = options.margin(margin);
            }
            "--font" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--font needs a value")
                })?;
                options = options.font(&value);
            }
            "--dpi" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--dpi needs a value")
                })?;
                let dpi = value.parse::<f32>().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, format!("invalid dpi: {value}"))
                })?;
                options = options.dpi(dpi);
            }
            "--max-image-bytes" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--max-image-bytes needs a value",
                    )
                })?;
                let limit = value.parse::<usize>().map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("invalid image byte limit: {value}"),
                    )
                })?;
                options = options.image_byte_limit(limit);
            }
            "--remote" => options = options.remote_resources(),
            "--allow-host" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--allow-host needs a value")
                })?;
                options = options.allow_remote_host(&value);
            }
            "--chroot" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--chroot needs a value")
                })?;
                options = options.chroot(&value);
            }
            "--page-text" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--page-text needs a value")
                })?;
                options = options.page_text(&value);
            }
            "--page-text-location" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--page-text-location needs a value",
                    )
                })?;
                let location = html2pdf_rs::PageTextLocation::parse(&value).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("invalid page text location: {value}"),
                    )
                })?;
                options = options.page_text_location(location);
            }
            "--encrypt" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--encrypt needs a value")
                })?;
                options = options.encrypt(&value);
            }
            "--aes-128" => options = options.aes(),
            "--owner-password" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--owner-password needs a value",
                    )
                })?;
                options = options.owner_password(&value);
            }
            "--pdf-a" => options = options.pdf_a(),
            "--pdf-ua" => options = options.pdf_ua(),
            "--title" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--title needs a value")
                })?;
                options = options.title(&value);
            }
            "--author" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--author needs a value")
                })?;
                options = options.author(&value);
            }
            "--subject" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--subject needs a value")
                })?;
                options = options.subject(&value);
            }
            "--keywords" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--keywords needs a value")
                })?;
                options = options.keywords(&value);
            }
            "--no-javascript" => options = options.no_javascript(),
            "--media-type" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--media-type needs a value")
                })?;
                options = options.media_type(&value);
            }
            "--font-dir" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--font-dir needs a value")
                })?;
                options = options.font_dir(&value);
            }
            "--font-height-ratio" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--font-height-ratio needs a value",
                    )
                })?;
                let ratio: f32 = value.parse().map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--font-height-ratio must be a number",
                    )
                })?;
                options = options.font_height_ratio(ratio);
            }
            "--debug-layout" => options = options.debug_layout(),
            "--no-font-subsetting" => options = options.no_font_subsetting(),
            "--encoding" => {
                let value = args.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--encoding needs a value")
                })?;
                options = options.encoding(&value);
            }
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("unknown option: {arg}"),
                ));
            }
            _ => positional.push(arg),
        }
    }

    let input = positional
        .first()
        .cloned()
        .unwrap_or_else(|| "-".to_string());
    let output = positional
        .get(1)
        .cloned()
        .unwrap_or_else(|| "out.pdf".to_string());

    Ok((options, input, output))
}

fn main() -> io::Result<()> {
    let (options, input, output) = parse_args()?;

    let base = if input == "-" {
        PathBuf::from(".")
    } else {
        Path::new(&input)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };

    let bytes = if input == "-" {
        let mut buffer = Vec::new();
        io::stdin().read_to_end(&mut buffer)?;
        buffer
    } else {
        fs::read(&input)?
    };
    let html = html2pdf_rs::decode_html_bytes(&bytes, &options.encoding);

    let pdf = html2pdf_rs::render_html_with_options(&html, &base, &options);
    let mut file = fs::File::create(output)?;
    file.write_all(&pdf)
}
