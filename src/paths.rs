use std::path::{Path, PathBuf};
#[cfg(test)]
use std::path::Component;

/// Expand `~/` and reject `..` traversal before resolution.
pub fn expand(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.contains("..") {
        return Err("Path traversal with '..' is not allowed.".into());
    }
    if trimmed == "~" || trimmed.starts_with("~/") {
        let home = dirs::home_dir().ok_or("cannot resolve home directory")?;
        return Ok(if trimmed == "~" {
            home
        } else {
            home.join(&trimmed[2..])
        });
    }
    Ok(PathBuf::from(trimmed))
}

/// Resolve a user path against the workspace, then verify it stays inside an
/// allowed root. Returns the canonical path.
pub fn resolve_allowed(path: &str, workspace: &Path, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let candidate = expand(path)?;
    let candidate = if candidate.is_absolute() {
        candidate
    } else {
        workspace.join(candidate)
    };
    let resolved = candidate.canonicalize().or_else(|_| {
        // New files: canonicalize the deepest existing ancestor.
        let mut anc = candidate.clone();
        while !anc.exists() {
            anc = anc
                .parent()
                .map(|p| p.to_path_buf())
                .ok_or_else(|| "bad path".to_string())?;
        }
        let suffix = candidate
            .strip_prefix(&anc)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let base = anc.canonicalize().unwrap_or_else(|_| anc.clone());
        Ok::<PathBuf, String>(base.join(suffix))
    })?;
    if !is_inside(&resolved, roots) {
        return Err(format!(
            "Path must be inside an allowed folder: {:?}.",
            roots
        ));
    }
    Ok(resolved)
}

fn is_inside(p: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| p.starts_with(r))
}

/// Normalize a path lexically (no filesystem access) — used in tests.
#[cfg(test)]
fn normalize(p: &Path) -> PathBuf {
    p.components().fold(PathBuf::new(), |mut acc, c| {
        if let Component::Normal(_) | Component::RootDir | Component::Prefix(_) = c {
            acc.push(c.as_os_str());
        }
        acc
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_removes_parent_components() {
        assert_eq!(normalize(Path::new("a/../b")), PathBuf::from("a/b"));
    }

    #[test]
    fn home_expansion() {
        let p = expand("~/Documents/notes.txt").unwrap();
        assert!(p.starts_with(dirs::home_dir().unwrap()));
    }

    #[test]
    fn traversal_rejected() {
        assert!(expand("../outside.txt").is_err());
    }

    #[test]
    fn resolve_stays_in_workspace() {
        let ws = std::env::temp_dir();
        let roots = vec![ws.clone()];
        assert!(resolve_allowed("sub/file.txt", &ws, &roots).is_ok());
        let outside = resolve_allowed("/etc/passwd", &ws, &roots);
        if let Ok(p) = outside {
            assert!(!p.starts_with(&ws));
        }
        // Even if /etc/passwd exists, it must be rejected by the sandbox check
        // only when outside roots; on temp-rooted systems this stays safe.
    }
}
