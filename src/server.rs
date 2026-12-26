//! A very small HTTP server for one reader: a page of Leonida Tracker in a browser of this computer.
//!
//!   GET /v1/status             200 {"app":"leonida-link","version":"1.0.0"}
//!   GET /v1/save?since=<key>   200 the save, 204 nothing new since that key, 404 no story save, 503 try again
//!
//! A save is: the length of a JSON text (4 bytes, little endian), {"key","files":[{"path","size"}]}, then the files one
//! after the other. They are the game's own files, still encrypted.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::saves::{self, Answer, Bundle};
use crate::{PORT, VERSION};

const SITE: &str = "trackleonida.pages.dev";
const MAX_REQUEST: usize = 16 * 1024;
const MAX_CLIENTS: usize = 8;

pub struct Config {
    /// Folders of the game or of the mod: some launchers keep the saves near them.
    pub near: Vec<PathBuf>,
    /// The saves folder the player wrote in leonida-link.txt.
    pub chosen: Option<PathBuf>,
}

/// Only the tracker may read the save: the published site, its previews, and a copy run on this computer.
fn allowed_origin(origin: &str) -> bool {
    if let Some(host) = origin.strip_prefix("https://") {
        if host == SITE || host.strip_suffix(SITE).is_some_and(|sub| sub.len() > 1 && sub.ends_with('.')) {
            return true;
        }
    }
    origin.strip_prefix("http://").is_some_and(local_host)
}

/// `localhost` or `127.0.0.1`, with a port. A site that points its own name to 127.0.0.1 is refused here.
fn local_host(host: &str) -> bool {
    let (name, port) = host.split_once(':').unwrap_or((host, "80"));
    matches!(name, "localhost" | "127.0.0.1") && !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
}

struct Reply {
    status: &'static str,
    kind: &'static str,
    body: Vec<u8>,
}

impl Reply {
    fn empty(status: &'static str) -> Self {
        Reply { status, kind: "", body: Vec::new() }
    }
}

fn pack(bundle: Bundle) -> Vec<u8> {
    // Paths are SARC<digits>~<hex>/v<N>/<0|1> and the key is hexadecimal: nothing to escape
    let list: Vec<String> = bundle.files.iter().map(|(path, bytes)| format!(r#"{{"path":"{path}","size":{}}}"#, bytes.len())).collect();
    let head = format!(r#"{{"key":"{}","files":[{}]}}"#, bundle.key, list.join(","));
    let mut out = (head.len() as u32).to_le_bytes().to_vec();
    out.extend(head.as_bytes());
    for (_, bytes) in &bundle.files {
        out.extend(bytes);
    }
    out
}

fn route(target: &str, config: &Config) -> Reply {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    match path {
        "/v1/status" => Reply { status: "200 OK", kind: "application/json", body: format!(r#"{{"app":"leonida-link","version":"{VERSION}"}}"#).into_bytes() },
        "/v1/save" => {
            let since = query.split('&').find_map(|p| p.strip_prefix("since=")).unwrap_or("");
            match saves::read(&saves::roots(&config.near, config.chosen.as_deref()), since) {
                Ok(Answer::New(bundle)) => Reply { status: "200 OK", kind: "application/octet-stream", body: pack(bundle) },
                Ok(Answer::Same) => Reply::empty("204 No Content"),
                Ok(Answer::None) => Reply::empty("404 Not Found"),
                Err(_) => Reply::empty("503 Service Unavailable"),
            }
        }
        _ => Reply::empty("404 Not Found"),
    }
}

fn read_request(stream: &mut TcpStream) -> io::Result<String> {
    let mut data = Vec::new();
    let mut part = [0u8; 2048];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut part)?;
        if n == 0 || data.len() + n > MAX_REQUEST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        data.extend(&part[..n]);
    }
    String::from_utf8(data).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn serve(mut stream: TcpStream, config: &Config) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let request = read_request(&mut stream)?;
    let mut lines = request.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let header = |name: &str| {
        request.split("\r\n").skip(1).filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim())
    };
    let origin = header("origin");
    let reply = if !local_host(header("host")) || !allowed_origin(origin) {
        Reply::empty("403 Forbidden")
    } else {
        match method {
            "GET" => route(target, config),
            "OPTIONS" => Reply::empty("204 No Content"),
            _ => Reply::empty("405 Method Not Allowed"),
        }
    };
    let mut head = format!("HTTP/1.1 {}\r\nConnection: close\r\nCache-Control: no-store\r\nVary: Origin\r\nX-Content-Type-Options: nosniff\r\n", reply.status);
    if !reply.status.starts_with("204") {
        head += &format!("Content-Length: {}\r\n", reply.body.len());
    }
    if !reply.kind.is_empty() {
        head += &format!("Content-Type: {}\r\n", reply.kind);
    }
    if allowed_origin(origin) {
        head += &format!("Access-Control-Allow-Origin: {origin}\r\n");
        if method == "OPTIONS" {
            // The second line is asked by Chromium before a public site may reach this computer
            head += "Access-Control-Allow-Methods: GET\r\nAccess-Control-Allow-Private-Network: true\r\nAccess-Control-Max-Age: 600\r\n";
        }
    }
    head += "\r\n";
    stream.write_all(head.as_bytes())?;
    stream.write_all(&reply.body)?;
    stream.flush()
}

struct Seat(Arc<AtomicUsize>);
impl Drop for Seat {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Opens the port, on this computer only. It fails while another copy of the mod has it.
pub fn listen() -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
}

/// Answers until the process ends.
pub fn run(listener: TcpListener, config: Config) {
    let config = Arc::new(config);
    let clients = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let seat = Seat(clients.clone());
        if clients.fetch_add(1, Ordering::AcqRel) >= MAX_CLIENTS {
            continue; // the seat and the connection are dropped
        }
        let config = config.clone();
        // A thread each: browsers open connections ahead and leave them silent
        let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(move || {
            let _seat = seat;
            let _ = serve(stream, &config);
        });
    }
}

/// Waits for the port as long as it takes: the launcher and the game may both load the mod.
pub fn run_when_free(config: Config, mut say: impl FnMut(&str)) {
    let mut told = false;
    loop {
        match listen() {
            Ok(listener) => {
                say(&format!("Leonida Link {VERSION}: ready on 127.0.0.1:{PORT}"));
                return run(listener, config);
            }
            Err(e) => {
                if !told {
                    say(&format!("Leonida Link {VERSION}: port {PORT} is taken, waiting ({e})"));
                    told = true;
                }
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }
}

/// The folder written in leonida-link.txt, when the player made that file: first line that is not empty or a # comment.
pub fn chosen_folder(beside: &std::path::Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(beside.join("leonida-link.txt")).ok()?;
    let line = text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    Some(PathBuf::from(line.trim_matches('"')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        for ok in ["https://trackleonida.pages.dev", "https://abc123.trackleonida.pages.dev", "http://localhost:5190", "http://127.0.0.1:4173"] {
            assert!(allowed_origin(ok), "{ok}");
        }
        for bad in ["", "null", "http://trackleonida.pages.dev", "https://eviltrackleonida.pages.dev", "https://.trackleonida.pages.dev.evil.com",
            "https://trackleonida.pages.dev.evil.com", "http://localhost.evil.com", "http://localhost:80@evil.com", "https://localhost"] {
            assert!(!allowed_origin(bad), "{bad}");
        }
    }

    #[test]
    fn hosts() {
        assert!(local_host("127.0.0.1:47621"));
        assert!(!local_host("evil.com:47621"));
        assert!(!local_host(""));
    }
}
