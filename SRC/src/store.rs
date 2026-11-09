// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! The one HTTP request this worker makes: PUT a WAV on the Storage-Portal file
//! store, in-network and in plain HTTP. Written out, so the image carries no
//! HTTP client for one verb.
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// `http://host[:port]` → (host, port).
pub fn parse_origin(origin: &str) -> Result<(String, u16), String> {
    let rest = origin.strip_prefix("http://").ok_or_else(|| format!("{origin} is not an http:// origin"))?;
    let rest = rest.trim_end_matches('/');
    match rest.rsplit_once(':') {
        Some((h, p)) => Ok((h.to_string(), p.parse().map_err(|_| format!("bad port in {origin}"))?)),
        None => Ok((rest.to_string(), 80)),
    }
}

pub fn put(origin: &str, path: &str, body: &[u8], timeout: Duration) -> Result<(), String> {
    let (host, port) = parse_origin(origin)?;
    let address = (host.as_str(), port).to_socket_addrs().map_err(|e| format!("{host}: {e}"))?.next().ok_or_else(|| format!("{host} has no address"))?;
    let mut stream = TcpStream::connect_timeout(&address, timeout).map_err(|e| format!("{host}:{port}: {e}"))?;
    stream.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    let head = format!("PUT {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())?;
    let mut reply = [0u8; 64];
    let n = stream.read(&mut reply).map_err(|e| e.to_string())?;
    status_ok(&reply[..n])
}

/// `HTTP/1.1 201 Created` is fine; anything else is the store's refusal.
pub fn status_ok(reply: &[u8]) -> Result<(), String> {
    let line = String::from_utf8_lossy(reply);
    let line = line.lines().next().unwrap_or("");
    match line.split_whitespace().nth(1).and_then(|c| c.parse::<u16>().ok()) {
        Some(code) if (200..300).contains(&code) => Ok(()),
        Some(404) => Err("404: `singer` is not on the file store's allow-list (DATABASE.server.SQL nginx.conf); rebuild Storage-Portal".into()),
        Some(code) => Err(format!("the store answered {code}")),
        None => Err(format!("the store's answer is not HTTP: {line:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn origins_read_with_and_without_a_port() {
        assert_eq!(parse_origin("http://Storage-Portal").unwrap(), ("Storage-Portal".to_string(), 80));
        assert_eq!(parse_origin("http://x:8080/").unwrap(), ("x".to_string(), 8080));
        assert!(parse_origin("https://x").is_err());
        assert!(parse_origin("http://x:y").is_err());
    }

    #[test]
    fn the_status_line_decides() {
        assert!(status_ok(b"HTTP/1.1 201 Created\r\n\r\n").is_ok());
        assert!(status_ok(b"HTTP/1.1 204 No Content\r\n").is_ok());
        assert!(status_ok(b"HTTP/1.1 404 Not Found\r\n").unwrap_err().contains("allow-list"));
        assert!(status_ok(b"HTTP/1.1 409 Conflict\r\n").is_err());
        assert!(status_ok(b"garbage").is_err());
        assert!(status_ok(b"").is_err());
    }

    #[test]
    fn a_put_sends_the_whole_body_and_reads_the_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !got.ends_with(b"BODY") {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
            }
            s.write_all(b"HTTP/1.1 201 Created\r\n\r\n").unwrap();
            String::from_utf8(got).unwrap()
        });
        put(&format!("http://127.0.0.1:{port}"), "/api/files/singer/a.wav", b"BODY", Duration::from_secs(5)).unwrap();
        let sent = server.join().unwrap();
        assert!(sent.starts_with("PUT /api/files/singer/a.wav HTTP/1.1\r\n"));
        assert!(sent.contains("Content-Length: 4\r\n"));
    }

    #[test]
    fn nobody_home_is_an_error_not_a_hang() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(put(&format!("http://127.0.0.1:{port}"), "/x", b"", Duration::from_secs(2)).is_err());
    }
}
