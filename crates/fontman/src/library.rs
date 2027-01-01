//! The library as the command sees it: what it finds and what it changes,
//! as plain data. Printing is `main`'s business.

use font_core::assistants::{self, What};
use font_core::activate::{platform_activator, FontActivator};
use font_core::db::{Index, OpenError};
use font_core::matching::{self, Match, MatchedBy};
use font_core::switch::{SwitchError, Switcher};
use font_core::{family, scan, FaceRecord, Paths};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Tauri names the app's data folder after its bundle identifier.
const APP_ID: &str = "dev.fontmanager.app";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Open(#[from] OpenError),
    #[error("{0}")]
    Db(#[from] font_core::db::DbError),
    #[error("{0}")]
    Switch(#[from] SwitchError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("Can't find your user data folder.")]
    NoDataDir,
    #[error("There's no {kind} called “{name}”.{}", listed(.have))]
    Unknown { kind: &'static str, name: String, have: Vec<String> },
    #[error("{0}")]
    Name(#[from] font_core::db::NameError),
}

fn listed(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1..=12 => format!(" You have: {}.", names.join(", ")),
        n => format!(" You have {n}, including: {}.", names[..12].join(", ")),
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn default_data_dir() -> Result<PathBuf> {
    Ok(dirs::data_dir().ok_or(Error::NoDataDir)?.join(APP_ID))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    On,
    Off,
    /// Installed by the system or by hand: always on, can't be switched.
    System,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub id: String,
    pub family: String,
    pub style: String,
    pub postscript_name: Option<String>,
    pub weight: u16,
    pub italic: bool,
    pub variable: bool,
    pub state: State,
    /// Only when asked for: paths name your user folder and your clients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub name: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub styles: Vec<Style>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// Families matching, before any limit.
    pub total: usize,
    pub families: Vec<Family>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(flatten)]
    pub family: Family,
    pub scripts: Vec<String>,
    pub features: Vec<String>,
    pub axes: Vec<Axis>,
    pub collections: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Axis {
    pub tag: String,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

/// A name that couldn't be used as it stands.
#[derive(Debug, Serialize)]
pub struct Unresolved {
    pub name: String,
    /// Files to choose between, or close names.
    pub options: Vec<Style>,
}

#[derive(Debug, Serialize)]
pub struct Failed {
    #[serde(flatten)]
    pub style: Style,
    pub error: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub dry_run: bool,
    /// Switched, or that would be on a dry run.
    pub changed: Vec<Style>,
    /// Already as asked.
    pub unchanged: Vec<Style>,
    pub failed: Vec<Failed>,
    /// Several files have this name; use an id to say which.
    pub choose: Vec<Unresolved>,
    pub missing: Vec<Unresolved>,
}

impl Changes {
    pub fn complete(&self) -> bool {
        self.failed.is_empty() && self.choose.is_empty() && self.missing.is_empty()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Matched {
    pub name: String,
    pub matched_by: MatchedBy,
    pub styles: Vec<Style>,
}

#[derive(Debug, Default, Serialize)]
pub struct MatchReport {
    /// In the library and in use.
    pub on: Vec<Matched>,
    /// In the library, with some or all of it switched off.
    pub off: Vec<Matched>,
    pub choose: Vec<Unresolved>,
    pub missing: Vec<Unresolved>,
}

/// Fonts put under a tag or in a collection.
#[derive(Debug, Serialize)]
pub struct Organized {
    /// The tag's or collection's name, as the library has it.
    pub name: String,
    /// It didn't exist, so it was made.
    pub created: bool,
    /// Families tagged, or styles added to the collection.
    pub added: Vec<String>,
    /// How many were there already.
    pub already: usize,
    pub choose: Vec<Unresolved>,
    pub missing: Vec<Unresolved>,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub name: String,
    /// Styles for a collection, families for a tag.
    pub count: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Filter {
    pub text: String,
    pub weight: Option<u16>,
    pub category: Option<String>,
    pub scripts: Vec<String>,
    pub features: Vec<String>,
    pub tag: Option<String>,
    pub collection: Option<String>,
    pub state: Option<State>,
    pub italic: bool,
    pub variable: bool,
    pub monospaced: bool,
}

pub struct Library {
    index: Mutex<Index>,
    switcher: Switcher<Box<dyn FontActivator>>,
    faces: Vec<FaceRecord>,
    active: HashSet<String>,
    /// Family grouping key to its tags.
    tags: HashMap<String, Vec<String>>,
    show_paths: bool,
    data_dir: PathBuf,
    /// The AI tool making changes, if it's one.
    by: Option<String>,
}

impl Library {
    pub fn open(data_dir: &Path, show_paths: bool) -> Result<Self> {
        let paths = Paths::new(data_dir.to_path_buf());
        let index = Index::open_existing(&paths.index_db)?;
        let switcher = Switcher::new(platform_activator(), &paths, scan::default_roots())?;
        let mut tags: HashMap<String, Vec<String>> = HashMap::new();
        for t in index.tags()? {
            for f in t.families {
                tags.entry(f).or_default().push(t.name.clone());
            }
        }
        Ok(Self {
            faces: index.all_faces()?,
            active: index.active_face_ids()?,
            index: Mutex::new(index),
            switcher,
            tags,
            show_paths,
            data_dir: data_dir.to_path_buf(),
            by: None,
        })
    }

    /// Put this AI tool's name to any changes, for the app to show.
    pub fn on_behalf_of(mut self, tool: String) -> Self {
        self.by = Some(tool);
        self
    }

    fn note(&self, what: What) {
        if let Some(by) = &self.by {
            assistants::note(&self.data_dir, by, what);
        }
    }

    fn index(&self) -> std::sync::MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn state(&self, f: &FaceRecord) -> State {
        if self.switcher.is_installed(&f.file_path) {
            State::System
        } else if self.active.contains(&f.face_id) {
            State::On
        } else {
            State::Off
        }
    }

    fn style(&self, f: &FaceRecord) -> Style {
        Style {
            id: f.face_id.clone(),
            family: f.family.clone(),
            style: f.subfamily.clone(),
            postscript_name: f.postscript_name.clone(),
            weight: f.weight,
            italic: f.italic || f.oblique,
            variable: f.is_variable,
            state: self.state(f),
            path: self.show_paths.then(|| f.file_path.clone()),
        }
    }

    fn styles(&self, faces: &[&FaceRecord]) -> Vec<Style> {
        faces.iter().map(|f| self.style(f)).collect()
    }

    fn tags_of(&self, family_name: &str) -> Vec<String> {
        self.tags.get(&family::group_key(family_name)).cloned().unwrap_or_default()
    }

    fn group(&self, faces: Vec<FaceRecord>) -> Vec<(Family, Vec<FaceRecord>)> {
        family::group(faces, &self.active)
            .into_iter()
            .map(|fam| {
                let view = Family {
                    category: fam.representative().and_then(|f| f.category.clone()),
                    tags: self.tags_of(&fam.name),
                    styles: fam.faces.iter().map(|f| self.style(f)).collect(),
                    name: fam.name,
                };
                (view, fam.faces)
            })
            .collect()
    }

    /// Ids in a collection, by name.
    fn collection(&self, name: &str) -> Result<HashSet<String>> {
        let all = self.index().collections()?;
        match all.iter().find(|c| same(&c.name, name)) {
            Some(c) => Ok(c.face_ids.iter().cloned().collect()),
            None => Err(Error::Unknown {
                kind: "collection",
                name: name.into(),
                have: all.into_iter().map(|c| c.name).collect(),
            }),
        }
    }

    /// Grouping keys of the families with a tag, by name.
    fn tagged(&self, name: &str) -> Result<HashSet<String>> {
        let all = self.index().tags()?;
        match all.iter().find(|t| same(&t.name, name)) {
            Some(t) => Ok(t.families.iter().cloned().collect()),
            None => Err(Error::Unknown {
                kind: "tag",
                name: name.into(),
                have: all.into_iter().map(|t| t.name).collect(),
            }),
        }
    }

    pub fn collections(&self) -> Result<Vec<Group>> {
        let all = self.index().collections()?;
        Ok(all.into_iter().map(|c| Group { count: c.face_ids.len(), name: c.name }).collect())
    }

    pub fn tags(&self) -> Result<Vec<Group>> {
        let all = self.index().tags()?;
        Ok(all.into_iter().map(|t| Group { count: t.families.len(), name: t.name }).collect())
    }

    /// Families with a style that passes every filter; only those styles are
    /// listed.
    pub fn search(&self, filter: &Filter, limit: usize) -> Result<Found> {
        let collection = filter.collection.as_deref().map(|n| self.collection(n)).transpose()?;
        let tagged = filter.tag.as_deref().map(|n| self.tagged(n)).transpose()?;
        let words: Vec<String> = filter.text.to_lowercase().split_whitespace().map(String::from).collect();
        let covers = |have: &[String], want: &[String]| {
            want.iter().all(|w| have.iter().any(|h| h.eq_ignore_ascii_case(w)))
        };
        let hits: Vec<FaceRecord> = self
            .faces
            .iter()
            .filter(|f| {
                let key = family::group_key(&f.family);
                let words_match = words.is_empty() || {
                    let mut hay = format!("{key} {}", f.subfamily.to_lowercase());
                    for t in self.tags.get(&key).into_iter().flatten() {
                        hay.push(' ');
                        hay.push_str(&t.to_lowercase());
                    }
                    words.iter().all(|w| hay.contains(w.as_str()))
                };
                words_match
                    && filter.weight.is_none_or(|w| has_weight(f, w))
                    && filter.category.as_deref().is_none_or(|c| f.category.as_deref() == Some(c))
                    && covers(&f.scripts, &filter.scripts)
                    && covers(&f.features, &filter.features)
                    && collection.as_ref().is_none_or(|c| c.contains(&f.face_id))
                    && tagged.as_ref().is_none_or(|t| t.contains(&key))
                    && filter.state.is_none_or(|s| match s {
                        // Installed fonts are on, whoever put them there.
                        State::On => self.state(f) != State::Off,
                        s => self.state(f) == s,
                    })
                    && (!filter.italic || f.italic || f.oblique)
                    && (!filter.variable || f.is_variable)
                    && (!filter.monospaced || f.monospaced)
            })
            .cloned()
            .collect();
        let mut families: Vec<Family> = self.group(hits).into_iter().map(|(f, _)| f).collect();
        // The name typed in full first, then names starting with it.
        let text = words.join(" ");
        families.sort_by_key(|f| {
            let name = f.name.to_lowercase();
            (name != text, !name.starts_with(&text), name)
        });
        let total = families.len();
        families.truncate(limit);
        Ok(Found { total, families })
    }

    /// Everything about the family a name belongs to.
    pub fn details(&self, name: &str) -> std::result::Result<Vec<Details>, Unresolved> {
        let faces = match self.find(name) {
            Match::Found { faces, .. } | Match::Several(faces) => faces,
            Match::Missing(near) => {
                return Err(Unresolved { name: name.into(), options: self.styles(&near) });
            }
        };
        let keys: HashSet<String> = faces.iter().map(|f| family::group_key(&f.family)).collect();
        let whole = self.faces.iter().filter(|f| keys.contains(&family::group_key(&f.family))).cloned().collect();
        let collections = self.index().collections().unwrap_or_default();
        Ok(self
            .group(whole)
            .into_iter()
            .map(|(family, faces)| {
                let union = |of: fn(&FaceRecord) -> &Vec<String>| -> Vec<String> {
                    let all: std::collections::BTreeSet<&String> = faces.iter().flat_map(of).collect();
                    all.into_iter().cloned().collect()
                };
                let mut axes: Vec<Axis> = Vec::new();
                for a in faces.iter().flat_map(|f| &f.axes) {
                    if !axes.iter().any(|x| x.tag == a.tag) {
                        axes.push(Axis { tag: a.tag.clone(), min: a.min, default: a.default, max: a.max });
                    }
                }
                Details {
                    scripts: union(|f| &f.scripts),
                    features: union(|f| &f.features),
                    axes,
                    collections: collections
                        .iter()
                        .filter(|c| faces.iter().any(|f| c.face_ids.contains(&f.face_id)))
                        .map(|c| c.name.clone())
                        .collect(),
                    family,
                }
            })
            .collect())
    }

    fn find(&self, name: &str) -> Match<'_> {
        let in_use: HashSet<String> = self
            .faces
            .iter()
            .filter(|f| self.state(f) != State::Off)
            .map(|f| f.face_id.clone())
            .collect();
        matching::find(&self.faces, &in_use, name)
    }

    /// Which of these names the library has, and which of those are on.
    pub fn check(&self, names: &[String]) -> MatchReport {
        let mut report = MatchReport::default();
        for name in names {
            match self.find(name) {
                Match::Found { by, faces } => {
                    let styles = self.styles(&faces);
                    let on = styles.iter().all(|s| s.state != State::Off);
                    let m = Matched { name: name.clone(), matched_by: by, styles };
                    if on { &mut report.on } else { &mut report.off }.push(m);
                }
                Match::Several(f) => {
                    report.choose.push(Unresolved { name: name.clone(), options: self.styles(&f) });
                }
                Match::Missing(f) => {
                    report.missing.push(Unresolved { name: name.clone(), options: self.styles(&f) });
                }
            }
        }
        report
    }

    /// Switch everything asked for. Names that can't be used are reported and
    /// don't stop the rest.
    pub fn switch(
        &mut self,
        names: &[String],
        collection: Option<&str>,
        tag: Option<&str>,
        on: bool,
        dry_run: bool,
    ) -> Result<Changes> {
        let report = self.check(names);
        let mut wanted: HashSet<String> =
            report.on.iter().chain(&report.off).flat_map(|m| &m.styles).map(|s| s.id.clone()).collect();
        if let Some(c) = collection {
            wanted.extend(self.collection(c)?);
        }
        if let Some(t) = tag {
            let keys = self.tagged(t)?;
            wanted.extend(
                self.faces.iter().filter(|f| keys.contains(&family::group_key(&f.family))).map(|f| f.face_id.clone()),
            );
        }

        let mut out = Changes { dry_run, choose: report.choose, missing: report.missing, ..Default::default() };
        let mut todo: Vec<Style> = Vec::new();
        for f in self.faces.iter().filter(|f| wanted.contains(&f.face_id)) {
            let s = self.style(f);
            match (s.state, on) {
                (State::System, false) => {
                    out.failed.push(Failed { style: s, error: "It's installed on your system, so it's always on.".into() });
                }
                (State::On | State::System, true) | (State::Off, false) => out.unchanged.push(s),
                _ => todo.push(s),
            }
        }
        if dry_run || todo.is_empty() {
            out.changed = todo;
            return Ok(out);
        }

        let ids: Vec<String> = todo.iter().map(|s| s.id.clone()).collect();
        self.note(What::Switch { ids: ids.clone(), on });
        let mut errors: HashMap<String, String> = self
            .switcher
            .set_active(&self.index, &ids, on)?
            .into_iter()
            .filter(|r| !r.ok)
            .map(|r| (r.id, r.error.unwrap_or_else(|| "It couldn't be switched.".into())))
            .collect();
        let active = self.index().active_face_ids()?;
        self.active = active;
        for mut s in todo {
            match errors.remove(&s.id) {
                Some(error) => out.failed.push(Failed { style: s, error }),
                None => {
                    s.state = if on { State::On } else { State::Off };
                    out.changed.push(s);
                }
            }
        }
        Ok(out)
    }

    /// Tag the families these names belong to, making the tag if it's new.
    pub fn tag(&mut self, tag: &str, names: &[String]) -> Result<Organized> {
        let report = self.check(names);
        let existing = self.index().tags()?.into_iter().find(|t| same(&t.name, tag));
        // Key to display name; several styles may share a family.
        let wanted: BTreeMap<String, String> = report
            .on
            .iter()
            .chain(&report.off)
            .flat_map(|m| &m.styles)
            .map(|s| (family::group_key(&s.family), s.family.clone()))
            .collect();
        let have = |key: &String| existing.as_ref().is_some_and(|t| t.families.contains(key));
        let (there, new): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|(key, _)| have(key));
        let (keys, added): (Vec<String>, Vec<String>) = new.into_iter().unzip();
        // Nothing to tag leaves no empty tag behind.
        let created = existing.is_none() && !keys.is_empty();
        let name = existing.as_ref().map_or_else(|| tag.trim().to_string(), |t| t.name.clone());
        if !keys.is_empty() {
            self.note(What::Tag { name: name.clone(), families: keys.clone(), created });
            let mut index = self.index();
            match &existing {
                Some(t) => {
                    index.set_tag_families(t.id, &keys, true)?;
                }
                None => {
                    index.create_tag(&name, &keys)??;
                }
            }
        }
        Ok(Organized { name, created, added, already: there.len(), choose: report.choose, missing: report.missing })
    }

    /// Add the styles these names mean to a collection, making it if it's new.
    pub fn collect(&mut self, collection: &str, names: &[String]) -> Result<Organized> {
        let report = self.check(names);
        let existing = self.index().collections()?.into_iter().find(|c| same(&c.name, collection));
        let wanted: BTreeMap<String, String> = report
            .on
            .iter()
            .chain(&report.off)
            .flat_map(|m| &m.styles)
            .map(|s| (s.id.clone(), format!("{} {}", s.family, s.style)))
            .collect();
        let have = |id: &String| existing.as_ref().is_some_and(|c| c.face_ids.contains(id));
        let (there, new): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|(id, _)| have(id));
        let (ids, added): (Vec<String>, Vec<String>) = new.into_iter().unzip();
        let created = existing.is_none() && !ids.is_empty();
        let name = existing.as_ref().map_or_else(|| collection.trim().to_string(), |c| c.name.clone());
        if !ids.is_empty() {
            self.note(What::Collection { name: name.clone(), ids: ids.clone(), created });
            let mut index = self.index();
            match &existing {
                Some(c) => {
                    index.set_collection_members(c.id, &ids, true)?;
                }
                None => {
                    index.create_collection(&name, &ids)??;
                }
            }
        }
        Ok(Organized { name, created, added, already: there.len(), choose: report.choose, missing: report.missing })
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// A variable font has every weight its axis covers.
fn has_weight(f: &FaceRecord, w: u16) -> bool {
    match f.axes.iter().find(|a| a.tag == "wght") {
        Some(a) => (a.min..=a.max).contains(&f32::from(w)),
        None => f.weight == w,
    }
}
