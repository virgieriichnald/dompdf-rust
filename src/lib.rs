use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;

use crate::css::paper_size;

pub mod css;
pub mod layout;
pub mod pdf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTextLocation {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl PageTextLocation {
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "topleft" => Some(Self::TopLeft),
            "topcenter" => Some(Self::TopCenter),
            "topright" => Some(Self::TopRight),
            "bottomleft" => Some(Self::BottomLeft),
            "bottomcenter" => Some(Self::BottomCenter),
            "bottomright" => Some(Self::BottomRight),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResourcePolicy {
    pub remote_enabled: bool,
    pub allowed_remote_hosts: Vec<String>,
    pub chroot: Option<PathBuf>,
}

impl ResourcePolicy {
    pub fn remote_enabled(mut self) -> Self {
        self.remote_enabled = true;
        self
    }

    pub fn allow_remote_host(mut self, host: &str) -> Self {
        let host = host.trim().to_ascii_lowercase();
        if !host.is_empty() && !self.allowed_remote_hosts.contains(&host) {
            self.allowed_remote_hosts.push(host);
        }
        self
    }

    pub fn chroot(mut self, path: &str) -> Self {
        if !path.trim().is_empty() {
            self.chroot = Some(PathBuf::from(path));
        }
        self
    }

    fn allows_remote_url(&self, src: &str) -> bool {
        // WHATWG parsing (used by ureq) treats '\' like '/', so a backslash can move the host.
        if !self.remote_enabled || src.contains('\\') {
            return false;
        }
        if self.allowed_remote_hosts.is_empty() {
            return true;
        }

        let Some(host) = remote_host(src) else {
            return false;
        };
        self.allowed_remote_hosts
            .iter()
            .any(|allowed| host == allowed.as_str() || host.ends_with(&format!(".{allowed}")))
    }
}

fn is_remote(src: &str) -> bool {
    src.starts_with("http://") || src.starts_with("https://")
}

fn remote_host(src: &str) -> Option<String> {
    let rest = src.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    if authority.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// True for UNC, device and drive-prefixed paths. Opening them can contact an SMB server on Windows.
pub(crate) fn is_prefixed_path(src: &str) -> bool {
    let bytes = src.as_bytes();
    let is_sep = |b: u8| b == b'/' || b == b'\\';
    (bytes.len() >= 2 && is_sep(bytes[0]) && is_sep(bytes[1]))
        || bytes.get(1) == Some(&b':')
        || Path::new(src)
            .components()
            .any(|c| matches!(c, std::path::Component::Prefix(_)))
        || is_windows_device_name(src)
}

/// Windows device names (CON, NUL, COM1...) block or hang when read, even with an extension.
/// Blocked on every platform, so a file named `nul.png` cannot be loaded anywhere.
fn is_windows_device_name(src: &str) -> bool {
    let trimmed = src.trim_end_matches(['/', '\\', '.', ' ']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    // "CON:stream" names the device too, and superscript digits map to them on Windows.
    let stem = name.split(['.', ':']).next().unwrap_or(name);
    let stem = stem.trim_end_matches([' ', '.']).to_ascii_uppercase();
    let stem = stem
        .chars()
        .map(|c| match c {
            '¹' => '1',
            '²' => '2',
            '³' => '3',
            other => other,
        })
        .collect::<String>();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

pub fn read_bytes(src: &str, base: &Path, policy: &ResourcePolicy) -> Option<Vec<u8>> {
    if let Some(position) = src.find(";base64,") {
        return base64::engine::general_purpose::STANDARD
            .decode(&src[position + ";base64,".len()..])
            .ok();
    }

    if is_remote(src) {
        return fetch_remote(src, policy);
    }

    if is_prefixed_path(src) {
        return None;
    }
    let path = base.join(src);
    if let Some(root) = &policy.chroot {
        let root = std::fs::canonicalize(root).ok()?;
        let path = std::fs::canonicalize(&path).ok()?;
        if !path.starts_with(root) {
            return None;
        }
    }
    std::fs::read(path).ok()
}

/// Largest remote resource that is downloaded; bigger ones are dropped.
const MAX_REMOTE_BYTES: u64 = 64 << 20;

fn fetch_remote(src: &str, policy: &ResourcePolicy) -> Option<Vec<u8>> {
    // Redirects are followed by hand so every hop passes the host allowlist.
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let mut url = src.to_string();
    for _ in 0..=5 {
        if !policy.allows_remote_url(&url) {
            return None;
        }
        let response = agent.get(&url).call().ok()?;
        if (300..400).contains(&response.status()) {
            url = resolve_url(&url, response.header("location")?)?;
            continue;
        }
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MAX_REMOTE_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        return (bytes.len() as u64 <= MAX_REMOTE_BYTES).then_some(bytes);
    }
    None
}

/// Resolves a redirect `location` against the URL that returned it.
fn resolve_url(current: &str, location: &str) -> Option<String> {
    if location.contains('\\') {
        return None;
    }
    if is_remote(location) {
        return Some(location.to_string());
    }
    let (scheme, rest) = current.split_once("://")?;
    if let Some(target) = location.strip_prefix("//") {
        return Some(format!("{scheme}://{target}"));
    }
    if location.starts_with('/') {
        let authority = rest.split(['/', '?', '#']).next()?;
        return Some(format!("{scheme}://{authority}{location}"));
    }
    let path = rest.split(['?', '#']).next()?;
    Some(match path.rfind('/') {
        Some(slash) => format!("{scheme}://{}{location}", &path[..=slash]),
        None => format!("{scheme}://{path}/{location}"),
    })
}

pub fn read_text(src: &str, base: &Path, policy: &ResourcePolicy) -> Option<String> {
    String::from_utf8(read_bytes(src, base, policy)?).ok()
}

pub fn resource_base(src: &str, base: &Path) -> PathBuf {
    if src.starts_with("data:") || is_remote(src) {
        return base.to_path_buf();
    }
    base.join(src)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| base.to_path_buf())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub default_font: String,
    pub dpi: f32,
    pub image_byte_limit: Option<usize>,
    pub resource: ResourcePolicy,
    pub page_text: Option<String>,
    pub page_text_location: PageTextLocation,
    pub user_password: Option<String>,
    pub owner_password: Option<String>,
    pub aes_encrypt: bool,
    pub pdf_a: bool,
    pub pdf_ua: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub no_javascript: bool,
    pub encoding: String,
    pub media_type: String,
    pub font_dir: Option<String>,
    pub font_height_ratio: f32,
    pub debug_layout: bool,
    pub font_subsetting: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width: 595.28,
            height: 841.89,
            margin: 54.0,
            default_font: "Helvetica".to_string(),
            dpi: crate::css::DEFAULT_DPI,
            image_byte_limit: None,
            resource: ResourcePolicy::default(),
            page_text: None,
            page_text_location: PageTextLocation::BottomCenter,
            user_password: None,
            owner_password: None,
            aes_encrypt: true,
            pdf_a: false,
            pdf_ua: false,
            title: None,
            author: None,
            subject: None,
            keywords: None,
            no_javascript: false,
            encoding: "UTF-8".to_string(),
            media_type: "print".to_string(),
            font_dir: None,
            font_height_ratio: 1.1,
            debug_layout: false,
            font_subsetting: true,
        }
    }
}

impl Options {
    pub fn paper(name: &str) -> Option<Self> {
        let (width, height) = paper_size(name)?;
        Some(Self {
            width,
            height,
            ..Self::default()
        })
    }

