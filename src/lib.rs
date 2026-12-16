use std::path::Path;

pub mod css;
pub mod layout;
pub mod pdf;

mod encoding;
mod options;
mod resources;
#[cfg(test)]
mod tests;

pub use encoding::decode_html_bytes;
pub(crate) use encoding::CP1252_HIGH;
pub use options::{Options, PageTextLocation};
pub use resources::{ResourcePolicy, read_bytes, read_text, resource_base};
pub(crate) use resources::is_prefixed_path;

pub fn render_html(html: &str) -> Vec<u8> {
    render_html_with_base(html, Path::new("."))
}

pub fn render_html_with_base(html: &str, base: &Path) -> Vec<u8> {
    render_html_with_options(html, base, &Options::default())
}

// # Panics
/// With encryption enabled, panics rather than return plaintext if the encrypted output
/// cannot be built (fail closed).
pub fn render_html_with_options(html: &str, base: &Path, options: &Options) -> Vec<u8> {
    // Layout recurses per nested element; a large stack keeps deep (capped) HTML from overflowing.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(scope, || {
                let document = layout::Document::from_html_with_options(html, base, options);
                pdf::write_pdf(&document)
            })
            .expect("spawn render thread")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

pub fn render_html_bytes_with_options(bytes: &[u8], base: &Path, options: &Options) -> Vec<u8> {
    let html = decode_html_bytes(bytes, &options.encoding);
    render_html_with_options(&html, base, options)
}
