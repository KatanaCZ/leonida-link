// Shared by the tests: a made-up saves folder, and a client that says what it wants in its headers.
#![allow(dead_code)]
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub const SITE: &str = "https://trackleonida.pages.dev";
pub const SLOT: &str = "SARC0015~f3ad35e1a05a7da0";

pub fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leonida-link-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// One version of a save, `age` seconds old, whose header says `time`.
pub fn write_save(title: &Path, slot: &str, version: u32, time: u32, age: u64) {
    let dir = title.join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a").join(slot).join(format!("v{version}"));
    fs::create_dir_all(&dir).unwrap();
    let mut blob = vec![0u8; 0x200];
    blob[..4].copy_from_slice(b"ASAV");
    blob[0x20..0x24].copy_from_slice(&time.to_le_bytes());
    for (name, bytes) in [("0", blob), ("1", format!("{slot} v{version}").into_bytes()), ("manifest", b"x".to_vec())] {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
    }
}

pub struct Response {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

pub fn ask(method: &str, target: &str, origin: &str, host: &str) -> std::io::Result<Response> {
    let mut stream = TcpStream::connect(("127.0.0.1", leonida_link::PORT))?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    write!(stream, "{method} {target} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\r\n")?;
    let mut data = Vec::new();
    stream.read_to_end(&mut data)?;
    let end = data.windows(4).position(|w| w == b"\r\n\r\n").expect("no headers") + 4;
    let head = String::from_utf8(data[..end].to_vec()).unwrap();
    Ok(Response { status: head[9..12].parse().unwrap(), head, body: data[end..].to_vec() })
}

pub fn post(target: &str, body: &str) -> u16 {
    let mut stream = TcpStream::connect(("127.0.0.1", leonida_link::PORT)).unwrap();
    write!(stream, "POST {target} HTTP/1.1\r\nHost: 127.0.0.1:47621\r\nOrigin: {SITE}\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
    let _ = stream.write_all(body.as_bytes()); // a list that is too long is refused before its end
    let mut data = [0u8; 12];
    stream.read_exact(&mut data).unwrap();
    String::from_utf8_lossy(&data[9..]).parse().unwrap()
}

pub fn get(target: &str) -> Response {
    ask("GET", target, SITE, "127.0.0.1:47621").unwrap()
}

pub fn wait_until_ready() {
    let start = Instant::now();
    while ask("GET", "/v1/status", SITE, "127.0.0.1:47621").is_err() {
        assert!(start.elapsed() < Duration::from_secs(10), "the port never opened");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The JSON text and the files that follow it.
pub fn unpack(body: &[u8]) -> (String, &[u8]) {
    let len = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
    (String::from_utf8(body[4..4 + len].to_vec()).unwrap(), &body[4 + len..])
}

pub fn key(head: &str) -> String {
    head.split(r#""key":""#).nth(1).unwrap()[..16].to_owned()
}
