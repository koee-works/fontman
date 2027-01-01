//! The built command against a real library, with real fonts.
//!
//! Fonts are copied from the system into a folder of their own. On Linux the
//! switching goes to a throwaway font folder, so this never touches yours;
//! elsewhere switching would, so only CI does it (see test.yml).

use font_core::{db::Index, scan, Paths};
use serde_json::Value;
use std::process::{Command, Output, Stdio};

struct Setup {
    dir: tempfile::TempDir,
    family: String,
    /// PostScript name of one style.
    style: String,
    styles: usize,
}

/// None on a machine without a family to borrow.
fn setup() -> Option<Setup> {
    let dir = tempfile::tempdir().unwrap();
    let fonts = dir.path().join("library");
    std::fs::create_dir_all(&fonts).unwrap();
    let system = scan::scan(&scan::default_roots(), &Default::default()).faces;
    let family = ["DejaVu Sans", "Liberation Sans", "Arial", "Georgia"]
        .into_iter()
        .find(|f| system.iter().filter(|x| x.family == *f && !x.needs_extraction()).count() > 1)?;
    for f in system.iter().filter(|f| f.family == family) {
        std::fs::copy(&f.file_path, fonts.join(f.file_path.file_name().unwrap())).unwrap();
    }

    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let mut idx = Index::open(&Paths::new(data).index_db).unwrap();
    let faces = scan::scan(&[fonts], &Default::default()).faces;
    idx.upsert_faces(&faces).unwrap();
    idx.create_tag("Client work", &[family.to_string()]).unwrap().unwrap();
    idx.create_collection("Poster", std::slice::from_ref(&faces[0].face_id)).unwrap().unwrap();
    Some(Setup {
        family: family.into(),
        style: faces[0].postscript_name.clone().unwrap(),
        styles: faces.len(),
        dir,
    })
}

impl Setup {
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_fontman"));
        c.args(args)
            .env("FONTMAN_DATA_DIR", self.dir.path().join("data"))
            .env("XDG_DATA_HOME", self.dir.path().join("home"));
        c
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    fn json(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.push("--json");
        let out = self.run(&all);
        serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: {e}\n{}", String::from_utf8_lossy(&out.stderr)))
    }
    #[cfg(target_os = "linux")]
    fn linked(&self) -> usize {
        // Only ours: some versions of fontconfig leave a file of their own.
        let links = std::fs::read_dir(self.dir.path().join("home/fonts")).into_iter().flatten().flatten();
        links.filter(|e| e.file_name().to_string_lossy().starts_with("fm-")).count()
    }
}

fn len(v: &Value) -> usize {
    v.as_array().unwrap().len()
}

#[test]
fn searches_and_shows() {
    let Some(s) = setup() else { return };
    let found = s.json(&["search", &s.family]);
    assert_eq!(found["total"], 1);
    assert_eq!(len(&found["families"][0]["styles"]), s.styles);
    assert!(found["families"][0]["styles"][0].get("path").is_none(), "paths only when asked");
    assert!(s.json(&["search", "--paths"])["families"][0]["styles"][0]["path"].is_string());

    assert_eq!(s.json(&["search", "--tag", "client work"])["total"], 1);
    assert_eq!(len(&s.json(&["search", "--collection", "Poster"])["families"][0]["styles"]), 1);
    assert_eq!(s.json(&["search", "--script", "latin", "--off"])["total"], 1);
    assert_eq!(s.json(&["search", "--on"])["total"], 0);
    assert_eq!(s.json(&["search", "zzz"])["total"], 0);
    assert_eq!(s.json(&["show", &s.style])[0]["tags"][0], "Client work");
    assert_eq!(s.json(&["tags"])[0]["count"], 1);
    assert_eq!(s.json(&["collections"])[0]["name"], "Poster");
}

#[test]
fn mistakes_are_explained() {
    let Some(s) = setup() else { return };
    let out = s.run(&["search", "--tag", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("You have: Client work"));
    assert!(s.json(&["search", "--tag", "nope"])["error"].is_string());
    assert_eq!(s.run(&["on"]).status.code(), Some(2), "on needs a name");
    assert_eq!(s.run(&["search", "--category", "nope"]).status.code(), Some(2));

    let empty = tempfile::tempdir().unwrap();
    let out = s.command(&["search"]).env("FONTMAN_DATA_DIR", empty.path()).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("Open Font Manager once"));
    assert_eq!(std::fs::read_dir(empty.path()).unwrap().count(), 0, "nothing created");
}

#[test]
fn checks_a_list_from_input() {
    use std::io::Write;
    let Some(s) = setup() else { return };
    let mut child = s
        .command(&["match", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    write!(child.stdin.take().unwrap(), "{}\n\nNo Such Face\n", s.style).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1), "something was missing");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["off"][0]["name"], s.style.as_str());
    assert_eq!(v["missing"][0]["name"], "No Such Face");
}

#[test]
#[cfg(target_os = "linux")]
fn switches_fonts_on_and_off() {
    let Some(s) = setup() else { return };
    assert_eq!(len(&s.json(&["on", &s.family, "--dry-run"])["changed"]), s.styles);
    assert_eq!(s.linked(), 0, "a dry run changes nothing");

    let on = s.json(&["on", &s.style]);
    assert_eq!(on["changed"][0]["state"], "on");
    assert_eq!(s.linked(), 1);
    let rest = s.json(&["on", "--tag", "Client work"]);
    assert_eq!((len(&rest["changed"]), len(&rest["unchanged"])), (s.styles - 1, 1));
    assert_eq!(s.linked(), s.styles);

    assert_eq!(len(&s.json(&["off", "--collection", "Poster"])["changed"]), 1);
    assert_eq!(s.linked(), s.styles - 1);
    // The rest still goes ahead when one name is unknown.
    let out = s.run(&["off", "No Such Face", &s.family]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(s.linked(), 0);
}

/// Several commands at once must leave the library and the OS agreeing.
#[test]
#[cfg(target_os = "linux")]
fn commands_at_the_same_time_take_turns() {
    let Some(s) = setup() else { return };
    let running: Vec<_> = (0..6)
        .map(|i| s.command(&[if i % 2 == 0 { "on" } else { "off" }, &s.family]).stdout(Stdio::null()).spawn().unwrap())
        .collect();
    for mut c in running {
        assert!(c.wait().unwrap().success());
    }
    let on = s.json(&["search", "--on"])["families"].get(0).map_or(0, |f| len(&f["styles"]));
    assert_eq!(on, s.linked());
}
