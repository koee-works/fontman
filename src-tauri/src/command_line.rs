//! Making the `fontman` command available in terminals.
//!
//! The installers put `fontman` beside the app. Linux packages put both in
//! /usr/bin, where terminals look already. Elsewhere Settings offers to copy
//! it to a folder that terminals search: a copy rather than a link, because
//! an AppImage's own files go away when it closes. The copy is replaced when
//! the app starts after an update, so the two always read the same library.

use crate::{AppInfoState, CmdResult};
use serde::Serialize;
use std::path::{Path, PathBuf};

const NAME: &str = if cfg!(windows) { "fontman.exe" } else { "fontman" };
/// Where we put the copy, so that we only ever replace or remove our own.
const RECORD: &str = "command-path.txt";

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum CommandState {
    /// `fontman` works in a terminal.
    Ready,
    /// It can be set up from Settings.
    Available,
    /// Set up, but the folder isn't one that terminals search.
    NotOnPath,
    /// Something else called fontman is there already.
    Taken,
    /// This build came without it.
    Missing,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CommandStatus {
    pub state: CommandState,
    /// Where it is, or would go.
    pub path: Option<PathBuf>,
    /// Set up by this app, so it can be removed here.
    pub removable: bool,
}

struct Places {
    /// The copy the installer put beside the app.
    bundled: Option<PathBuf>,
    /// The folder that came with a system package, if that's how we got here.
    packaged: bool,
    target: Option<PathBuf>,
    record: PathBuf,
    search: Vec<PathBuf>,
}

impl Places {
    fn new(app_data: &Path) -> Self {
        let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(NAME)));
        let search: Vec<PathBuf> =
            std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        // An AppImage puts its own folder on the PATH, but only for itself.
        let appimage = std::env::var_os("APPIMAGE").is_some();
        let folder = if cfg!(windows) {
            // On every user's PATH in Windows 10 and 11, and needs no admin.
            std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\WindowsApps"))
        } else {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin"))
        };
        Self {
            packaged: !appimage && beside.as_ref().and_then(|b| b.parent()).is_some_and(|d| search.iter().any(|s| s == d)),
            bundled: beside.filter(|b| b.is_file()),
            target: folder.map(|f| f.join(NAME)),
            record: app_data.join(RECORD),
            search,
        }
    }

    fn is_ours(&self, target: &Path) -> bool {
        std::fs::read_to_string(&self.record).is_ok_and(|p| Path::new(p.trim()) == target)
    }

    fn status(&self) -> CommandStatus {
        let none = |state, path| CommandStatus { state, path, removable: false };
        let Some(bundled) = &self.bundled else { return none(CommandState::Missing, None) };
        if self.packaged {
            return none(CommandState::Ready, Some(bundled.clone()));
        }
        let Some(target) = &self.target else { return none(CommandState::Missing, None) };
        if std::fs::symlink_metadata(target).is_err() {
            return none(CommandState::Available, Some(target.clone()));
        }
        if !self.is_ours(target) {
            return none(CommandState::Taken, Some(target.clone()));
        }
        let found = target.parent().is_some_and(|d| self.search.iter().any(|s| s == d));
        CommandStatus {
            state: if found { CommandState::Ready } else { CommandState::NotOnPath },
            path: Some(target.clone()),
            removable: true,
        }
    }

    fn install(&self) -> Result<(), String> {
        let (Some(bundled), Some(target)) = (&self.bundled, &self.target) else {
            return Err("This copy of Font Manager came without the fontman command.".into());
        };
        if std::fs::symlink_metadata(target).is_ok() && !self.is_ours(target) {
            return Err(format!("{} belongs to another program, so it was left alone.", target.display()));
        }
        let failed = |e: std::io::Error| format!("Couldn't set up {}: {e}", target.display());
        let folder = target.parent().expect("a file in a folder");
        std::fs::create_dir_all(folder).map_err(failed)?;
        let fresh = target.with_extension("new");
        std::fs::copy(bundled, &fresh).map_err(failed)?;
        // Windows won't replace a program that's running, but will rename it.
        let old = target.with_extension("old");
        let _ = std::fs::remove_file(&old);
        if cfg!(windows) && target.exists() {
            std::fs::rename(target, &old).map_err(failed)?;
        }
        if let Err(e) = std::fs::rename(&fresh, target) {
            let _ = std::fs::rename(&old, target);
            let _ = std::fs::remove_file(&fresh);
            return Err(failed(e));
        }
        let _ = std::fs::remove_file(&old);
        std::fs::write(&self.record, target.to_string_lossy().as_bytes()).map_err(failed)
    }

    fn remove(&self) -> Result<(), String> {
        let Some(target) = self.target.as_ref().filter(|t| self.is_ours(t)) else { return Ok(()) };
        match std::fs::remove_file(target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("Couldn't remove {}: {e}", target.display()))
            }
            _ => {
                let _ = std::fs::remove_file(&self.record);
                Ok(())
            }
        }
    }

    /// After an update, bring our copy up to date with the app.
    fn refresh(&self) {
        let (Some(bundled), Some(target)) = (&self.bundled, &self.target) else { return };
        if !target.is_file() || !self.is_ours(target) {
            return;
        }
        let same = matches!((std::fs::read(bundled), std::fs::read(target)), (Ok(a), Ok(b)) if a == b);
        if !same {
            if let Err(e) = self.install() {
                tracing::warn!(error = %e, "the fontman command wasn't updated");
            }
        }
    }
}

pub fn refresh(app_data: PathBuf) {
    std::thread::spawn(move || Places::new(&app_data).refresh());
}

#[tauri::command(async)]
pub fn command_status(info: tauri::State<'_, AppInfoState>) -> CommandStatus {
    Places::new(&info.app_data).status()
}

/// Copy the command to where terminals look, or remove that copy.
#[tauri::command(async)]
pub fn set_command(info: tauri::State<'_, AppInfoState>, on: bool) -> CmdResult<CommandStatus> {
    let places = Places::new(&info.app_data);
    if on { places.install() } else { places.remove() }?;
    Ok(places.status())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(d: &Path) -> Places {
        std::fs::write(d.join("bundled"), b"v1").unwrap();
        Places {
            bundled: Some(d.join("bundled")),
            packaged: false,
            target: Some(d.join("bin").join(NAME)),
            record: d.join(RECORD),
            search: vec![d.join("bin")],
        }
    }

    #[test]
    fn sets_up_updates_and_removes_its_own_copy() {
        let d = tempfile::tempdir().unwrap();
        let p = places(d.path());
        let target = p.target.clone().unwrap();
        assert_eq!(p.status().state, CommandState::Available);
        p.install().unwrap();
        assert_eq!(p.status().state, CommandState::Ready);
        assert!(p.status().removable);

        std::fs::write(d.path().join("bundled"), b"v2").unwrap();
        p.refresh();
        assert_eq!(std::fs::read(&target).unwrap(), b"v2");
        assert_eq!(std::fs::read_dir(d.path().join("bin")).unwrap().count(), 1, "nothing left behind");

        p.remove().unwrap();
        assert_eq!(p.status().state, CommandState::Available);
        p.refresh();
        assert!(!target.exists(), "a removed command stays removed");
    }

    #[test]
    fn leaves_other_programs_alone() {
        let d = tempfile::tempdir().unwrap();
        let p = places(d.path());
        let target = p.target.clone().unwrap();
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"theirs").unwrap();
        assert_eq!(p.status().state, CommandState::Taken);
        assert!(p.install().is_err());
        p.remove().unwrap();
        p.refresh();
        assert_eq!(std::fs::read(&target).unwrap(), b"theirs");
    }
}
