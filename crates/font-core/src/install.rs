//! Bringing font files into the library: loose files and ZIP archives are
//! copied into one managed folder, a subfolder per family. The originals are
//! only ever read.

use crate::parse;
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Matches the scanner's idea of an implausible font.
const MAX_FONT_BYTES: u64 = 512 * 1024 * 1024;
/// All the fonts taken from one archive, unpacked. Stops a ZIP bomb.
const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// Files written to the managed folder.
    pub copied: usize,
    /// Fonts left alone because the library already has the same file.
    pub known: usize,
    /// Single-style files left out of an archive because its variable font
    /// already covers them.
    pub static_skipped: usize,
    /// WOFF and WOFF2 files, which the app can't use.
    pub web_fonts: usize,
    /// What couldn't be used, by file name, and why.
    pub failures: Vec<Failure>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Failure {
    pub name: String,
    pub error: String,
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| list.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Copy the fonts in `files` (fonts or ZIP archives) into `dest`.
/// `known` says whether the library already has a file with this hash.
pub fn install(files: &[PathBuf], dest: &Path, known: &dyn Fn(&str) -> bool) -> Installed {
    let mut job = Job { dest, known, seen: HashSet::new(), out: Installed::default() };
    for path in files {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let result = if has_extension(path, &["zip"]) {
            job.archive(path, &name)
        } else if parse::has_font_extension(path) {
            read_font(path).and_then(|data| job.add(&name, &data, None))
        } else if has_extension(path, &["woff", "woff2"]) {
            job.out.web_fonts += 1;
            Ok(())
        } else {
            Err("It isn't a font, a folder or a ZIP file.".into())
        };
        if let Err(error) = result {
            job.out.failures.push(Failure { name, error });
        }
    }
    job.out
}

fn read_font(path: &Path) -> Result<Vec<u8>, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FONT_BYTES {
        return Err("It's too large to be a font.".into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

struct Job<'a> {
    dest: &'a Path,
    known: &'a dyn Fn(&str) -> bool,
    /// Hashes written by this job: the same font twice in one drop.
    seen: HashSet<String>,
    out: Installed,
}

/// A variable font in an archive. Releases often put the same styles, one
/// file each, in a `static` folder beside it.
struct Variable {
    folder: PathBuf,
    family: String,
    slanted: bool,
}

impl Variable {
    /// Whether a style in that `static` folder is one this font draws. The
    /// family may say more there, such as "Inter 18pt" for Inter's.
    fn covers(&self, folder: &Path, family: &str, slanted: bool) -> bool {
        self.folder == folder
            && self.slanted == slanted
            && family
                .to_lowercase()
                .strip_prefix(&self.family.to_lowercase())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    }
}

impl Job<'_> {
    /// Check that `data` is a font and write it under its family's folder.
    /// `beside` is given for an archive's `static` files: the folder they're
    /// beside, and the archive's variable fonts.
    fn add(&mut self, name: &str, data: &[u8], beside: Option<(&Path, &[Variable])>) -> Result<(), String> {
        let hash = blake3::hash(data).to_hex().to_string();
        let faces = parse::parse_file(Path::new(name), data, &hash, data.len() as u64, 0)
            .map_err(|_| "It isn't a working font file.".to_string())?;
        let face = &faces[0];
        if let Some((dir, variable)) = beside {
            if variable.iter().any(|v| v.covers(dir, &face.family, face.italic || face.oblique)) {
                self.out.static_skipped += 1;
                return Ok(());
            }
        }
        if self.seen.contains(&hash) || (self.known)(&hash) {
            self.out.known += 1;
            return Ok(());
        }
        let dir = self.dest.join(safe_name(&face.family));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_new(&dir, &safe_name(name), data).map_err(|e| format!("Couldn't copy it: {e}"))?;
        self.seen.insert(hash);
        self.out.copied += 1;
        Ok(())
    }

    fn archive(&mut self, path: &Path, name: &str) -> Result<(), String> {
        let unreadable = |_| "It isn't a ZIP file that can be opened.".to_string();
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(unreadable)?;

        // Names only, first: what's in it, and in which order to take it.
        let mut fonts: Vec<(usize, PathBuf)> = Vec::new();
        let web_before = self.out.web_fonts;
        for i in 0..zip.len() {
            let Some(Ok(entry)) = zip.name_for_index(i) else { continue };
            // Backslashes: archives made by some Windows tools.
            let entry = PathBuf::from(entry.replace('\\', "/"));
            let base = entry.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // macOS's resource forks look like fonts and aren't.
            if base.is_empty() || base.starts_with("._") || entry.starts_with("__MACOSX") {
                continue;
            }
            if parse::has_font_extension(&entry) {
                fonts.push((i, entry));
            } else if has_extension(&entry, &["woff", "woff2"]) {
                self.out.web_fonts += 1;
            }
        }
        if fonts.is_empty() {
            return if self.out.web_fonts > web_before {
                Ok(()) // said with the other web fonts
            } else {
                Err("There are no fonts in it.".into())
            };
        }
        // Variable fonts before the static copies of them.
        fonts.sort_by_key(|(_, p)| static_parent(p).is_some());

        let mut variable = Vec::<Variable>::new();
        let mut budget = MAX_ARCHIVE_BYTES;
        for (i, entry) in fonts {
            let base = entry.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let fail = |error: String| Failure { name: format!("{base} in {name}"), error };
            let limit = MAX_FONT_BYTES.min(budget);
            let mut data = Vec::new();
            // Counted as it unpacks: the size an archive states can be false.
            let read = match zip.by_index(i) {
                Ok(f) => f.take(limit + 1).read_to_end(&mut data).map_err(|e| e.to_string()),
                Err(zip::result::ZipError::UnsupportedArchive(why)) if why.to_lowercase().contains("password") => {
                    return Err("It needs a password. Unzip it first, then add the fonts.".into());
                }
                Err(e) => Err(e.to_string()),
            };
            if data.len() as u64 > limit {
                return Err("It unpacks to more than the app will read.".into());
            }
            budget -= data.len() as u64;
            if let Err(e) = read {
                self.out.failures.push(fail(format!("Couldn't unpack it: {e}")));
                continue;
            }
            let parent = static_parent(&entry);
            if parent.is_none() {
                let faces = parse::parse_file(&entry, &data, "", 0, 0).unwrap_or_default();
                if let Some(f) = faces.into_iter().find(|f| f.is_variable) {
                    variable.push(Variable {
                        folder: entry.parent().unwrap_or(Path::new("")).to_path_buf(),
                        slanted: f.italic || f.oblique,
                        family: f.family,
                    });
                }
            }
            let beside = parent.as_deref().map(|dir| (dir, variable.as_slice()));
            if let Err(e) = self.add(&base, &data, beside) {
                self.out.failures.push(fail(e));
            }
        }
        Ok(())
    }
}

/// For `Inter/static/Inter-Bold.ttf`, `Inter`: the folder holding `static`.
fn static_parent(entry: &Path) -> Option<PathBuf> {
    entry
        .ancestors()
        .skip(1)
        .find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("static")))
        .map(|a| a.parent().unwrap_or(Path::new("")).to_path_buf())
}

