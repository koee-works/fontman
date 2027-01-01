//! What a typeface is like: its category, the writing systems it covers and
//! the OpenType features it offers. Read once, when a file is indexed, so the
//! library can be filtered by them without opening every font again.

use ttf_parser::Face;

/// Raise this when the rules below change: files indexed under an older
/// number are read again at the next scan.
pub const VERSION: u32 = 1;

/// The categories, named as Google Fonts names them, so that the library and
/// the catalog agree. `symbols` is ours: Google lists icon fonts apart.
pub const SERIF: &str = "serif";
pub const SANS: &str = "sans-serif";
pub const DISPLAY: &str = "display";
pub const HANDWRITING: &str = "handwriting";
pub const MONOSPACE: &str = "monospace";
pub const SYMBOLS: &str = "symbols";

/// The font's category, or None when nothing in it says.
///
/// Fonts describe themselves badly: the PANOSE and family class fields are
/// often empty or left over from another font. So, in order of trust: Google's
/// own category for the families it lists, the fixed-pitch flag, words in the
/// name, PANOSE, the family class, and finally the shapes, by looking for
/// serifs at the foot of a capital T.
pub fn category(face: &Face, family: &str) -> Option<&'static str> {
    let os2 = face.raw_face().table(ttf_parser::Tag::from_bytes(b"OS/2"));
    let panose = os2.and_then(|t| t.get(32..42));
    let class = os2.and_then(|t| t.get(30)).copied().unwrap_or(0);
    let letters = ['A', 'H', 'a', 'n'].iter().all(|&c| has(face, c));
    let words = by_name(family);

    if words == Some(SYMBOLS) || (!letters && (class == 12 || panose.is_some_and(|p| p[0] == 5))) {
        return Some(SYMBOLS);
    }
    if let Some(listed) = by_google(family) {
        return Some(listed);
    }
    if face.is_monospaced() || words == Some(MONOSPACE) {
        return Some(MONOSPACE);
    }
    words
        .or_else(|| panose.and_then(by_panose))
        .or(match class {
            1..=5 | 7 => Some(SERIF),
            8 => Some(SANS),
            9 => Some(DISPLAY),
            10 => Some(HANDWRITING),
            _ => None,
        })
        .or_else(|| by_shape(face))
}

/// Google Fonts' category for a family it lists. Display and handwriting
/// fonts rarely say that they are, so this is the only sure way to tell.
/// Rebuild the list with scripts/google-categories.py.
fn by_google(family: &str) -> Option<&'static str> {
    use std::{collections::HashMap, sync::OnceLock};
    static LIST: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let list = LIST.get_or_init(|| {
        let mut kind = "";
        let mut out = HashMap::new();
        for line in include_str!("google-categories.txt").lines() {
            match line.strip_prefix("# ") {
                Some(k) => kind = k,
                None => {
                    out.insert(line, kind);
                }
            }
        }
        out
    });
    list.get(family.to_lowercase().as_str()).copied()
}

/// Whether Google Fonts lists a family of this name.
pub fn on_google(family: &str) -> bool {
    by_google(family).is_some()
}

fn by_name(family: &str) -> Option<&'static str> {
    let lower = family.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    let any = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if any(&["icons", "icon", "emoji", "symbols", "symbol", "dingbats", "wingdings", "webdings"]) {
        Some(SYMBOLS)
    } else if any(&["mono", "monospace", "monospaced"]) {
        Some(MONOSPACE)
    } else if any(&["script", "handwriting", "handwritten", "hand", "brush", "calligraphy"]) {
        Some(HANDWRITING)
    } else if any(&["sans", "grotesk", "grotesque", "grotesc"]) {
        // Before serif: "Sans Serif" is a sans.
        Some(SANS)
    } else if any(&["serif", "slab", "antiqua"]) {
        Some(SERIF)
    } else {
        None
    }
}

