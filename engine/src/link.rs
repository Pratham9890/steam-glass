//! What the theme tells the engine: where menus lie in Steam's window, as they
//! are part of the page, and how the glass shall look. Only this PC can reach it.

use crate::look::Look;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::time::Duration;

pub type Spot = [i32; 5];
/// By the title of their window.
static MENUS: Mutex<Vec<(String, Vec<Spot>)>> = Mutex::new(Vec::new());

/// Left, top, width, height and corner radius, in pixels of the window.
pub fn menus(window: &str) -> Vec<Spot> {
    MENUS.lock().ok().and_then(|m| m.iter().find(|(w, _)| w == window).map(|(_, s)| s.clone())).unwrap_or_default()
}

fn spots(text: &str) -> Option<(String, Vec<Spot>)> {
    let (window, rest) = text.strip_prefix("menus ")?.split_once('\n')?;
    let all: Vec<i32> = rest.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let fine = |s: &[i32]| s[2] > 0 && s[3] > 0 && s[4] >= 0 && s.iter().all(|v| v.abs() < 20_000);
    (all.len() % 5 == 0 && all.len() <= 40 && all.chunks(5).all(fine)).then(|| (window.to_owned(), all.chunks(5).map(|c| [c[0], c[1], c[2], c[3], c[4]]).collect()))
}

/// The words of a request, once it is complete and comes from Steam.
fn body(raw: &[u8]) -> Option<Option<&str>> {
    let text = std::str::from_utf8(raw).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let field = |name: &str| head.lines().find_map(|l| l.split_once(':').filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()));
    if field("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) > body.len() {
        return None;
    }
    Some((field("origin") == Some("https://steamloopback.host")).then_some(body))
}

/// False if another engine is at work already.
pub fn listen() -> bool {
    let bind = || TcpListener::bind(("127.0.0.1", 47811)).ok();
    // One that was just closed may need a moment to let go.
    let Some(l) = bind().or_else(|| {
        std::thread::sleep(Duration::from_millis(400));
        bind()
    }) else { return false };
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
            let (mut raw, mut buf) = (Vec::new(), [0u8; 2048]);
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 || raw.len() > 8192 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
                if let Some(b) = body(&raw) {
                    if let Some(new) = b.and_then(|b| b.strip_prefix("glass ")).and_then(Look::read) {
                        crate::look::set(new);
                    }
                    if let (Some((window, new)), Ok(mut m)) = (b.and_then(spots), MENUS.lock()) {
                        m.retain(|(w, _)| *w != window);
                        if !new.is_empty() && m.len() < 32 {
                            m.push((window, new));
                        }
                    }
                    break;
                }
            }
            let _ = s.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_menus_from_steam_count() {
        assert_eq!(spots("menus A b\n1 2 30 40 5"), Some(("A b".into(), vec![[1, 2, 30, 40, 5]])));
        assert_eq!(spots("menus Steam\n"), Some(("Steam".into(), vec![])));
        assert!(spots("menus S\n1 2 3").is_none() && spots("menus S\n1 2 0 4 5").is_none() && spots("hello").is_none());
        let ask = |origin: &str| format!("POST / HTTP/1.1\r\nOrigin: {origin}\r\nContent-Length: 5\r\n\r\nmenus");
        assert_eq!(body(ask("https://steamloopback.host").as_bytes()), Some(Some("menus")));
        assert_eq!(body(ask("https://example.com").as_bytes()), Some(None));
        assert_eq!(body(b"POST / HTTP/1.1\r\nContent-Length: 5\r\n\r\nme"), None);
    }
}
