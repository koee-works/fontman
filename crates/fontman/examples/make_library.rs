//! Index a folder of fonts into a library, as the app does, so the command
//! can be tried without opening the app:
//!
//! ```sh
//! cargo run -p fontman --example make_library -- <data folder> <font folder>
//! FONTMAN_DATA_DIR=<data folder> cargo run -p fontman -- search
//! ```

use font_core::{db::Index, scan, Paths};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(data), Some(fonts)) = (args.next(), args.next()) else {
        eprintln!("usage: make_library <data folder> <font folder>");
        std::process::exit(2);
    };
    std::fs::create_dir_all(&data).expect("create the data folder");
    let fonts = std::path::absolute(fonts).expect("font folder");
    let mut index = Index::open(&Paths::new(data).index_db).expect("open the library");
    index.add_root(&fonts).expect("add the folder");
    let report = scan::scan(&[fonts], &Default::default());
    index.upsert_faces(&report.faces).expect("index the fonts");
    println!("{} styles", report.faces.len());
}