fn by_panose(p: &[u8]) -> Option<&'static str> {
    match (p[0], p[1]) {
        (2, 2..=10) => Some(SERIF),
        (2, 11..=15) => Some(SANS),
        (3, _) => Some(HANDWRITING),
        (4, _) => Some(DISPLAY),
        _ => None,
    }
}

/// Serif or sans from the foot of a capital T: a serif there is much wider
/// than the stem above it.
fn by_shape(face: &Face) -> Option<&'static str> {
    let glyph = face.glyph_index('T')?;
    let mut flat = Flat::default();
    let bbox = face.outline_glyph(glyph, &mut flat)?;
    let height = f32::from(bbox.y_max) - f32::from(bbox.y_min);
    let at = |share: f32| flat.width_at(f32::from(bbox.y_min) + height * share);
    let (foot, stem) = (at(0.015)?, at(0.4)?);
    (stem > 0.0).then(|| if foot / stem > 1.4 { SERIF } else { SANS })
}

/// An outline as straight segments.
#[derive(Default)]
struct Flat {
    segments: Vec<[(f32, f32); 2]>,
    start: (f32, f32),
    last: (f32, f32),
}

impl Flat {
    fn to(&mut self, p: (f32, f32)) {
        self.segments.push([self.last, p]);
        self.last = p;
    }

