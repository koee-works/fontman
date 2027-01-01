//! Finding the styles a name asks for.
//!
//! Names come from people ("Inter Bold"), from design documents (PostScript
//! names such as "Inter-Bold", or full names) and from AI tools. A document
//! set in the wrong font is worse than one with a font missing, so only the
//! same name counts as a match; anything merely close is offered as a
//! suggestion and never picked.

use crate::model::FaceRecord;
use serde::Serialize;
use std::collections::HashSet;

/// How a name was understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchedBy {
    Id,
    PostscriptName,
    FullName,
    FamilyAndStyle,
    /// The name is a family's, so it asks for every style in it.
    Family,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Match<'a> {
    /// One style, or a whole family.
    Found { by: MatchedBy, faces: Vec<&'a FaceRecord> },
    /// Different files answer to this one name, and none is in use already.
    Several(Vec<&'a FaceRecord>),
    /// Nothing has this name. The closest names, best first, may be empty.
    Missing(Vec<&'a FaceRecord>),
}

/// Shortest start of a style's id that's accepted in place of a name.
const MIN_ID: usize = 8;
const SUGGESTIONS: usize = 3;

/// Lowercased, without spaces or punctuation: apps write the same name as
/// "Source Sans 3 Bold", "SourceSans3-Bold" and "Source Sans 3-Bold".
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Find `name` in the library. `on` holds the ids of styles in use (switched
/// on, or installed), which settle a tie between files with the same name.
pub fn find<'a>(faces: &'a [FaceRecord], on: &HashSet<String>, name: &str) -> Match<'a> {
    let name = name.trim();
    let key = squash(name);
    if key.is_empty() {
        return Match::Missing(Vec::new());
    }

    if name.len() >= MIN_ID && name.bytes().all(|b| b.is_ascii_hexdigit()) {
        let lower = name.to_ascii_lowercase();
        let hits: Vec<_> = faces.iter().filter(|f| f.face_id.starts_with(&lower)).collect();
        if hits.len() == 1 {
            return Match::Found { by: MatchedBy::Id, faces: hits };
        }
    }

    let lower = name.to_lowercase();
    let style_name = |f: &FaceRecord| format!("{} {}", f.family, f.subfamily);
    let legacy_name = |f: &FaceRecord| format!("{} {}", f.legacy_family, f.legacy_subfamily);
    let family = |same: &dyn Fn(&str) -> bool| -> Vec<&'a FaceRecord> {
        faces.iter().filter(|f| same(&f.family)).collect()
    };
    // Old-style family names only after every other reading fails.
    let one = |by: MatchedBy, legacy: bool, same: &dyn Fn(&str) -> bool| -> Option<Match<'a>> {
        let hits: Vec<_> = faces
            .iter()
            .filter(|f| match by {
                MatchedBy::PostscriptName => f.postscript_name.as_deref().is_some_and(same),
                MatchedBy::FullName => f.full_name.as_deref().is_some_and(same),
                _ if legacy => same(&legacy_name(f)),
                _ => same(&style_name(f)),
            })
            .collect();
        pick(hits, on).map(|m| match m {
            Ok(f) => Match::Found { by, faces: vec![f] },
            Err(several) => Match::Several(several),
        })
    };

    // The name as written first, then however it's spaced and punctuated. A
    // family comes before a full name because a regular style's full name is
    // often just the family's, and "Inter" should mean all of Inter.
    let exactly = |s: &str| s.to_lowercase() == lower;
    let loosely = |s: &str| squash(s) == key;
    for same in [&exactly as &dyn Fn(&str) -> bool, &loosely] {
        if let Some(m) = one(MatchedBy::PostscriptName, false, same) {
            // Same again for PostScript names: some fonts use the bare family.
            let whole = family(same);
            if whole.len() > 1 {
                return Match::Found { by: MatchedBy::Family, faces: whole };
            }
            return m;
        }
        let whole = family(same);
        if !whole.is_empty() {
            return Match::Found { by: MatchedBy::Family, faces: whole };
        }
        for (by, legacy) in
            [(MatchedBy::FullName, false), (MatchedBy::FamilyAndStyle, false), (MatchedBy::FamilyAndStyle, true)]
        {
            if let Some(m) = one(by, legacy, same) {
                return m;
            }
        }
    }
    Match::Missing(close(faces, &key))
}

/// The one style `hits` means, or all of them when that isn't clear.
fn pick<'a>(hits: Vec<&'a FaceRecord>, on: &HashSet<String>) -> Option<Result<&'a FaceRecord, Vec<&'a FaceRecord>>> {
    match hits.as_slice() {
        [] => None,
        [f] => Some(Ok(f)),
        _ => {
            let in_use: Vec<_> = hits.iter().filter(|f| on.contains(&f.face_id)).collect();
            Some(match in_use.as_slice() {
                [f, ..] => Ok(f),
                [] => Err(hits),
            })
        }
    }
}

