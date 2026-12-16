use std::path::Path;

use crate::resources::{ResourcePolicy, is_prefixed_path, read_bytes, remote_host, resolve_url};

#[test]
fn remote_host_ignores_user_info_port_and_path() {
    assert_eq!(
        remote_host("https://CDN.ok.com/a.png").as_deref(),
        Some("cdn.ok.com")
    );
    assert_eq!(
        remote_host("http://evil.com@cdn.ok.com:8080/x").as_deref(),
        Some("cdn.ok.com")
    );
    assert_eq!(
        remote_host("https://cdn.ok.com?x=@evil.com").as_deref(),
        Some("cdn.ok.com")
    );
    assert_eq!(remote_host("https:///nohost"), None);
    assert_eq!(
        remote_host("http://internal.host\\@allowed.example/x").as_deref(),
        Some("internal.host")
    );
}

#[test]
fn backslash_urls_are_never_allowed() {
    let policy = ResourcePolicy::default()
        .remote_enabled()
        .allow_remote_host("allowed.example");
    assert!(policy.allows_remote_url("https://allowed.example/x"));
    assert!(!policy.allows_remote_url("http://internal.host\\@allowed.example/x"));
    assert!(!policy.allows_remote_url("https://allowed.example/x\\..\\y"));
    assert!(
        resolve_url(
            "https://allowed.example/a",
            "https://other.example\\@allowed.example/"
        )
        .is_none()
    );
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
    let policy = ResourcePolicy::default()
        .remote_enabled()
        .allow_remote_host("ok.com");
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
    assert_eq!(
        resolve_url(current, "https://other.com/b").as_deref(),
        Some("https://other.com/b")
    );
    assert_eq!(
        resolve_url(current, "//other.com/b").as_deref(),
        Some("https://other.com/b")
    );
    assert_eq!(
        resolve_url(current, "/b.png").as_deref(),
        Some("https://ok.com/b.png")
    );
    assert_eq!(
        resolve_url(current, "b.png").as_deref(),
        Some("https://ok.com/img/b.png")
    );
    assert_eq!(
        resolve_url("https://ok.com", "b.png").as_deref(),
        Some("https://ok.com/b.png")
    );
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
    let policy = ResourcePolicy::default()
        .remote_enabled()
        .allow_remote_host("127.0.0.1");
    let fetch = |path: &str| {
        read_bytes(
            &format!("http://127.0.0.1:{port}{path}"),
            Path::new("."),
            &policy,
        )
    };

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
