//! Noticing changes other programs make to the library.
//!
//! The `fontman` command switches fonts and edits tags in the same database
//! while the app is open. SQLite keeps a number that moves only when another
//! connection has written; checking it costs microseconds, so once a second is
//! both prompt and free.

use crate::AppState;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const EVERY: Duration = Duration::from_secs(1);

pub fn start(app: AppHandle) {
    let check = move || {
        let mut last = None;
        loop {
            // Read, then release the index before sleeping.
            let now = app.state::<AppState>().index().outside_changes();
            match now {
                Ok(v) => {
                    if last.is_some_and(|l| l != v) {
                        let _ = app.emit("library-edited", ());
                    }
                    last = Some(v);
                }
                Err(e) => tracing::warn!(error = %e, "can't check for outside changes"),
            }
            std::thread::sleep(EVERY);
        }
    };
    if let Err(e) = std::thread::Builder::new().name("outside-changes".into()).spawn(check) {
        tracing::warn!(error = %e, "outside changes won't show until a refresh");
    }
}
