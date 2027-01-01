//! AI tools connected to the library: what they may do, and what they did.
//!
//! `fontman mcp` runs as its own program, started by the AI tool, so both
//! halves are small files beside the library. The app writes what's allowed
//! and the server reads it on every request, so a change in Settings applies
//! at once. The server writes what it changed, so the app can say which tool
//! did it and offer Undo.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const ALLOWED: &str = "ai-tools.json";
const RECENT: &str = "ai-tool-changes.json";
/// The app reads these within a second or so; a few spare cost nothing.
const KEEP: usize = 20;
const MAX_NAME: usize = 40;

/// What AI tools may do beyond looking. Everything is off until allowed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Allowed {
    /// Switch fonts on and off.
    pub switch: bool,
    /// Tag families and add styles to collections.
    pub organize: bool,
    /// See where font files are.
    pub paths: bool,
}

impl Allowed {
    /// A missing or damaged file allows nothing.
    pub fn load(data: &Path) -> Self {
        read(&data.join(ALLOWED)).unwrap_or_default()
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        write(&data.join(ALLOWED), self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum What {
    /// Styles switched on or off.
    Switch { ids: Vec<String>, on: bool },
    /// Families (by grouping key) given a tag they didn't have.
    Tag { name: String, families: Vec<String>, created: bool },
    /// Styles added to a collection they weren't in.
    Collection { name: String, ids: Vec<String>, created: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Nanoseconds since 1970, as text because JavaScript would round it.
    pub id: String,
    /// The tool, as it should be shown.
    pub by: String,
    #[serde(flatten)]
    pub what: What,
}

/// Note a change just before making it, so that the note is there when the app
/// notices. Losing one costs only the tool's name in a message.
pub fn note(data: &Path, by: &str, what: What) {
    let id = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().to_string();
    let mut all = recent(data);
    all.push(Change { id, by: by.into(), what });
    let extra = all.len().saturating_sub(KEEP);
    all.drain(..extra);
    if let Err(e) = write(&data.join(RECENT), &all) {
        tracing::warn!(error = %e, "can't note what an AI tool changed");
    }
}

/// The latest changes, oldest first.
pub fn recent(data: &Path) -> Vec<Change> {
    read(&data.join(RECENT)).unwrap_or_default()
}

/// A tool's name for people. Tools name themselves, so it's cut to one short
/// line.
pub fn display_name(given: &str) -> String {
    match given {
        "claude-code" => return "Claude Code".into(),
        "claude-ai" => return "Claude".into(),
        g if g.starts_with("codex") => return "Codex".into(),
        _ => {}
    }
    let name: String = given.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    match name.trim() {
        "" => "An AI tool".into(),
        n => n.into(),
    }
}

fn read<T: for<'a> Deserialize<'a>>(path: &PathBuf) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Written beside, then moved into place, so a reader never sees half a file.
fn write<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let part = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_allowed_until_it_is() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(Allowed::load(d.path()), Allowed::default());
        let a = Allowed { switch: true, ..Default::default() };
        a.save(d.path()).unwrap();
        assert_eq!(Allowed::load(d.path()), a);
        std::fs::write(d.path().join(ALLOWED), "{ broken").unwrap();
        assert_eq!(Allowed::load(d.path()), Allowed::default());
    }

    #[test]
    fn recent_changes_are_kept_in_order() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..KEEP + 3 {
            note(d.path(), "Codex", What::Switch { ids: vec![i.to_string()], on: true });
        }
        let all = recent(d.path());
        assert_eq!(all.len(), KEEP);
        assert_eq!(all[0].what, What::Switch { ids: vec!["3".into()], on: true });
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "no part files left");
    }

    #[test]
    fn names_are_fit_to_show() {
        assert_eq!(display_name("codex-mcp-client"), "Codex");
        assert_eq!(display_name("My\nTool\u{1b}[31m"), "MyTool[31m");
        assert_eq!(display_name("  "), "An AI tool");
        assert_eq!(display_name(&"x".repeat(200)).len(), MAX_NAME);
    }
}