    pub fn landscape(mut self) -> Self {
        std::mem::swap(&mut self.width, &mut self.height);
        self
    }

    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin.max(0.0);
        self
    }

    pub fn font(mut self, family: &str) -> Self {
        if !family.trim().is_empty() {
            self.default_font = family.trim().to_string();
        }
        self
    }

    pub fn dpi(mut self, dpi: f32) -> Self {
        self.dpi = dpi.max(1.0);
        self
    }

    pub fn image_byte_limit(mut self, limit: usize) -> Self {
        self.image_byte_limit = Some(limit);
        self
    }

    pub fn remote_resources(mut self) -> Self {
        self.resource = self.resource.remote_enabled();
        self
    }

    pub fn allow_remote_host(mut self, host: &str) -> Self {
        self.resource = self.resource.allow_remote_host(host);
        self
    }

    /// Confines local files to `path`. Without it, rendering confines them to the document's folder.
    pub fn chroot(mut self, path: &str) -> Self {
        self.resource = self.resource.chroot(path);
        self
    }

    pub fn page_text(mut self, text: &str) -> Self {
        self.page_text = Some(text.to_string());
        self
    }

    pub fn page_text_location(mut self, location: PageTextLocation) -> Self {
        self.page_text_location = location;
        self
    }

    pub fn encrypt(mut self, user_password: &str) -> Self {
        self.user_password = Some(user_password.to_string());
        self
    }

