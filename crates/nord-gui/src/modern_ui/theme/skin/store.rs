//! The file of the saved styles, `ui_styles.json` beside the Modern UI preferences. The app and
//! every plugin instance share it, so a save reads it again and replaces one entry by name.

use super::user::{UserStyle, STYLES_MAX};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Larger than any file the app writes. ASSUMED.
const FILE_MAX: u64 = 256 * 1024;

pub fn path_beside(prefs: &Path) -> PathBuf {
    prefs.with_file_name("ui_styles.json")
}

/// The entries of the file; `None` when it is there but not a style file.
fn read(path: &Path) -> Option<Vec<UserStyle>> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    if !meta.is_file() || meta.len() > FILE_MAX {
        return None;
    }
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let mut styles: Vec<UserStyle> = Vec::new();
    for entry in doc.get("styles")?.as_array()? {
        if let Some(s) = UserStyle::from_json(entry) {
            if styles.len() < STYLES_MAX && styles.iter().all(|o| o.name != s.name) {
                styles.push(s);
            }
        }
    }
    Some(styles)
}

/// The saved styles; none for a missing or unreadable file.
pub fn load(path: &Path) -> Vec<UserStyle> {
    read(path).unwrap_or_default()
}

fn write(path: &Path, styles: &[UserStyle]) -> Result<(), String> {
    let doc = json!({
        "version": 1,
        "styles": styles.iter().map(UserStyle::to_json).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let aside = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&aside, text).map_err(|e| e.to_string())?;
    std::fs::rename(&aside, path).map_err(|e| e.to_string())
}

/// Applies `edit` to the file's styles and returns them. A file that cannot be read is kept as
/// `ui_styles.json.bad` before a new one is written.
fn update(path: &Path, edit: impl FnOnce(&mut Vec<UserStyle>)) -> Result<Vec<UserStyle>, String> {
    let mut styles = match read(path) {
        Some(s) => s,
        None => {
            std::fs::rename(path, path.with_extension("json.bad")).map_err(|e| e.to_string())?;
            Vec::new()
        }
    };
    edit(&mut styles);
    write(path, &styles)?;
    Ok(styles)
}

/// Adds `style`, or replaces the one of the same name.
pub fn save(path: &Path, style: &UserStyle) -> Result<Vec<UserStyle>, String> {
    let full = {
        let now = load(path);
        now.len() >= STYLES_MAX && now.iter().all(|s| s.name != style.name)
    };
    if full {
        return Err(format!("{STYLES_MAX} styles are saved already"));
    }
    update(path, |all| {
        match all.iter_mut().find(|s| s.name == style.name) {
            Some(slot) => *slot = style.clone(),
            None => all.push(style.clone()),
        }
    })
}

pub fn delete(path: &Path, name: &str) -> Result<Vec<UserStyle>, String> {
    update(path, |all| all.retain(|s| s.name != name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ndm1-styles-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        path_beside(&dir.join("modern_ui.json"))
    }

    fn style(name: &str) -> UserStyle {
        let mut s = UserStyle::from_base(&super::super::WALNUT);
        s.name = name.into();
        s
    }

    #[test]
    fn saving_adds_or_replaces_by_name_and_delete_removes() {
        let path = temp("save");
        assert_eq!(load(&path), Vec::new());
        save(&path, &style("a")).unwrap();
        save(&path, &style("b")).unwrap();
        let mut again = style("a");
        again.mono_labels = Some(true);
        assert_eq!(save(&path, &again).unwrap().len(), 2);
        assert_eq!(load(&path)[0], again);
        assert_eq!(delete(&path, "a").unwrap(), vec![style("b")]);
    }

    #[test]
    fn a_bad_file_gives_no_styles_and_is_kept_aside_on_save() {
        let path = temp("bad");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(load(&path), Vec::new());
        save(&path, &style("new")).unwrap();
        assert_eq!(load(&path), vec![style("new")]);
        let kept = std::fs::read_to_string(path.with_extension("json.bad")).unwrap();
        assert_eq!(kept, "{not json");
    }
}
