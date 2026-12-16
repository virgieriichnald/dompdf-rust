use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;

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

    pub(crate) fn allows_remote_url(&self, src: &str) -> bool {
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

pub(crate) fn remote_host(src: &str) -> Option<String> {
    let rest = src.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    if authority
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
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
pub(crate) fn resolve_url(current: &str, location: &str) -> Option<String> {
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