    pub fn encrypt_aes(mut self, user_password: &str) -> Self {
        self.user_password = Some(user_password.to_string());
        self.aes_encrypt = true;
        self
    }

    pub fn owner_password(mut self, owner_password: &str) -> Self {
        self.owner_password = Some(owner_password.to_string());
        self
    }

    /// AES-128 encryption; the default.
    pub fn aes(mut self) -> Self {
        self.aes_encrypt = true;
        self
    }

    /// Legacy 40-bit RC4 encryption (dompdf's default). It can be brute-forced; prefer AES.
    pub fn rc4(mut self) -> Self {
        self.aes_encrypt = false;
        self
    }

    pub fn pdf_a(mut self) -> Self {
        self.pdf_a = true;
        self
    }

    pub fn pdf_ua(mut self) -> Self {
        self.pdf_ua = true;
        self
    }

    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_string());
        self
    }

    pub fn author(mut self, author: &str) -> Self {
        self.author = Some(author.to_string());
        self
    }

    pub fn subject(mut self, subject: &str) -> Self {
        self.subject = Some(subject.to_string());
        self
    }

    pub fn keywords(mut self, keywords: &str) -> Self {
        self.keywords = Some(keywords.to_string());
        self
    }

    pub fn no_javascript(mut self) -> Self {
        self.no_javascript = true;
        self
    }

    pub fn encoding(mut self, encoding: &str) -> Self {
        if !encoding.trim().is_empty() {
            self.encoding = encoding.trim().to_string();
        }
        self
    }

    /// Media type used for `@media` rules and `@import` conditions. The default is
    /// `print`; dompdf defaults to `screen` instead.
    pub fn media_type(mut self, media_type: &str) -> Self {
        if !media_type.trim().is_empty() {
            self.media_type = media_type.trim().to_ascii_lowercase();
        }
        self
    }

    /// Directory of TrueType/OpenType/WOFF fonts registered by their family name.
    pub fn font_dir(mut self, dir: &str) -> Self {
        if !dir.trim().is_empty() {
            self.font_dir = Some(dir.trim().to_string());
        }
        self
    }

    /// Multiplier for the normal line height. dompdf defaults to 1.1; this crate
    /// keeps dompdf's 1.1 unless set.
    pub fn font_height_ratio(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.font_height_ratio = ratio;
        }
        self
    }

    /// Outlines lines and their boxes in red over the rendered content.
    pub fn debug_layout(mut self) -> Self {
        self.debug_layout = true;
        self
    }

    /// Embeds only the glyphs that are used (the default). Use this to embed whole fonts.
    pub fn no_font_subsetting(mut self) -> Self {
        self.font_subsetting = false;
        self
    }
}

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

pub(crate) const CP1252_HIGH: [char; 32] = [
    '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{0192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02c6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{fffd}', '\u{017d}', '\u{fffd}',
    '\u{fffd}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02dc}', '\u{2122}', '\u{0161}', '\u{203a}', '\u{0153}', '\u{fffd}', '\u{017e}', '\u{0178}',
];

