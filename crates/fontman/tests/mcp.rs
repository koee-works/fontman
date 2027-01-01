//! `fontman mcp`, spoken to as an AI tool would: JSON lines over a pipe.

use font_core::assistants::{recent, Allowed, What};
use font_core::{db::Index, scan, Paths};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    next: u32,
}

impl Client {
    fn start(data: &std::path::Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_fontman"))
            .arg("mcp")
            .env("FONTMAN_DATA_DIR", data)
            .env("XDG_DATA_HOME", data.join("home"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (to, from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut c = Self { child, to, from, next: 0 };
        let hello = c.ask(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": { "name": "claude-code", "version": "1" } }),
        );
        assert_eq!(hello["serverInfo"]["name"], "fontman");
        c.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        c
    }
    fn send(&mut self, v: Value) {
        writeln!(self.to, "{v}").unwrap();
    }
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(self.from.read_line(&mut line).unwrap() > 0, "the server stopped");
            // Anything else on standard output would break the connection.
            let v: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
            if v["id"] == self.next {
                return if v["error"].is_null() { v["result"].clone() } else { v };
            }
        }
    }
    fn call(&mut self, tool: &str, args: Value) -> Result<Value, String> {
        let r = self.ask("tools/call", json!({ "name": tool, "arguments": args }));
        let text = r["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string();
        if r["isError"] == true { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
    }
}

struct Setup {
    _dir: tempfile::TempDir,
    data: PathBuf,
    family: String,
    style: String,
}

fn setup() -> Option<Setup> {
    let dir = tempfile::tempdir().unwrap();
    let (fonts, data) = (dir.path().join("library"), dir.path().join("data"));
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let system = scan::scan(&scan::default_roots(), &Default::default()).faces;
    let family = ["DejaVu Sans", "Liberation Sans", "Arial", "Georgia"]
        .into_iter()
        .find(|f| system.iter().filter(|x| x.family == *f && !x.needs_extraction()).count() > 1)?;
    for f in system.iter().filter(|f| f.family == family) {
        std::fs::copy(&f.file_path, fonts.join(f.file_path.file_name().unwrap())).unwrap();
    }
    let mut idx = Index::open(&Paths::new(data.clone()).index_db).unwrap();
    let faces = scan::scan(&[fonts], &Default::default()).faces;
    idx.upsert_faces(&faces).unwrap();
    Some(Setup { _dir: dir, data, family: family.into(), style: faces[0].postscript_name.clone().unwrap() })
}

#[test]
fn looks_without_being_allowed_anything() {
    let Some(s) = setup() else { return };
    let mut c = Client::start(&s.data);
    let tools = c.ask("tools/list", json!({}))["tools"].as_array().unwrap().clone();
    let changes: Vec<&str> = tools
        .iter()
        .filter(|t| t["annotations"]["readOnlyHint"] != true)
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(tools.len(), 8);
    assert_eq!(changes.len(), 3, "{changes:?}");

    let found = c.call("search_fonts", json!({ "text": s.family })).unwrap();
    assert_eq!(found["families"][0]["state"], "off");
    let shown = c.call("show_font", json!({ "name": s.style })).unwrap();
    assert!(shown[0]["styles"][0].get("path").is_none(), "no paths unless allowed");
    let checked = c.call("match_fonts", json!({ "names": [s.style, "No Such Face"] })).unwrap();
    assert_eq!(checked["missing"][0]["name"], "No Such Face");
    assert!(c.call("search_fonts", json!({ "category": "fancy" })).unwrap_err().contains("sans"));

    for (tool, args) in [
        ("switch_fonts", json!({ "on": true, "names": [s.family] })),
        ("switch_fonts", json!({ "on": true, "names": [s.family], "dry_run": true })),
        ("tag_fonts", json!({ "tag": "x", "names": [s.family] })),
        ("add_to_collection", json!({ "collection": "x", "names": [s.family] })),
    ] {
        assert!(c.call(tool, args).unwrap_err().contains("AI tools"), "{tool}");
    }
    assert_eq!(c.call("list_tags", json!({})).unwrap(), json!([]));
    assert!(recent(&s.data).is_empty());

    // Allowed while connected: it applies to the next request.
    Allowed { paths: true, ..Default::default() }.save(&s.data).unwrap();
    assert!(c.call("show_font", json!({ "name": s.style })).unwrap()[0]["styles"][0]["path"].is_string());

    // Closing the pipe ends it.
    drop(c.to);
    assert!(c.child.wait().unwrap().success());
}

#[test]
fn organizes_once_allowed() {
    let Some(s) = setup() else { return };
    Allowed { organize: true, ..Default::default() }.save(&s.data).unwrap();
    let mut c = Client::start(&s.data);
    let r = c.call("tag_fonts", json!({ "tag": "Posters", "names": [s.family, "Nope"] })).unwrap();
    assert_eq!((&r["created"], &r["added"][0], &r["missing"][0]["name"]), (&json!(true), &json!(s.family), &json!("Nope")));
    let r = c.call("tag_fonts", json!({ "tag": "posters", "names": [s.style] })).unwrap();
    assert_eq!((&r["name"], &r["created"], &r["already"]), (&json!("Posters"), &json!(false), &json!(1)));
    c.call("add_to_collection", json!({ "collection": "Brand", "names": [s.style] })).unwrap();
    let r = c.call("add_to_collection", json!({ "collection": "Empty", "names": ["Nope"] })).unwrap();
    assert_eq!(r["created"], false, "nothing found makes no collection");
    assert_eq!(c.call("list_collections", json!({})).unwrap(), json!([{ "name": "Brand", "count": 1 }]));

    let noted = recent(&s.data);
    assert_eq!(noted.len(), 2);
    assert_eq!(noted[0].by, "Claude Code");
    assert!(matches!(&noted[0].what, What::Tag { created: true, .. }));
    assert!(c.call("switch_fonts", json!({ "on": true, "names": [s.family] })).is_err(), "still not allowed");
}

#[test]
#[cfg(target_os = "linux")]
fn switches_once_allowed() {
    let Some(s) = setup() else { return };
    Allowed { switch: true, ..Default::default() }.save(&s.data).unwrap();
    let mut c = Client::start(&s.data);
    let r = c.call("switch_fonts", json!({ "on": true, "names": [s.style] })).unwrap();
    assert_eq!(r["changed"][0]["state"], "on");
    assert_eq!(c.call("search_fonts", json!({ "on": true })).unwrap()["total"], 1);
    assert!(matches!(&recent(&s.data)[0].what, What::Switch { on: true, ids } if ids.len() == 1));
    let r = c.call("switch_fonts", json!({ "on": false, "names": [s.style] })).unwrap();
    assert_eq!(r["changed"][0]["state"], "off");
    assert!(c.call("switch_fonts", json!({ "on": true })).unwrap_err().contains("at least one"));
}

#[test]
fn says_when_there_is_no_library() {
    let empty = tempfile::tempdir().unwrap();
    let mut c = Client::start(empty.path());
    assert!(c.call("list_tags", json!({})).unwrap_err().contains("Open Font Manager once"));
}
