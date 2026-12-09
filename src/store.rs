//! On-disk project storage shared by the app and the MCP server.
//! The app and `scaena mcp` are separate processes; they coordinate through the
//! project file (atomic writes, mtime polling), so edits from an AI client show
//! up live in the open window.

use crate::model::Project;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn data_dir() -> PathBuf {
    let d = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Scaena");
    let _ = fs::create_dir_all(&d);
    d
}

fn pointer_file() -> PathBuf {
    data_dir().join("active-project.txt")
}

pub fn default_project_path() -> PathBuf {
    data_dir().join("project.scaena.json")
}

/// The project both the app and the MCP server operate on.
pub fn active_path() -> PathBuf {
    if let Ok(p) = std::env::var("SCAENA_PROJECT") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(s) = fs::read_to_string(pointer_file()) {
        let p = PathBuf::from(s.trim());
        if !s.trim().is_empty() {
            return p;
        }
    }
    default_project_path()
}

pub fn set_active_path(p: &Path) {
    let _ = fs::write(pointer_file(), p.to_string_lossy().as_bytes());
}

pub fn load(path: &Path) -> Result<Project, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut p: Project =
        serde_json::from_str(&text).map_err(|e| format!("{} is not a Scaena project: {e}", path.display()))?;
    p.normalize();
    Ok(p)
}

/// Load, or create an empty starter project if the file does not exist yet.
pub fn load_or_create(path: &Path) -> Result<Project, String> {
    if path.exists() {
        return load(path);
    }
    let mut p = Project::default();
    p.project = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.trim_end_matches(".scaena").to_string())
        .unwrap_or_else(|| "Untitled".into());
    save(path, &p)?;
    Ok(p)
}

pub fn save(path: &Path, p: &Project) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let mut out = p.clone();
    out.format = crate::model::FILE_FORMAT.into();
    out.version = crate::model::FILE_VERSION;
    out.app = "Scaena".into();
    let json = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Read, change, write, in one step. Used by the MCP server so each tool call
/// sees the latest file (including edits made in the app).
pub fn update<T>(path: &Path, f: impl FnOnce(&mut Project) -> Result<T, String>) -> Result<T, String> {
    let mut p = load_or_create(path)?;
    let r = f(&mut p)?;
    save(path, &p)?;
    Ok(r)
}