pub fn decode_html_bytes(bytes: &[u8], encoding: &str) -> String {
    match encoding
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '_'], "")
        .as_str()
    {
        "ascii" | "usascii" => bytes
            .iter()
            .map(|&byte| {
                if byte < 0x80 {
                    byte as char
                } else {
                    '\u{fffd}'
                }
            })
            .collect(),
        "windows1252" | "cp1252" | "iso88591" | "latin1" => bytes
            .iter()
            .map(|&byte| {
                if byte < 0x80 {
                    byte as char
                } else if byte < 0xa0 {
                    CP1252_HIGH[(byte - 0x80) as usize]
                } else {
                    char::from_u32(byte as u32).unwrap_or('\u{fffd}')
                }
            })
            .collect(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

pub fn render_html_bytes_with_options(bytes: &[u8], base: &Path, options: &Options) -> Vec<u8> {
    let html = decode_html_bytes(bytes, &options.encoding);
    render_html_with_options(&html, base, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_host_ignores_user_info_port_and_path() {
        assert_eq!(remote_host("https://CDN.ok.com/a.png").as_deref(), Some("cdn.ok.com"));
        assert_eq!(remote_host("http://evil.com@cdn.ok.com:8080/x").as_deref(), Some("cdn.ok.com"));
        assert_eq!(remote_host("https://cdn.ok.com?x=@evil.com").as_deref(), Some("cdn.ok.com"));
        assert_eq!(remote_host("https:///nohost"), None);
        assert_eq!(remote_host("http://internal.host\\@allowed.example/x").as_deref(), Some("internal.host"));
    }

    #[test]
    fn backslash_urls_are_never_allowed() {
        let policy = ResourcePolicy::default().remote_enabled().allow_remote_host("allowed.example");
        assert!(policy.allows_remote_url("https://allowed.example/x"));
        assert!(!policy.allows_remote_url("http://internal.host\\@allowed.example/x"));
        assert!(!policy.allows_remote_url("https://allowed.example/x\\..\\y"));
        assert!(resolve_url("https://allowed.example/a", "https://other.example\\@allowed.example/").is_none());
    }

    #[test]
    fn unc_and_drive_sources_are_detected_as_prefixed() {
        assert!(is_prefixed_path(r"\\attacker\share\a.png"));
        assert!(is_prefixed_path("//attacker/share/a.png"));
        assert!(is_prefixed_path("C:/Windows/win.ini"));
        assert!(is_prefixed_path("CON"));
        assert!(is_prefixed_path("dir/nul.png"));
        assert!(is_prefixed_path("com1.txt"));
        assert!(is_prefixed_path(r"\/attacker\share\a.png"));
        assert!(is_prefixed_path("nul/"));
        assert!(is_prefixed_path("NUL."));
        assert!(is_prefixed_path("CON .txt"));
        assert!(is_prefixed_path("CON:stream.png"));
        assert!(is_prefixed_path("COM¹.png"));
        assert!(!is_prefixed_path("/img/a.png"));
        assert!(!is_prefixed_path("console.png"));
        assert!(!is_prefixed_path("img/a.png"));
        assert!(!is_prefixed_path("/img/a.png"));
    }

    #[test]
    fn allowlist_matches_host_and_subdomains_only() {
        let policy = ResourcePolicy::default().remote_enabled().allow_remote_host("ok.com");
        assert!(policy.allows_remote_url("https://ok.com/a"));
        assert!(policy.allows_remote_url("https://cdn.ok.com/a"));
        assert!(!policy.allows_remote_url("https://notok.com/a"));
        assert!(!policy.allows_remote_url("https://ok.com.evil.com/a"));
        assert!(!policy.allows_remote_url("https://ok.com@evil.com/a"));
        assert!(!ResourcePolicy::default().allows_remote_url("https://ok.com/a"));
    }

    #[test]
    fn redirect_locations_resolve_against_the_current_url() {
        let current = "https://ok.com/img/a.png?x=1/2";
        assert_eq!(resolve_url(current, "https://other.com/b").as_deref(), Some("https://other.com/b"));
        assert_eq!(resolve_url(current, "//other.com/b").as_deref(), Some("https://other.com/b"));
        assert_eq!(resolve_url(current, "/b.png").as_deref(), Some("https://ok.com/b.png"));
        assert_eq!(resolve_url(current, "b.png").as_deref(), Some("https://ok.com/img/b.png"));
        assert_eq!(resolve_url("https://ok.com", "b.png").as_deref(), Some("https://ok.com/b.png"));
    }

    #[test]
    fn redirects_are_followed_only_inside_the_allowlist() {
        use std::io::Write;
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for _ in 0..4 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0u8; 1024];
                let read = std::io::Read::read(&mut stream, &mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let response = if request.starts_with("GET /ok ") {
                    "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_string()
                } else if request.starts_with("GET /inside ") {
                    "HTTP/1.1 302 Found\r\nLocation: /ok\r\nContent-Length: 0\r\n\r\n".to_string()
                } else {
                    format!(
                        "HTTP/1.1 302 Found\r\nLocation: http://localhost:{port}/ok\r\nContent-Length: 0\r\n\r\n"
                    )
                };
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        let policy = ResourcePolicy::default().remote_enabled().allow_remote_host("127.0.0.1");
        let fetch = |path: &str| read_bytes(&format!("http://127.0.0.1:{port}{path}"), Path::new("."), &policy);

        let direct = fetch("/ok");
        let inside = fetch("/inside");
        let outside = fetch("/outside");
        // The refused hop never connects, so wake the server for its last accept.
        let _ = std::net::TcpStream::connect(("127.0.0.1", port));
        server.join().unwrap();

        assert_eq!(direct.as_deref(), Some(b"hello".as_slice()));
        assert_eq!(inside.as_deref(), Some(b"hello".as_slice()));
        assert!(outside.is_none());
    }
}
