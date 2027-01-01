//! AI tools, as the app sees them: what Settings allows, and what they changed.

use crate::{AppInfoState, CmdResult};
use font_core::assistants::{recent, Allowed, Change};

#[tauri::command]
pub fn ai_tools_allowed(info: tauri::State<'_, AppInfoState>) -> Allowed {
    Allowed::load(&info.app_data)
}

#[tauri::command]
pub fn allow_ai_tools(info: tauri::State<'_, AppInfoState>, allowed: Allowed) -> CmdResult<()> {
    Ok(allowed.save(&info.app_data).map_err(|e| format!("That setting couldn't be saved: {e}"))?)
}

/// What AI tools changed lately, oldest first.
#[tauri::command]
pub fn ai_tool_changes(info: tauri::State<'_, AppInfoState>) -> Vec<Change> {
    recent(&info.app_data)
}
