//! Switching fonts on and off, for every program that does it.
//!
//! The app and the `fontman` command share one library and one set of fonts
//! registered with the OS, and can run at the same time. Each change here
//! reads the ledger, calls the OS and writes the ledger back; a second program
//! in the middle of that could register a font the first is removing, or have
//! its new font swept up as crash debris by the app's startup check. So all of
//! it happens under one lock file, held for as long as a change takes.

use crate::activate::{ActivationHandle, ActivationService, FontActivator};
use crate::db::Index;
use crate::model::FaceRecord;
use crate::Paths;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long to wait for another program to finish before giving up. Switching
/// a large collection takes seconds, so this is generous.
const WAIT: Duration = Duration::from_secs(20);

#[derive(Debug, thiserror::Error)]
pub enum SwitchError {
    #[error("{0}")]
    Db(#[from] crate::db::DbError),
    #[error("Another program is still changing fonts. Try again in a moment.")]
    Busy,
    #[error("Can't use the lock file {path}: {error}")]
    Lock { path: PathBuf, error: std::io::Error },
}

/// What happened to one style.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switched {
    pub id: String,
    pub ok: bool,
    pub error: Option<String>,
}

impl Switched {
    fn from(id: String, outcome: Result<(), String>) -> Self {
        Self { id, ok: outcome.is_ok(), error: outcome.err() }
    }
}

pub struct Switcher<A: FontActivator> {
    activation: ActivationService<A>,
    /// Folders the OS manages. Faces under these can be previewed but never
    /// switched: there is no way to turn off a system font.
    installed_roots: Vec<PathBuf>,
    lock: PathBuf,
}

