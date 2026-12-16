# html2pdf-rs

**html2pdf-rs** is a fork of [dompdf](https://github.com/dompdf/dompdf), the HTML-to-PDF converter written in PHP, and its result is a port of that code to Rust. It reads HTML and CSS, lays the content out into pages, and writes a PDF file, with no external PDF library and no browser engine.

The goal is feature and output parity with dompdf, so that documents rendered by dompdf can be reproduced in Rust.

> This is a community fork, not an official dompdf release. For the reference behaviour, see the original dompdf project and its documentation.

## Features

- **HTML and CSS** parsing (via `scraper`) with a cascade, selectors, `@media` and `@page` rules
- **Layout** for block and inline flow, lists and counters, tables (including spans and collapsed/separate borders), floats, and page breaks
- **Text** with embedded TrueType/OpenType fonts (including WOFF and WOFF2), font subsetting, bidirectional text (`unicode-bidi`), and standard PDF base-14 fonts (Helvetica, Times, Courier, Symbol, ZapfDingbats)
- **Images** in PNG, JPEG, GIF, BMP and WebP, plus SVG (via `resvg`)
- **Backgrounds, borders and transforms**
- **Page features**: page-number overlays (`{PAGE_NUM}`, `{PAGE_COUNT}`), paper sizes, landscape mode, and margins
- **Security**: encryption with AES-128 or legacy RC4, PDF/A-1b and PDF/UA-1 output options, and PDF metadata overrides
- **Resource policy**: local files are confined to a chroot directory; remote URLs are blocked unless explicitly allowed, with an optional host allowlist

## Requirements

- Rust toolchain with edition 2024 support (stable Rust)

## Build

```sh
cargo build --release
```

The binary is written to `target/release/html2pdf-rs`.

## Usage

### Command line

```sh
html2pdf-rs input.html output.pdf
cat input.html | html2pdf-rs - output.pdf
html2pdf-rs --paper letter --landscape --margin 36 input.html output.pdf
```

Run `html2pdf-rs --help` for the full option list. Main options:

| Option | Purpose |
| --- | --- |
| `--paper NAME` | Paper size: `a4`, `letter`, `legal`, `b5`, ... (default `a4`) |
| `--landscape` | Swap width and height |
| `--margin PT` | Page margin in points (default `54`) |
| `--font NAME` | Default font family (default `Helvetica`) |
| `--font-dir DIR` | Load every `.ttf`/`.otf`/`.woff`/`.woff2` in `DIR` |
| `--page-text TEXT` | Overlay text; supports `{PAGE_NUM}` and `{PAGE_COUNT}` |
| `--page-text-location POS` | `top-left` ... `bottom-right` |
| `--remote` | Allow remote CSS, fonts and images |
| `--allow-host HOST` | Restrict remote URLs to a host (repeatable) |
| `--chroot DIR` | Confine local resources to `DIR` (default: input file's folder) |
| `--encrypt PASSWORD` | Encrypt output (AES-128 by default; `--rc4` for legacy) |
| `--owner-password PASSWORD` | Separate owner password |
| `--pdf-a` / `--pdf-ua` | PDF/A-1b and PDF/UA-1 output |
| `--title`, `--author`, `--subject`, `--keywords` | PDF metadata |
| `--encoding NAME` | Input encoding: `UTF-8`, `ASCII`, `Windows-1252` |
| `--media-type NAME` | CSS media type for `@media` (default `print`) |
| `--debug-layout` | Draw red boxes around each laid-out line |

### Library

```rust
use std::path::Path;
use html2pdf_rs::{render_html, render_html_with_options, Options};

// Simple
let pdf: Vec<u8> = render_html("<h1>Hello</h1>");

// With options
let mut options = Options::default();
options.margin = 36.0;
let pdf = render_html_with_options("<p>Hi</p>", Path::new("."), &options);
```

Other entry points: `render_html_with_base`, `render_html_bytes_with_options` (takes raw bytes and decodes them with `options.encoding`).

## Project layout

```
src/
  lib.rs          public API (render_html*, options, resource helpers)
  main.rs         command-line front end
  options.rs      Options and PageTextLocation
  resources.rs    local/remote resource loading and the resource policy
  encoding.rs     input decoding (UTF-8, ASCII, Windows-1252)
  css/            CSS parsing, selectors, cascade, value types
  layout/         document building, tables, fonts, SVG, forms, WOFF/WOFF2
  pdf/            PDF object writing, fonts, encryption, outlines, metadata
tests/            integration tests, grouped by area (layout, text, images, encryption, ...)
assets/           bundled fonts (base-14 AFM and DejaVu) and default CSS/broken-image resources
```

## Testing

```sh
cargo test --locked
```

CI runs the same command on Ubuntu (`.github/workflows/ci.yml`).

## Differences from dompdf

- Forked from dompdf, then ported to Rust; there is no PHP runtime and no PHP extension dependency.
- The PDF writer is `pdf-writer`, not dompdf's bundled R&OS PDF class.
- Parity is the goal of this port, not a guarantee. Check the tests in `tests/` for the behaviour that is covered.

## License

This project is a fork of dompdf and is distributed under the same license as dompdf: the GNU Lesser General Public License (see `../LICENSE.LGPL`). Original dompdf authors are listed in `../AUTHORS.md`.

## Acknowledgements

- [dompdf](https://github.com/dompdf/dompdf), the project this port follows