    /// From the leftmost to the rightmost edge crossing this height.
    fn width_at(&self, y: f32) -> Option<f32> {
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for [(x0, y0), (x1, y1)] in &self.segments {
            if (*y0 <= y) != (*y1 <= y) {
                let x = x0 + (y - y0) / (y1 - y0) * (x1 - x0);
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        (hi > lo).then_some(hi - lo)
    }
}

impl ttf_parser::OutlineBuilder for Flat {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = (x, y);
        self.last = (x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to((x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32| u * u * a + 2.0 * u * t * b + t * t * c;
            self.to((f(x0, x1, x), f(y0, y1, y)));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            self.to((f(x0, x1, x2, x), f(y0, y1, y2, y)));
        }
    }
    fn close(&mut self) {
        self.to(self.start);
    }
}

fn has(face: &Face, c: char) -> bool {
    face.glyph_index(c).is_some()
}

/// Writing systems, by Google's subset names, each with characters that a
/// font made for it has. A font counts when it has all of them, so a Latin
/// font with a stray π or Ω isn't called Greek.
const SCRIPTS: &[(&str, &str)] = &[
    ("latin", "AQZaqz"),
    ("latin-ext", "ĀąČĐęğŁńőřşŽ"),
    ("vietnamese", "ĂăĐđƠơƯưẠấềỗựỳ"),
    ("cyrillic", "АБЖЩЯабжщыэюя"),
    ("cyrillic-ext", "ҐғҚңӘөҮһ"),
    ("greek", "ΑΓΔΘΛΞΣΨΩαβγλξςψω"),
    ("greek-ext", "ἀἐἠὁὖὦᾶῆ"),
    ("arabic", "ابجدسعفقكلمنهوي"),
    ("hebrew", "אבגדהושםמן"),
    ("devanagari", "अआकखगतनमरसहािी"),
    ("bengali", "অআকখগতনমরসহাি"),
    ("gurmukhi", "ਅਆਕਖਗਤਨਮਰਸਹਾਿ"),
    ("gujarati", "અઆકખગતનમરસહાિ"),
    ("oriya", "ଅଆକଖଗତନମରସହାି"),
    ("tamil", "அஆகஙசதநமரலாி"),
    ("telugu", "అఆకఖగతనమరసహాి"),
    ("kannada", "ಅಆಕಖಗತನಮರಸಹಾಿ"),
    ("malayalam", "അആകഖഗതനമരസഹാി"),
    ("sinhala", "අආකගතනමරසහාි"),
    ("thai", "กขคงจตนมรสหอาิ"),
    ("lao", "ກຂຄງຈຕນມຣສຫອາິ"),
    ("khmer", "កខគងចតនមរសហាិ"),
    ("myanmar", "ကခဂငစတနမရသဟာိ"),
    ("tibetan", "ཀཁགངཅཏནམརསཧིུ"),
    ("georgian", "აბგდევზთილმნ"),
    ("armenian", "ԱԲԳԴաբգդեզ"),
    ("ethiopic", "ሀለመረሰበተነአከ"),
    ("korean", "가나다라마한글힣"),
    ("japanese", "あいうのんアイウン日本語"),
    // Characters only one of the two standards uses.
    ("chinese-simplified", "国这说对会们爱龙"),
    ("chinese-traditional", "國這說對會們愛龍"),
    ("math", "∀∃∈∑∫√∞⊂⊕⟨"),
];

/// Every writing system [`scripts`] can report.
pub fn script_ids() -> impl Iterator<Item = &'static str> {
    SCRIPTS.iter().map(|(id, _)| *id)
}

/// The writing systems a face covers.
pub fn scripts(face: &Face) -> Vec<String> {
    SCRIPTS
        .iter()
        .filter(|(_, sample)| sample.chars().all(|c| has(face, c)))
        .map(|(id, _)| id.to_string())
        .collect()
}

/// The tags of a face's OpenType features, in order. Which of them are worth
/// offering as filters, and their names, are the interface's business.
pub fn features(face: &Face) -> Vec<String> {
    crate::features::feature_list(face).into_iter().map(|f| f.tag).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_what_a_family_is() {
        assert_eq!(by_name("Open Sans"), Some(SANS));
        assert_eq!(by_name("MS Sans Serif"), Some(SANS));
        assert_eq!(by_name("Noto Serif Display"), Some(SERIF));
        assert_eq!(by_name("Roboto Slab"), Some(SERIF));
        assert_eq!(by_name("IBM Plex Mono"), Some(MONOSPACE));
        assert_eq!(by_name("Dancing Script"), Some(HANDWRITING));
        assert_eq!(by_name("Material Icons"), Some(SYMBOLS));
        assert_eq!(by_name("Monotype Sansation"), None, "whole words only");
    }

    #[test]
    fn google_families_have_googles_category() {
        assert_eq!(by_google("Lobster"), Some(DISPLAY));
        assert_eq!(by_google("playfair display"), Some(SERIF));
        assert_eq!(by_google("Pacifico"), Some(HANDWRITING));
        assert_eq!(by_google("Helvetica Neue"), None);
        assert!(on_google("Anek Tamil") && !on_google("Helvetica Neue"));
    }

    #[test]
    fn empty_panose_says_nothing() {
        assert_eq!(by_panose(&[0; 10]), None);
        assert_eq!(by_panose(&[2, 0, 5, 3, 0, 0, 0, 0, 0, 0]), None, "text, but of no stated kind");
        assert_eq!(by_panose(&[2, 2, 6, 3, 5, 4, 5, 2, 3, 4]), Some(SERIF));
        assert_eq!(by_panose(&[2, 11, 6, 4, 2, 2, 2, 2, 2, 4]), Some(SANS));
    }

    #[test]
    fn widths_are_measured_across_the_outline() {
        use ttf_parser::OutlineBuilder;
        // A T with a slab foot: stem 100 wide, foot 300 wide and 50 high.
        let mut f = Flat::default();
        f.move_to(0.0, 0.0);
        for (x, y) in [(300.0, 0.0), (300.0, 50.0), (200.0, 50.0), (200.0, 700.0), (100.0, 700.0), (100.0, 50.0), (0.0, 50.0)] {
            f.line_to(x, y);
        }
        f.close();
        assert_eq!(f.width_at(10.0), Some(300.0));
        assert_eq!(f.width_at(300.0), Some(100.0));
        assert_eq!(f.width_at(900.0), None);
    }
}