/// A file or folder name every system accepts. Only ever one path component,
/// so nothing an archive calls its files can lead outside the folder.
fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let (stem, ext) = match cleaned.rsplit_once('.') {
        Some((s, e)) if parse::has_font_extension(Path::new(&cleaned)) => (s, format!(".{e}")),
        _ => (cleaned.as_str(), String::new()),
    };
    let stem: String = stem.chars().take(80).collect();
    let stem = stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let device = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.ends_with(|c: char| c.is_ascii_digit()));
    match stem {
        "" => format!("font{ext}"),
        s if reserved => format!("_{s}{ext}"),
        s => format!("{s}{ext}"),
    }
}

/// Write `data` as `name`, or `name 2` and so on when another font has that
/// name. A file that already holds the same bytes is left as it is.
fn write_new(dir: &Path, name: &str, data: &[u8]) -> std::io::Result<()> {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "ttf"));
    let mut path = dir.join(name);
    let mut n = 2;
    while path.exists() {
        if std::fs::read(&path).is_ok_and(|old| old == data) {
            return Ok(());
        }
        path = dir.join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    // Whole or not at all: the folder watcher may be looking.
    let part = path.with_extension("part");
    std::fs::write(&part, data)?;
    std::fs::rename(&part, &path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A real font to copy about; None where the machine has none.
    fn sample() -> Option<Vec<u8>> {
        crate::scan::default_roots().iter().flat_map(|r| walkdir::WalkDir::new(r).into_iter().flatten()).find_map(|e| {
            let data = has_extension(e.path(), &["ttf"]).then(|| std::fs::read(e.path()).ok())??;
            parse::parse_file(e.path(), &data, "", 0, 0).is_ok().then_some(data)
        })
    }

    fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = walkdir::WalkDir::new(dir)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .map(|e| e.path().strip_prefix(dir).unwrap().to_path_buf())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn names_stay_inside_the_folder() {
        assert_eq!(safe_name("../../etc/x.ttf"), "-..-etc-x.ttf");
        assert_eq!(safe_name("A/B: C"), "A-B- C");
        assert_eq!(safe_name("con.ttf"), "_con.ttf");
        assert_eq!(safe_name("COM1"), "_COM1");
        assert_eq!(safe_name(".."), "font");
        assert_eq!(safe_name("Söhne Mono"), "Söhne Mono");
    }

    #[test]
    fn static_folders_are_recognised() {
        assert_eq!(static_parent(Path::new("Inter/static/Inter-Bold.ttf")), Some("Inter".into()));
        assert_eq!(static_parent(Path::new("static/18pt/Inter-Bold.ttf")), Some("".into()));
        assert_eq!(static_parent(Path::new("Inter/Inter[wght].ttf")), None);
    }

    #[test]
    fn a_variable_font_covers_only_its_own_static_styles() {
        let v = Variable { folder: "Inter".into(), family: "Inter".into(), slanted: false };
        assert!(v.covers(Path::new("Inter"), "Inter", false));
        assert!(v.covers(Path::new("Inter"), "Inter 18pt", false));
        assert!(!v.covers(Path::new("Inter"), "Inter", true), "it can't draw the italics");
        assert!(!v.covers(Path::new("Inter"), "Interstate", false));
        assert!(!v.covers(Path::new("Other"), "Inter", false));
    }

    #[test]
    fn what_isnt_a_font_is_reported_and_nothing_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from");
        let dest = dir.path().join("dest");
        std::fs::create_dir(&from).unwrap();
        for n in ["notes.txt", "fake.ttf", "fake.zip", "web.woff2"] {
            std::fs::write(from.join(n), b"not a font").unwrap();
        }
        zip_of(&from.join("empty.zip"), &[("readme.txt", b"hi")]);
        let paths: Vec<PathBuf> =
            ["notes.txt", "fake.ttf", "fake.zip", "web.woff2", "empty.zip"].iter().map(|n| from.join(n)).collect();
        let r = install(&paths, &dest, &|_| false);
        assert_eq!((r.copied, r.web_fonts), (0, 1));
        let failed: Vec<&str> = r.failures.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(failed, ["notes.txt", "fake.ttf", "fake.zip", "empty.zip"]);
        assert!(files(&dest).is_empty());
    }

    #[test]
    fn fonts_come_out_of_archives_once_each() {
        let Some(font) = sample() else { return };
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("dest");
        let zip = dir.path().join("fonts.zip");
        zip_of(
            &zip,
            &[
                ("Family/../../A.ttf", &font),
                ("__MACOSX/Family/._A.ttf", b"fork"),
                ("Family/Copy.ttf", &font),
                ("Family/Broken.ttf", b"no"),
                ("Family/OFL.txt", b"licence"),
            ],
        );
        let r = install(std::slice::from_ref(&zip), &dest, &|_| false);
        assert_eq!((r.copied, r.known), (1, 1), "{r:?}");
        assert_eq!(r.failures.len(), 1);
        assert_eq!(r.failures[0].name, "Broken.ttf in fonts.zip");
        let written = files(&dest);
        assert_eq!(written.len(), 1);
        assert!(written[0].ends_with("A.ttf"));
        assert!(files(dir.path()).iter().all(|p| p.starts_with("dest") || p == Path::new("fonts.zip")));

        let again = install(&[zip], &dest, &|_| true);
        assert_eq!((again.copied, again.known), (0, 2));
    }

    #[test]
    fn a_taken_name_gets_a_number_and_the_old_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        write_new(dir.path(), "A.ttf", b"one").unwrap();
        write_new(dir.path(), "A.ttf", b"two").unwrap();
        write_new(dir.path(), "A.ttf", b"one").unwrap();
        assert_eq!(files(dir.path()), [PathBuf::from("A 2.ttf"), "A.ttf".into()]);
        assert_eq!(std::fs::read(dir.path().join("A.ttf")).unwrap(), b"one");
    }
}
