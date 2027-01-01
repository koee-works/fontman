//! What the user made, in one file they can keep or move: tags, collections
//! and style viewer pairings. Importing only ever adds; nothing already in
//! the library is renamed, replaced or removed.
//!
//! Styles are identified by content, so the same font file matches on any
//! computer. Their names are written too, so that a collection still finds
//! its fonts when the other computer has a different version of the file.

use crate::db::{clean_name, name_taken, now, Index, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const APP: &str = "font-manager";
pub const VERSION: u32 = 1;
/// As for a pairing saved in the app.
const MAX_PAIRING_BYTES: usize = 64 * 1024;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryData {
    pub app: String,
    pub version: u32,
    /// Unix seconds.
    #[serde(default)]
    pub exported_at: i64,
    /// One collection to give to someone, rather than a copy of a library: it
    /// arrives as a collection of its own, never mixed into one of theirs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    #[serde(default)]
    pub tags: Vec<TagData>,
    /// Your changes to tags imported from Google Fonts. The rest of those
    /// tags come from Google, on any computer.
    #[serde(default)]
    pub google_tags: Vec<GoogleTagData>,
    #[serde(default)]
    pub collections: Vec<CollectionData>,
    #[serde(default)]
    pub pairings: Vec<PairingData>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TagData {
    pub name: String,
    /// Lowercased family names.
    #[serde(default)]
    pub families: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GoogleTagData {
    /// Google's own path, such as `/Sans/Humanist`.
    pub path: String,
    pub name: String,
    /// Families you added it to.
    #[serde(default)]
    pub families: Vec<String>,
    /// Families you took it off.
    #[serde(default)]
    pub removed: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CollectionData {
    pub name: String,
    #[serde(default)]
    pub styles: Vec<StyleData>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleData {
    pub id: String,
    /// Missing for a font that wasn't in the library at the time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postscript_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PairingData {
    pub name: String,
    pub settings: serde_json::Value,
}

/// What a file held, and what it changed.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub tags: usize,
    pub collections: usize,
    pub pairings: usize,
    /// Styles in its collections that aren't in this library.
    pub missing_styles: usize,
    /// False when everything in the file was already here.
    pub changed: bool,
    /// The collection a shared file became, or already was.
    pub shared: Option<i64>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ReadError {
    #[error("That isn't a file saved from Font Manager.")]
    NotOurs,
    #[error("That file was made by a newer version of Font Manager. Update the app, then import it.")]
    Newer,
}

/// Read an exported file, checking that it is one.
pub fn read(bytes: &[u8]) -> std::result::Result<LibraryData, ReadError> {
    #[derive(Deserialize)]
    struct Head {
        app: String,
        version: u32,
    }
    // The header alone first: a newer file may not fit today's shape.
    let head: Head = serde_json::from_slice(bytes).map_err(|_| ReadError::NotOurs)?;
    if head.app != APP {
        return Err(ReadError::NotOurs);
    }
    if head.version > VERSION {
        return Err(ReadError::Newer);
    }
    serde_json::from_slice(bytes).map_err(|_| ReadError::NotOurs)
}

fn column(conn: &Connection, sql: &str, id: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map(params![id], |r| r.get(0))?;
    rows.collect()
}

impl Index {
    pub fn export_data(&self) -> Result<LibraryData> {
        let conn = self.conn();
        let named = |sql: &str| -> Result<Vec<(i64, String)>> {
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        };

        let mut tags = Vec::new();
        for (id, name) in named("SELECT id, name FROM tags WHERE google_path IS NULL ORDER BY name COLLATE NOCASE")? {
            let families = column(conn, "SELECT family FROM family_tags WHERE tag_id = ?1 ORDER BY family", id)?;
            tags.push(TagData { name, families });
        }
        let mut google_tags = Vec::new();
        for (id, path) in named("SELECT id, google_path FROM tags WHERE google_path IS NOT NULL ORDER BY google_path")? {
            let families = column(
                conn,
                "SELECT family FROM family_tags WHERE tag_id = ?1 AND source = 'user' ORDER BY family",
                id,
            )?;
            let removed = column(conn, "SELECT family FROM tag_dismissals WHERE tag_id = ?1 ORDER BY family", id)?;
            if !families.is_empty() || !removed.is_empty() {
                let name = conn.query_row("SELECT name FROM tags WHERE id = ?1", params![id], |r| r.get(0))?;
                google_tags.push(GoogleTagData { path, name, families, removed });
            }
        }

        let mut collections = Vec::new();
        for (id, name) in named("SELECT id, name FROM collections ORDER BY name COLLATE NOCASE")? {
            collections.push(CollectionData { name, styles: members(conn, id)? });
        }

        let pairings = self
            .pairings()?
            .into_iter()
            .filter_map(|p| Some(PairingData { settings: serde_json::from_str(&p.settings).ok()?, name: p.name }))
            .collect();

        Ok(LibraryData {
            app: APP.into(),
            version: VERSION,
            exported_at: now(),
            shared: false,
            tags,
            google_tags,
            collections,
            pairings,
        })
    }

    /// One collection, to give to someone. None if it's gone.
    pub fn export_collection(&self, id: i64) -> Result<Option<LibraryData>> {
        let conn = self.conn();
        let name: Option<String> =
            conn.query_row("SELECT name FROM collections WHERE id = ?1", params![id], |r| r.get(0)).optional()?;
        let Some(name) = name else { return Ok(None) };
        // A style with no name, from a file that's gone, means nothing to them.
        let styles = members(conn, id)?.into_iter().filter(|s| s.family.is_some()).collect();
        Ok(Some(LibraryData {
            app: APP.into(),
            version: VERSION,
            exported_at: now(),
            shared: true,
            collections: vec![CollectionData { name, styles }],
            ..LibraryData::default()
        }))
    }

    /// Add what `data` holds, in one transaction. A tag or collection whose
    /// name is already here gains the file's families or styles. A pairing
    /// whose name is taken by a different one is added under a new name, and so
    /// is a collection someone shared.
    pub fn import_data(&mut self, data: &LibraryData) -> Result<Imported> {
        let existing = self.pairings()?;
        let tx = self.conn().unchecked_transaction()?;
        let mut out = Imported::default();
        let mut changed = 0usize;

        for t in &data.tags {
            let Ok(name) = clean_name(&t.name) else { continue };
            let id = find_or_create(&tx, "tags", &name, &mut changed)?;
            changed += tag_families(&tx, id, &t.families)?;
            out.tags += 1;
        }
        for t in &data.google_tags {
            let here: Option<i64> = tx
                .query_row("SELECT id FROM tags WHERE google_path = ?1", params![t.path], |r| r.get(0))
                .optional()?;
            let id = match (here, clean_name(&t.name)) {
                (Some(id), _) => id,
                // Google's tags aren't imported here: keep the families you
                // chose under a tag of your own.
                (None, Ok(name)) if !t.families.is_empty() => find_or_create(&tx, "tags", &name, &mut changed)?,
                _ => continue,
            };
            changed += tag_families(&tx, id, &t.families)?;
            if here.is_some() {
                for f in &t.removed {
                    let key = crate::family::group_key(f);
                    // Unless it was put on here by hand.
                    let n = tx.execute(
                        "INSERT OR IGNORE INTO tag_dismissals (tag_id, family) SELECT ?1, ?2
                         WHERE NOT EXISTS (SELECT 1 FROM family_tags
                            WHERE tag_id = ?1 AND family = ?2 AND source = 'user')",
                        params![id, key],
                    )?;
                    if n > 0 {
                        changed += n;
                        tx.execute("DELETE FROM family_tags WHERE tag_id = ?1 AND family = ?2", params![id, key])?;
                    }
                }
            }
            out.tags += 1;
        }

        if !data.collections.is_empty() {
            let (ids, by_name) = styles_here(&tx)?;
            let find = |s: &StyleData| match ids.get(&s.id) {
                Some(id) => Some(id),
                None => style_key(s).and_then(|k| by_name.get(&k)),
            };
            let mut add = tx.prepare(
                "INSERT OR IGNORE INTO collection_members (collection_id, face_id, added_at) VALUES (?1, ?2, ?3)",
            )?;
            let mut wait = tx.prepare(
                "INSERT OR IGNORE INTO awaited_styles (collection_id, face_id, family, style, postscript_name)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let t = now();
            for c in &data.collections {
                let Ok(mut name) = clean_name(&c.name) else { continue };
                if data.shared {
                    name = name_for_shared(&tx, name, &c.styles, |s| find(s).cloned())?;
                }
                let id = find_or_create(&tx, "collections", &name, &mut changed)?;
                if data.shared {
                    out.shared = Some(id);
                }
                for s in &c.styles {
                    let face = find(s);
                    // A font that isn't here keeps its place, and shows up
                    // when it's added: see fill_awaited.
                    if face.is_none() {
                        out.missing_styles += 1;
                        if let Some(family) = s.family.as_deref().filter(|f| !f.trim().is_empty()) {
                            wait.execute(params![id, s.id, family, s.style, s.postscript_name])?;
                        }
                    }
                    changed += add.execute(params![id, face.unwrap_or(&s.id), t])?;
                }
                out.collections += 1;
            }
        }

        let mut taken: Vec<(String, serde_json::Value)> = existing
            .into_iter()
            .map(|p| (p.name.to_lowercase(), serde_json::from_str(&p.settings).unwrap_or_default()))
            .collect();
        for p in &data.pairings {
            let Ok(name) = clean_name(&p.name) else { continue };
            let json = p.settings.to_string();
            if !p.settings.is_object() || json.len() > MAX_PAIRING_BYTES {
                continue;
            }
            out.pairings += 1;
            let mut free = name.clone();
            let mut n = 2;
            let same = loop {
                match taken.iter().find(|(t, _)| *t == free.to_lowercase()) {
                    None => break false,
                    Some((_, settings)) if *settings == p.settings => break true,
                    Some(_) => {
                        free = format!("{} {n}", name.chars().take(crate::db::MAX_NAME - 8).collect::<String>());
                        n += 1;
                    }
                }
            };
            if !same {
                changed += tx.execute(
                    "INSERT INTO pairings (name, settings, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
                    params![free, json, now()],
                )?;
                taken.push((free.to_lowercase(), p.settings.clone()));
            }
        }

        tx.commit()?;
        out.changed = changed > 0;
        Ok(out)
    }
}

/// Every member of a collection, including those not in the library right now.
fn members(conn: &Connection, id: i64) -> Result<Vec<StyleData>> {
    let mut stmt = conn.prepare_cached(
        "SELECT m.face_id, coalesce(f.family, a.family), coalesce(f.subfamily, a.style),
                coalesce(f.postscript_name, a.postscript_name)
         FROM collection_members m
         LEFT JOIN faces f ON f.face_id = m.face_id
         LEFT JOIN awaited_styles a ON a.face_id = m.face_id AND a.collection_id = m.collection_id
         WHERE m.collection_id = ?1 ORDER BY m.added_at, m.face_id",
    )?;
    let rows = stmt.query_map(params![id], |r| {
        Ok(StyleData { id: r.get(0)?, family: r.get(1)?, style: r.get(2)?, postscript_name: r.get(3)? })
    })?;
    rows.collect()
}

/// A shared collection's own name, or "Name 2" when yours has that name and
/// different fonts. One that already holds all its styles is the same one,
/// opened again.
fn name_for_shared(
    conn: &Connection,
    name: String,
    styles: &[StyleData],
    here: impl Fn(&StyleData) -> Option<String>,
) -> Result<String> {
    let mut free = name.clone();
    let mut n = 2;
    loop {
        let id: Option<i64> = conn
            .query_row("SELECT id FROM collections WHERE name = ?1 COLLATE NOCASE", params![free], |r| r.get(0))
            .optional()?;
        let Some(id) = id else { return Ok(free) };
        let held: std::collections::HashSet<String> =
            column(conn, "SELECT face_id FROM collection_members WHERE collection_id = ?1", id)?.into_iter().collect();
        if styles.iter().all(|s| held.contains(&s.id) || here(s).is_some_and(|f| held.contains(&f))) {
            return Ok(free);
        }
        free = format!("{} {n}", name.chars().take(crate::db::MAX_NAME - 8).collect::<String>());
        n += 1;
    }
}

/// Put styles that have just arrived into the collections waiting for them,
/// whether from the same file or another version of it.
pub(crate) fn fill_awaited(conn: &Connection) -> Result<()> {
    let waiting: Vec<(i64, StyleData)> = {
        let mut stmt =
            conn.prepare("SELECT collection_id, face_id, family, style, postscript_name FROM awaited_styles")?;
        let rows = stmt.query_map([], |r| {
            let s = StyleData { id: r.get(1)?, family: r.get(2)?, style: r.get(3)?, postscript_name: r.get(4)? };
            Ok((r.get(0)?, s))
        })?;
        rows.collect::<Result<_>>()?
    };
    if waiting.is_empty() {
        return Ok(());
    }
    let (ids, by_name) = styles_here(conn)?;
    for (collection, s) in waiting {
        if !ids.contains(&s.id) {
            let Some(face) = style_key(&s).and_then(|k| by_name.get(&k)) else { continue };
            conn.execute(
                "INSERT OR IGNORE INTO collection_members (collection_id, face_id, added_at)
                 SELECT collection_id, ?3, added_at FROM collection_members WHERE collection_id = ?1 AND face_id = ?2",
                params![collection, s.id, face],
            )?;
            conn.execute(
                "DELETE FROM collection_members WHERE collection_id = ?1 AND face_id = ?2",
                params![collection, s.id],
            )?;
        }
        conn.execute("DELETE FROM awaited_styles WHERE collection_id = ?1 AND face_id = ?2", params![collection, s.id])?;
    }
    Ok(())
}

fn find_or_create(conn: &Connection, table: &str, name: &str, changed: &mut usize) -> Result<i64> {
    if name_taken(conn, table, name, None)? {
        return conn.query_row(
            &format!("SELECT id FROM {table} WHERE name = ?1 COLLATE NOCASE"),
            params![name],
            |r| r.get(0),
        );
    }
    *changed += conn.execute(&format!("INSERT INTO {table} (name, created_at) VALUES (?1, ?2)"), params![name, now()])?;
    Ok(conn.last_insert_rowid())
}

fn tag_families(conn: &Connection, id: i64, families: &[String]) -> Result<usize> {
    let mut stmt =
        conn.prepare_cached("INSERT OR IGNORE INTO family_tags (tag_id, family, source) VALUES (?1, ?2, 'user')")?;
    let mut n = 0;
    for f in families.iter().filter(|f| !f.trim().is_empty()) {
        n += stmt.execute(params![id, crate::family::group_key(f)])?;
    }
    Ok(n)
}

/// Family, style and PostScript name: all three, so that a collection never
/// takes in a font that only resembles the one it held.
type StyleKey = (String, String, String);

fn style_key(s: &StyleData) -> Option<StyleKey> {
    Some((s.family.as_ref()?.to_lowercase(), s.style.as_ref()?.to_lowercase(), s.postscript_name.clone()?))
}

fn styles_here(conn: &Connection) -> Result<(std::collections::HashSet<String>, HashMap<StyleKey, String>)> {
    let mut stmt = conn.prepare("SELECT face_id, family, subfamily, postscript_name FROM faces ORDER BY face_id")?;
    let rows = stmt.query_map([], |r| {
        Ok(StyleData { id: r.get(0)?, family: r.get(1)?, style: r.get(2)?, postscript_name: r.get(3)? })
    })?;
    let mut ids = std::collections::HashSet::new();
    let mut by_name = HashMap::new();
    for row in rows {
        let s = row?;
        if let Some(k) = style_key(&s) {
            by_name.entry(k).or_insert_with(|| s.id.clone());
        }
        ids.insert(s.id);
    }
    Ok((ids, by_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::GoogleTagging;
    use crate::model::FaceRecord;

    fn face(id: &str, family: &str) -> FaceRecord {
        serde_json::from_value(serde_json::json!({
            "faceId": id, "contentHash": id, "filePath": format!("/f/{id}.otf"), "faceIndex": 0,
            "fileSize": 1, "modified": 0, "postscriptName": format!("{family}-Regular"), "family": family,
            "subfamily": "Regular", "legacyFamily": family, "legacySubfamily": "Regular",
            "fullName": null, "version": null, "weight": 400, "width": 5, "italic": false,
            "oblique": false, "monospaced": false, "isVariable": false, "axes": [],
            "format": "opentype", "unitsPerEm": 1000, "glyphCount": 1, "codepointCount": 1
        }))
        .unwrap()
    }

    fn library(faces: &[FaceRecord]) -> Index {
        let mut idx = Index::open_in_memory().unwrap();
        idx.upsert_faces(faces).unwrap();
        idx
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Through the file's own format, as the app does it.
    fn carry(from: &Index) -> LibraryData {
        read(&serde_json::to_vec(&from.export_data().unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn everything_arrives_on_another_computer() {
        let mut a = library(&[face("a1", "Lora"), face("a2", "Inter")]);
        a.create_tag("Book", &s(&["Lora"])).unwrap().unwrap();
        a.create_collection("Client", &s(&["a1", "a2", "gone"])).unwrap().unwrap();
        a.save_pairing(None, "Warm", r#"{"ratio":1.25}"#).unwrap().unwrap();

        // Same Lora file, a newer Inter.
        let mut b = library(&[face("a1", "Lora"), face("b2", "Inter")]);
        let r = b.import_data(&carry(&a)).unwrap();
        assert_eq!(r, Imported { tags: 1, collections: 1, pairings: 1, missing_styles: 1, changed: true, shared: None });
        assert_eq!(b.tags().unwrap()[0].families, ["lora"]);
        let mut ids = b.collections().unwrap()[0].face_ids.clone();
        ids.sort();
        assert_eq!(ids, ["a1", "b2"]);
        assert_eq!(b.pairings().unwrap()[0].settings, r#"{"ratio":1.25}"#);

        // The font that wasn't there takes its place when it comes.
        b.upsert_faces(&[face("gone", "Later")]).unwrap();
        assert_eq!(b.collections().unwrap()[0].face_ids.len(), 3);
    }

    #[test]
    fn importing_adds_and_never_replaces() {
        let mut a = library(&[face("a1", "Lora"), face("a2", "Inter")]);
        a.create_tag("book", &s(&["Lora"])).unwrap().unwrap();
        a.create_collection("CLIENT", &s(&["a1"])).unwrap().unwrap();
        a.save_pairing(None, "Warm", r#"{"ratio":1.5}"#).unwrap().unwrap();
        let data = carry(&a);

        let mut b = library(&[face("a1", "Lora"), face("a2", "Inter")]);
        b.create_tag("Book", &s(&["Inter"])).unwrap().unwrap();
        b.create_collection("Client", &s(&["a2"])).unwrap().unwrap();
        b.save_pairing(None, "Warm", r#"{"ratio":1.25}"#).unwrap().unwrap();
        assert!(b.import_data(&data).unwrap().changed);

        let tags = b.tags().unwrap();
        assert_eq!((tags.len(), tags[0].name.as_str()), (1, "Book"));
        assert_eq!(tags[0].families, ["inter", "lora"]);
        let cols = b.collections().unwrap();
        assert_eq!((cols.len(), cols[0].name.as_str(), cols[0].face_ids.len()), (1, "Client", 2));
        let mut pairs: Vec<(String, String)> = b.pairings().unwrap().into_iter().map(|p| (p.name, p.settings)).collect();
        pairs.sort();
        assert_eq!(pairs, [("Warm".into(), r#"{"ratio":1.25}"#.into()), ("Warm 2".into(), r#"{"ratio":1.5}"#.into())]);

        // Again: nothing new.
        assert!(!b.import_data(&data).unwrap().changed);
        assert_eq!(b.pairings().unwrap().len(), 2);
    }

    #[test]
    fn only_your_changes_to_googles_tags_travel() {
        let calm = |fams: &[&str]| GoogleTagging {
            path: "/Expressive/Calm".into(),
            group: "Expressive".into(),
            name: "Calm".into(),
            families: s(fams),
        };
        let mut a = library(&[]);
        a.import_google_tags(&[calm(&["Lora", "Inter"])]).unwrap();
        let id = a.tags().unwrap()[0].id;
        a.set_tag_families(id, &s(&["Inter"]), false).unwrap();
        a.set_tag_families(id, &s(&["Mine"]), true).unwrap();
        let data = carry(&a);
        assert!(data.tags.is_empty());

        // Where Google's tags are imported too.
        let mut b = library(&[]);
        b.import_google_tags(&[calm(&["Lora", "Inter"])]).unwrap();
        b.import_data(&data).unwrap();
        assert_eq!(b.tags().unwrap()[0].families, ["lora", "mine"]);
        b.import_google_tags(&[calm(&["Lora", "Inter"])]).unwrap();
        assert_eq!(b.tags().unwrap()[0].families, ["lora", "mine"], "and it stays off");

        // Where they aren't, your own choice becomes your own tag.
        let mut c = library(&[]);
        c.import_data(&data).unwrap();
        let tags = c.tags().unwrap();
        assert_eq!((tags[0].source.as_str(), tags[0].families.as_slice()), ("user", &s(&["mine"])[..]));
    }

    fn give(from: &Index, name: &str) -> LibraryData {
        let id = from.collections().unwrap().iter().find(|c| c.name == name).unwrap().id;
        read(&serde_json::to_vec(&from.export_collection(id).unwrap().unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn a_shared_collection_arrives_on_its_own() {
        let mut a = library(&[face("a1", "Lora"), face("a2", "Inter")]);
        a.create_tag("Book", &s(&["Lora"])).unwrap().unwrap();
        a.create_collection("Client", &s(&["a1", "a2", "nameless"])).unwrap().unwrap();
        a.create_collection("Private", &s(&["a1"])).unwrap().unwrap();
        let data = give(&a, "Client");
        assert!(data.tags.is_empty() && data.pairings.is_empty(), "only what was shared");
        assert_eq!((data.collections.len(), data.collections[0].styles.len()), (1, 2));

        // They have a Client of their own, and only one of the fonts.
        let mut b = library(&[face("a1", "Lora"), face("b9", "Other")]);
        b.create_collection("client", &s(&["b9"])).unwrap().unwrap();
        let r = b.import_data(&data).unwrap();
        assert_eq!((r.missing_styles, r.changed), (1, true));
        let cols = b.collections().unwrap();
        assert_eq!(cols[0].face_ids, ["b9"], "theirs is untouched");
        assert_eq!((cols[1].name.as_str(), r.shared), ("Client 2", Some(cols[1].id)));
        assert_eq!((cols[1].face_ids.as_slice(), cols[1].missing.as_slice()), (&s(&["a1"])[..], &s(&["Inter"])[..]));

        // Passed on again, it still names the font that isn't here.
        assert_eq!(give(&b, "Client 2").collections[0].styles.len(), 2);

        // Opening it twice makes no second copy.
        let again = b.import_data(&data).unwrap();
        assert_eq!((again.changed, again.shared, b.collections().unwrap().len()), (false, r.shared, 2));

        // Another version of the missing font takes its place.
        b.upsert_faces(&[face("b2", "Inter")]).unwrap();
        let c = &b.collections().unwrap()[1];
        assert!(c.missing.is_empty() && c.face_ids.contains(&"b2".to_string()) && c.face_ids.len() == 2);
        assert!(!b.import_data(&data).unwrap().changed);
    }

    #[test]
    fn missing_styles_can_be_forgotten() {
        let mut a = library(&[face("a1", "Lora"), face("a2", "Inter")]);
        a.create_collection("Client", &s(&["a1", "a2"])).unwrap().unwrap();
        let mut b = library(&[face("a1", "Lora")]);
        let id = b.import_data(&give(&a, "Client")).unwrap().shared.unwrap();
        b.forget_missing(id).unwrap();
        b.upsert_faces(&[face("a2", "Inter")]).unwrap();
        let c = &b.collections().unwrap()[0];
        assert_eq!((c.face_ids.as_slice(), c.missing.len()), (&s(&["a1"])[..], 0));
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read(b"{}").unwrap_err(), ReadError::NotOurs);
        assert_eq!(read(b"not json").unwrap_err(), ReadError::NotOurs);
        assert_eq!(read(br#"{"app":"other","version":1}"#).unwrap_err(), ReadError::NotOurs);
        assert_eq!(read(br#"{"app":"font-manager","version":2,"tags":7}"#).unwrap_err(), ReadError::Newer);
        assert!(read(br#"{"app":"font-manager","version":1}"#).is_ok());
    }
}