/// Held while fonts are being switched. Released when dropped, or by the OS
/// if the program dies.
struct Turn(#[allow(dead_code)] File);

fn index(m: &Mutex<Index>) -> MutexGuard<'_, Index> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<A: FontActivator> Switcher<A> {
    pub fn new(activator: A, paths: &Paths, installed_roots: Vec<PathBuf>) -> std::io::Result<Self> {
        Ok(Self {
            activation: ActivationService::new(activator, paths.font_cache.clone())?,
            installed_roots,
            lock: paths.switch_lock.clone(),
        })
    }

    pub fn installed_roots(&self) -> &[PathBuf] {
        &self.installed_roots
    }

    /// Is this file in a folder the OS manages?
    pub fn is_installed(&self, path: &Path) -> bool {
        self.installed_roots.iter().any(|r| path.starts_with(r))
    }

    fn take_turn(&self, wait: Duration) -> Result<Turn, SwitchError> {
        let failed = |error| SwitchError::Lock { path: self.lock.clone(), error };
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&self.lock)
            .map_err(failed)?;
        let began = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Turn(file)),
                Err(TryLockError::WouldBlock) if began.elapsed() < wait => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(TryLockError::WouldBlock) => return Err(SwitchError::Busy),
                Err(TryLockError::Error(e)) => return Err(failed(e)),
            }
        }
    }

    /// Activate or deactivate library faces, recording each in the ledger.
    /// Styles already as asked are left alone and reported as done.
    pub fn set_active(
        &self,
        idx: &Mutex<Index>,
        ids: &[String],
        active: bool,
    ) -> Result<Vec<Switched>, SwitchError> {
        let _turn = self.take_turn(WAIT)?;
        let mut results = Vec::with_capacity(ids.len());
        let mut faces: Vec<FaceRecord> = Vec::new();
        let ledger: HashMap<String, ActivationHandle> = {
            let idx = index(idx);
            for id in ids {
                let refused = match idx.face(id)? {
                    Some(f) if self.is_installed(&f.file_path) => {
                        "installed by the system; it cannot be toggled here"
                    }
                    Some(f) => {
                        faces.push(f);
                        continue;
                    }
                    None => "face is no longer in the library",
                };
                results.push(Switched::from(id.clone(), Err(refused.into())));
            }
            idx.active_handles()?.into_iter().map(|h| (h.face_id.clone(), h)).collect()
        };

        // The index isn't held while the OS works, so previews stay quick.
        if active {
            let (on, todo): (Vec<_>, Vec<_>) =
                faces.into_iter().partition(|f| ledger.contains_key(&f.face_id));
            results.extend(on.into_iter().map(|f| Switched::from(f.face_id, Ok(()))));
            if todo.is_empty() {
                return Ok(results);
            }
            let outcomes = self.activation.activate_many(&todo);
            let idx = index(idx);
            for (id, outcome) in outcomes {
                let done = outcome.map_err(|e| e.to_string()).and_then(|h| {
                    idx.record_activation(&id, &h.registered_path, h.materialized)
                        .map_err(|e| e.to_string())
                });
                results.push(Switched::from(id, done));
            }
        } else {
            let (on, off): (Vec<_>, Vec<_>) =
                faces.into_iter().partition(|f| ledger.contains_key(&f.face_id));
            results.extend(off.into_iter().map(|f| Switched::from(f.face_id, Ok(()))));
            if on.is_empty() {
                return Ok(results);
            }
            let handles: Vec<ActivationHandle> =
                on.iter().filter_map(|f| ledger.get(&f.face_id).cloned()).collect();
            let outcomes = self.activation.deactivate_many(&handles);
            let idx = index(idx);
            for (id, outcome) in outcomes {
                let done = outcome
                    .map_err(|e| e.to_string())
                    .and_then(|()| idx.clear_activation(&id).map_err(|e| e.to_string()));
                results.push(Switched::from(id, done));
            }
        }
        Ok(results)
    }

    /// Bring the ledger and the OS back into agreement, at the app's startup.
    ///
    /// The ledger is intent; the OS is mechanism. After a crash or an external
    /// change they disagree, and the ledger wins: missing registrations are
    /// re-registered, and anything in our cache the OS has but the ledger does
    /// not claim is crash debris and gets removed.
    pub fn reconcile(&self, idx: &Mutex<Index>) {
        let _turn = match self.take_turn(WAIT) {
            Ok(t) => t,
            Err(e) => return tracing::error!(error = %e, "skipped checking active fonts"),
        };
        let handles = match index(idx).active_handles() {
            Ok(h) => h,
            Err(e) => return tracing::error!(error = %e, "cannot read activation ledger"),
        };
        let rec = match self.activation.reconcile(&handles) {
            Ok(r) => r,
            Err(e) => return tracing::error!(error = %e, "cannot list active fonts"),
        };

        for path in &rec.orphaned {
            let _ = self.activation.activator().unregister(path);
            let _ = std::fs::remove_file(path);
        }
        for handle in &rec.missing {
            let face = index(idx).face(&handle.face_id).ok().flatten();
            match face.as_ref().map(|f| self.activation.activate(f)) {
                Some(Ok(h)) => {
                    let _ = index(idx).record_activation(&h.face_id, &h.registered_path, h.materialized);
                }
                // The font is gone or unusable; keeping the row would lie.
                _ => {
                    let _ = index(idx).clear_activation(&handle.face_id);
                }
            }
        }
        if !rec.orphaned.is_empty() || !rec.missing.is_empty() {
            tracing::info!(orphaned = rec.orphaned.len(), missing = rec.missing.len(), "reconciled");
        }

        // Everything in the cache that an active face doesn't need can go.
        // If the ledger can't be read, nothing is known to be unneeded.
        let Ok(handles) = index(idx).active_handles() else { return };
        let keep: HashSet<PathBuf> =
            handles.into_iter().filter(|h| h.materialized).map(|h| h.registered_path).collect();
        let freed = self.activation.prune_cache(&keep);
        if freed > 0 {
            tracing::info!(bytes = freed, "pruned font cache");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activate::Result as ActResult;
    use std::sync::Arc;

    /// An OS that remembers what it was told.
    #[derive(Clone, Default)]
    struct FakeOs(Arc<Mutex<Vec<PathBuf>>>);
    impl FontActivator for FakeOs {
        fn register(&self, path: &Path) -> ActResult<()> {
            let mut on = self.0.lock().unwrap();
            if !on.contains(&path.to_path_buf()) {
                on.push(path.into());
            }
            Ok(())
        }
        fn unregister(&self, path: &Path) -> ActResult<()> {
            self.0.lock().unwrap().retain(|p| p != path);
            Ok(())
        }
        fn list_active(&self) -> ActResult<Vec<PathBuf>> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    fn setup() -> (tempfile::TempDir, FakeOs, Switcher<FakeOs>, Mutex<Index>) {
        let dir = tempfile::tempdir().unwrap();
        let os = FakeOs::default();
        let paths = Paths::new(dir.path().into());
        let sw = Switcher::new(os.clone(), &paths, vec!["/sys".into()]).unwrap();
        let mut idx = Index::open(&paths.index_db).unwrap();
        let mut sys = crate::matching::tests::face("System", "Regular");
        sys.file_path = "/sys/System.otf".into();
        idx.upsert_faces(&[
            crate::matching::tests::face("Inter", "Regular"),
            crate::matching::tests::face("Inter", "Bold"),
            sys,
        ])
        .unwrap();
        (dir, os, sw, Mutex::new(idx))
    }

    fn ids(idx: &Mutex<Index>, family: &str) -> Vec<String> {
        index(idx).all_faces().unwrap().into_iter().filter(|f| f.family == family).map(|f| f.face_id).collect()
    }

    #[test]
    fn on_then_off_keeps_ledger_and_os_together() {
        let (_d, os, sw, idx) = setup();
        let inter = ids(&idx, "Inter");
        assert!(sw.set_active(&idx, &inter, true).unwrap().iter().all(|r| r.ok));
        assert_eq!(os.0.lock().unwrap().len(), 2);
        // Asked again, every style still gets an answer.
        let again = sw.set_active(&idx, &inter, true).unwrap();
        assert_eq!(again.len(), 2);
        assert!(again.iter().all(|r| r.ok));
        sw.set_active(&idx, &inter, false).unwrap();
        assert!(os.0.lock().unwrap().is_empty());
        assert!(index(&idx).active_face_ids().unwrap().is_empty());
        assert!(sw.set_active(&idx, &inter, false).unwrap().iter().all(|r| r.ok));
    }

    #[test]
    fn system_and_unknown_styles_are_refused() {
        let (_d, os, sw, idx) = setup();
        let mut ask = ids(&idx, "System");
        ask.push("nope".into());
        let r = sw.set_active(&idx, &ask, true).unwrap();
        assert!(r.iter().all(|r| !r.ok && r.error.is_some()));
        assert!(os.0.lock().unwrap().is_empty());
    }

    #[test]
    fn one_program_waits_for_another() {
        let (_d, os, sw, idx) = setup();
        let held = sw.take_turn(WAIT).unwrap();
        assert!(matches!(sw.take_turn(Duration::from_millis(60)), Err(SwitchError::Busy)));
        let inter = ids(&idx, "Inter");
        std::thread::scope(|s| {
            let t = s.spawn(|| sw.set_active(&idx, &inter, true).unwrap());
            std::thread::sleep(Duration::from_millis(150));
            assert!(os.0.lock().unwrap().is_empty(), "nothing switched while another holds the lock");
            drop(held);
            assert!(t.join().unwrap().iter().all(|r| r.ok));
        });
        assert_eq!(os.0.lock().unwrap().len(), 2);
    }

    #[test]
    fn reconcile_restores_what_the_os_lost() {
        let (_d, os, sw, idx) = setup();
        sw.set_active(&idx, &ids(&idx, "Inter"), true).unwrap();
        os.0.lock().unwrap().clear();
        sw.reconcile(&idx);
        assert_eq!(os.0.lock().unwrap().len(), 2);
    }
}
