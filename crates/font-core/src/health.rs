//! Why a face can't be shown, in terms a person can act on.
//!
//! The preview path (webview) and the measuring path (ttf-parser) fail for
//! different reasons and, before this, reported them differently or not at
//! all. Every panel now asks one question, "is this face usable, and if not,
//! why?", and gets one answer.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{sfnt, FaceRecord, FontFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthKind {
    /// The file is there and parses. A preview that still fails was refused
    /// by the webview's font engine.
    Ok,
    /// The file is no longer at its indexed path.
    Missing,
    /// The file exists but can't be read (permissions, a drive gone offline).
    Unreadable,
    /// A format the app recognises but can't preview.
    Unsupported,
    /// The file reads but isn't a usable font (truncated, corrupt).
    Damaged,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub kind: HealthKind,
    pub path: PathBuf,
    /// The nearest existing folder at or above the file, for a targeted rescan
    /// or for showing where the file was.
    pub folder: Option<PathBuf>,
    /// The underlying error, for anyone who asks; never the headline.
    pub detail: Option<String>,
}

pub fn health(face: &FaceRecord) -> Health {
    let path = face.file_path.clone();
    let folder = nearest_existing(&path);
    let done = |kind, detail: Option<String>| Health { kind, path: path.clone(), folder: folder.clone(), detail };

    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) if e.kind() == ErrorKind::NotFound => return done(HealthKind::Missing, None),
        Err(e) => return done(HealthKind::Unreadable, Some(e.to_string())),
    };
    if face.format == FontFormat::Unsupported {
        return done(HealthKind::Unsupported, None);
    }
    let bytes = match sfnt::materialize(&data, face.face_index) {
        Ok(Some(extracted)) => extracted,
        Ok(None) => data,
        Err(e) => return done(HealthKind::Damaged, Some(e.to_string())),
    };
    match ttf_parser::Face::parse(&bytes, 0) {
        Ok(_) => done(HealthKind::Ok, None),
        Err(e) => done(HealthKind::Damaged, Some(format!("{e:?}"))),
    }
}

fn nearest_existing(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find(|p| p.is_dir()).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontFormat;

    fn face(path: PathBuf, format: FontFormat) -> FaceRecord {
        FaceRecord {
            face_id: "x".into(),
            content_hash: "x".into(),
            file_path: path,
            face_index: 0,
            file_size: 0,
            modified: 0,
            postscript_name: None,
            family: "X".into(),
            subfamily: "Regular".into(),
            legacy_family: "X".into(),
            legacy_subfamily: "Regular".into(),
            full_name: None,
            version: None,
            weight: 400,
            width: 5,
            italic: false,
            oblique: false,
            monospaced: false,
            is_variable: false,
            axes: vec![],
            format,
            units_per_em: 1000,
            glyph_count: 0,
            codepoint_count: 0,
            category: None,
            scripts: Vec::new(),
            features: Vec::new(),
        }
    }

    #[test]
    fn missing_file_names_the_nearest_folder() {
        let dir = tempfile::tempdir().unwrap();
        let h = health(&face(dir.path().join("gone/deeper/x.ttf"), FontFormat::TrueType));
        assert_eq!(h.kind, HealthKind::Missing);
        assert_eq!(h.folder.as_deref(), Some(dir.path()));
    }

    #[test]
    fn garbage_is_damaged_and_unsupported_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.ttf");
        std::fs::write(&p, b"not a font at all").unwrap();
        assert_eq!(health(&face(p.clone(), FontFormat::TrueType)).kind, HealthKind::Damaged);
        assert_eq!(health(&face(p, FontFormat::Unsupported)).kind, HealthKind::Unsupported);
    }

    #[test]
    fn a_real_font_is_ok() {
        let p = PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if !p.exists() {
            return;
        }
        assert_eq!(health(&face(p, FontFormat::TrueType)).kind, HealthKind::Ok);
    }
}
