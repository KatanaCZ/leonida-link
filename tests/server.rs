// The program as a player's computer runs it: its own process, a home folder with saves, and requests over the port.
mod common;
use common::*;
use std::fs;
use std::process::{Child, Command, Stdio};

struct Program(Child);
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn answers_the_tracker_only_and_follows_the_save() {
    let home = temp("server");
    let start = Command::new(env!("CARGO_BIN_EXE_leonida-link-server"))
        .env_clear()
        .envs(std::env::vars_os().filter(|(k, _)| k.eq_ignore_ascii_case("SystemRoot")))
        .env("LOCALAPPDATA", &home)
        .env("XDG_DATA_HOME", &home)
        .env("HOME", &home)
        .current_dir(&home)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let _program = Program(start);
    wait_until_ready();

    let status = get("/v1/status");
    assert_eq!(status.status, 200);
    assert!(String::from_utf8(status.body).unwrap().contains(r#""app":"leonida-link""#));
    assert!(status.head.contains("Access-Control-Allow-Origin: https://trackleonida.pages.dev\r\n"));
    assert_eq!(get("/v1/save?since=").status, 404, "no save yet");

    // An old save in one launcher, a newer one in another; an incomplete version; a file that is not a save
    write_save(&home.join("Old/data/7952987A"), "SARC0001~f3a9b5e1a0576e49", 3, 900, 9000);
    let title = home.join("VIctory/data/7952987A");
    write_save(&title, SLOT, 9, 100, 60);
    write_save(&title, SLOT, 10, 200, 30);
    write_save(&title, SLOT, 11, 300, 20);
    write_save(&title, "Player~333dc56ddffd8ea0", 1, 999, 10);
    fs::remove_file(title.join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a").join(SLOT).join("v11/1")).unwrap();

    let first = get("/v1/save?since=");
    assert_eq!(first.status, 200);
    let (head, files) = unpack(&first.body);
    let paths: Vec<&str> = head.split(r#""path":""#).skip(1).map(|p| p.split('"').next().unwrap()).collect();
    assert_eq!(paths, [format!("{SLOT}/v10/0"), format!("{SLOT}/v10/1"), format!("{SLOT}/v9/0"), format!("{SLOT}/v9/1")]);
    assert!(files.starts_with(b"ASAV"));
    assert!(files.ends_with(format!("{SLOT} v9").as_bytes()));

    let same = get(&format!("/v1/save?since={}", key(&head)));
    assert_eq!((same.status, same.body.len()), (204, 0));

    // The game saves: not told while it may be writing, then told
    write_save(&title, SLOT, 12, 400, 0);
    assert_eq!(get(&format!("/v1/save?since={}", key(&head))).status, 204);
    std::thread::sleep(std::time::Duration::from_millis(2300));
    let next = get(&format!("/v1/save?since={}", key(&head)));
    assert_eq!(next.status, 200);
    assert!(unpack(&next.body).0.contains(&format!("{SLOT}/v12/0")));

    // Anyone else
    for (origin, host) in [("https://evil.example", "127.0.0.1:47621"), ("", "127.0.0.1:47621"), ("null", "localhost:47621"), (SITE, "evil.example:47621")] {
        let refused = ask("GET", "/v1/save?since=", origin, host).unwrap();
        assert_eq!((refused.status, refused.body.len()), (403, 0), "{origin} {host}");
    }
    assert!(!ask("GET", "/v1/status", "https://evil.example", "127.0.0.1:47621").unwrap().head.contains("Allow-Origin"));
    assert_eq!(ask("POST", "/v1/save", SITE, "127.0.0.1:47621").unwrap().status, 405);
    assert_eq!(ask("POST", "/v1/places", "https://evil.example", "127.0.0.1:47621").unwrap().status, 403);
    assert_eq!(post("/v1/places", "leonida-places 1\ncards 1,2\n"), 204);
    assert_eq!(post("/v1/places", "cards 1,2\n"), 400);
    assert_eq!(post("/v1/places", &format!("leonida-places 1\n{}", " ".repeat(300_000))), 400);
    // The items followed, and the finds: at once for a page that has no list, else when there is one
    assert_eq!(ask("POST", "/v1/watch", "https://evil.example", "127.0.0.1:47621").unwrap().status, 403);
    assert_eq!(ask("GET", "/v1/found", "https://evil.example", "127.0.0.1:47621").unwrap().status, 403);
    assert_eq!(post("/v1/watch", "leonida-watch 1\n3a2885ac e2e7de31\n"), 204);
    assert_eq!(post("/v1/watch", "3a2885ac\n"), 400);
    let none = get("/v1/found?since=");
    assert_eq!((none.status, String::from_utf8(none.body).unwrap().as_str()), (200, r#"{"key":"0000000000000000","found":[]}"#));
    assert_eq!(get("/../../etc/passwd").status, 404);
    let asked = ask("OPTIONS", "/v1/save", SITE, "127.0.0.1:47621").unwrap();
    assert!(asked.status == 204 && asked.head.contains("Access-Control-Allow-Private-Network: true"));

    // Connections that say nothing do not keep the others out
    let _silent: Vec<_> = (0..3).map(|_| std::net::TcpStream::connect(("127.0.0.1", leonida_link::PORT)).unwrap()).collect();
    assert_eq!(get("/v1/status").status, 200);
    drop(_program);
    fs::remove_dir_all(home).unwrap();
}
