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
    println!("  --chroot DIR   Confine local resources to DIR (default: the input file's folder)");
    println!("  --page-text TEXT  Overlay text; supports {{PAGE_NUM}} and {{PAGE_COUNT}}");
    println!(
        "  --page-text-location POS  top-left|top-center|top-right|bottom-left|bottom-center|bottom-right"
    );
    println!("  --encrypt PASSWORD  Encrypt output with AES-128");
    println!("  --aes-128       Use AES-128 encryption with --encrypt (default)");
    println!("  --rc4           Use legacy 40-bit RC4 with --encrypt (weak; dompdf's default)");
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

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// The value after `flag`.
fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> io::Result<String> {
    args.next()
        .ok_or_else(|| invalid(format!("{flag} needs a value")))
}

/// The value after `flag`, parsed as a number.
fn number<T: std::str::FromStr>(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> io::Result<T> {
    let text = value(args, flag)?;
    text.parse()
        .map_err(|_| invalid(format!("{flag} needs a number, got: {text}")))
}

fn parse_args() -> io::Result<(Options, String, String)> {
    let mut options = Options::default();
    let mut positional = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        let args = &mut args;
        options = match arg.as_str() {
            "--help" | "-h" => {
                help();
                std::process::exit(0);
            }
            "--landscape" => options.landscape(),
            "--paper" => {
                let name = value(args, "--paper")?;
                let paper = Options::paper(&name)
                    .ok_or_else(|| invalid(format!("unknown paper: {name}")))?;
                // Only the size changes; options given earlier (and --landscape) stay.
                let landscape = options.width > options.height;
                (options.width, options.height) = (paper.width, paper.height);
                if landscape {
                    options.landscape()
                } else {
                    options
                }
            }
            "--margin" => options.margin(number(args, "--margin")?),
            "--font" => options.font(&value(args, "--font")?),
            "--dpi" => options.dpi(number(args, "--dpi")?),
            "--max-image-bytes" => options.image_byte_limit(number(args, "--max-image-bytes")?),
            "--remote" => options.remote_resources(),
            "--allow-host" => options.allow_remote_host(&value(args, "--allow-host")?),
            "--chroot" => options.chroot(&value(args, "--chroot")?),
            "--page-text" => options.page_text(&value(args, "--page-text")?),
            "--page-text-location" => {
                let text = value(args, "--page-text-location")?;
                let location = html2pdf_rs::PageTextLocation::parse(&text)
                    .ok_or_else(|| invalid(format!("invalid page text location: {text}")))?;
                options.page_text_location(location)
            }
            "--encrypt" => options.encrypt(&value(args, "--encrypt")?),
            "--aes-128" => options.aes(),
            "--rc4" => {
                eprintln!(
                    "warning: --rc4 is weak 40-bit encryption; the default AES-128 is preferred"
                );
                options.rc4()
            }
            "--owner-password" => options.owner_password(&value(args, "--owner-password")?),
            "--pdf-a" => options.pdf_a(),
            "--pdf-ua" => options.pdf_ua(),
            "--title" => options.title(&value(args, "--title")?),
            "--author" => options.author(&value(args, "--author")?),
            "--subject" => options.subject(&value(args, "--subject")?),
            "--keywords" => options.keywords(&value(args, "--keywords")?),
            "--no-javascript" => options.no_javascript(),
            "--media-type" => options.media_type(&value(args, "--media-type")?),
            "--font-dir" => options.font_dir(&value(args, "--font-dir")?),
            "--font-height-ratio" => {
                options.font_height_ratio(number(args, "--font-height-ratio")?)
            }
            "--debug-layout" => options.debug_layout(),
            "--no-font-subsetting" => options.no_font_subsetting(),
            "--encoding" => options.encoding(&value(args, "--encoding")?),
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(invalid(format!("unknown option: {arg}")));
            }
            _ => {
                positional.push(arg);
                options
            }
        };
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