/// Styles whose names are nearly `key`: a typo, or the same family without
/// that style. One per name, best first.
fn close<'a>(faces: &'a [FaceRecord], key: &str) -> Vec<&'a FaceRecord> {
    let len = key.chars().count();
    let allowed = (len / 4).clamp(1, 4);
    let mut near: Vec<(usize, u32, &FaceRecord, String)> = Vec::new();
    for f in faces {
        let full = squash(&format!("{}{}", f.family, f.subfamily));
        let fam = squash(&f.family);
        let mut best = distance(&full, key, allowed);
        if let Some(d) = distance(&fam, key, allowed) {
            best = Some(best.map_or(d, |b| b.min(d)));
        }
        // "Inter Hairline" when the library has Inter, without a Hairline.
        if best.is_none() && fam.chars().count() >= 4 && key.starts_with(&fam) {
            best = Some(allowed + 1);
        }
        if let Some(d) = best {
            near.push((d, u32::from(f.weight.abs_diff(400)) + u32::from(f.italic), f, full));
        }
    }
    near.sort_by(|a, b| (a.0, a.1, &a.3).cmp(&(b.0, b.1, &b.3)));
    let mut seen = HashSet::new();
    near.retain(|(.., name)| seen.insert(name.clone()));
    near.into_iter().take(SUGGESTIONS).map(|(_, _, f, _)| f).collect()
}

/// Edits between two strings, or None when it's more than `max`.
fn distance(a: &str, b: &str, max: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(diagonal + 1);
        }
        if row.iter().min().is_some_and(|m| *m > max) {
            return None;
        }
    }
    row.last().copied().filter(|d| *d <= max)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn face(family: &str, style: &str) -> FaceRecord {
        let ps = format!("{}-{}", family.replace(' ', ""), style.replace(' ', ""));
        let id = blake3::hash(ps.as_bytes()).to_hex().to_string();
        serde_json::from_value(serde_json::json!({
            "faceId": id, "contentHash": id, "filePath": format!("/lib/{ps}.otf"), "faceIndex": 0,
            "fileSize": 1, "modified": 0, "postscriptName": ps, "family": family,
            "subfamily": style, "legacyFamily": family, "legacySubfamily": "Regular",
            "fullName": if style == "Regular" { family.to_string() } else { format!("{family} {style}") },
            "version": null, "weight": if style.contains("Bold") { 700 } else { 400 }, "width": 5,
            "italic": style.contains("Italic"), "oblique": false, "monospaced": false,
            "isVariable": false, "axes": [], "format": "opentype", "unitsPerEm": 1000,
            "glyphCount": 1, "codepointCount": 1, "category": null, "scripts": [], "features": []
        }))
        .unwrap()
    }

    fn library() -> Vec<FaceRecord> {
        vec![
            face("Inter", "Regular"),
            face("Inter", "Bold"),
            face("Inter", "Bold Italic"),
            face("Inter Tight", "Bold"),
            face("Source Sans 3", "Bold"),
        ]
    }

    fn found(name: &str) -> Vec<String> {
        let lib = library();
        match find(&lib, &HashSet::new(), name) {
            Match::Found { faces, .. } => faces.iter().map(|f| f.postscript_name.clone().unwrap()).collect(),
            other => panic!("{name}: {other:?}"),
        }
    }

    #[test]
    fn the_names_apps_use_all_find_the_style() {
        for n in ["Inter-Bold", "inter bold", "Inter Bold", " InterBold ", "INTER-BOLD"] {
            assert_eq!(found(n), ["Inter-Bold"], "{n}");
        }
        for n in ["SourceSans3-Bold", "Source Sans 3 Bold", "Source Sans 3-Bold"] {
            assert_eq!(found(n), ["SourceSans3-Bold"], "{n}");
        }
    }

    #[test]
    fn a_family_name_means_every_style_of_that_family_only() {
        assert_eq!(found("Inter"), ["Inter-Regular", "Inter-Bold", "Inter-BoldItalic"]);
        assert_eq!(found("inter tight"), ["InterTight-Bold"]);
        assert_eq!(found("Inter Regular"), ["Inter-Regular"]);
    }

    #[test]
    fn close_names_are_suggested_never_picked() {
        let lib = library();
        let missing = |n: &str| match find(&lib, &HashSet::new(), n) {
            Match::Missing(near) => near.iter().map(|f| f.postscript_name.clone().unwrap()).collect::<Vec<_>>(),
            other => panic!("{n}: {other:?}"),
        };
        assert_eq!(missing("Intre Bold")[0], "Inter-Bold");
        assert!(missing("Inter Hairline").contains(&"Inter-Regular".to_string()));
        assert!(missing("Helvetica Neue").is_empty());
        assert!(missing("  ").is_empty());
        assert!(missing("--").is_empty());
    }

    #[test]
    fn two_files_with_one_name_need_a_choice_unless_one_is_on() {
        let mut lib = library();
        let mut other = face("Inter", "Bold");
        other.face_id = "f".repeat(64);
        lib.push(other);
        assert!(matches!(find(&lib, &HashSet::new(), "Inter-Bold"), Match::Several(v) if v.len() == 2));
        let on = HashSet::from(["f".repeat(64)]);
        assert!(matches!(find(&lib, &on, "Inter-Bold"),
            Match::Found { faces, .. } if faces.len() == 1 && faces[0].face_id.starts_with('f')));
        assert!(matches!(find(&lib, &HashSet::new(), "ffffffff"),
            Match::Found { by: MatchedBy::Id, .. }));
    }

    #[test]
    fn distance_counts_edits() {
        assert_eq!(distance("inter", "inter", 2), Some(0));
        assert_eq!(distance("inter", "intre", 2), Some(2));
        assert_eq!(distance("inter", "roboto", 2), None);
    }
}
