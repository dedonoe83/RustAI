use super::require;
use crate::aum::Risk;
use crate::config::Config;
use crate::paths;
use std::fs;
use std::path::Path;

fn resolve<'a>(cfg: &'a Config, path: &str) -> Result<std::path::PathBuf, String> {
    paths::resolve_allowed(path, &cfg.workspace, &cfg.allowed_roots)
}

pub fn list_files(cfg: &Config, path: &str) -> String {
    match resolve(cfg, path) {
        Ok(dir) if dir.is_dir() => {
            let mut entries: Vec<_> = match fs::read_dir(&dir) {
                Ok(it) => it.flatten().collect(),
                Err(e) => return format!("Could not list directory: {e}"),
            };
            entries.sort_by_key(|e| {
                (
                    !e.path().is_dir(),
                    e.file_name().to_string_lossy().to_lowercase(),
                )
            });
            let out: Vec<String> = entries
                .iter()
                .map(|e| {
                    format!(
                        "{}{}",
                        if e.path().is_dir() {
                            "[dir] "
                        } else {
                            "[file] "
                        },
                        e.file_name().to_string_lossy()
                    )
                })
                .collect();
            if out.is_empty() {
                "(empty directory)".into()
            } else {
                out.join("\n")
            }
        }
        Ok(dir) => format!("Not a directory: {}", dir.display()),
        Err(e) => format!("Could not list directory: {e}"),
    }
}

pub fn search_files(cfg: &Config, query: &str, path: &str) -> String {
    let root = match resolve(cfg, path) {
        Ok(r) => r,
        Err(e) => return format!("Search failed: {e}"),
    };
    if !root.is_dir() {
        return format!("Not a directory: {}", root.display());
    }
    let ignored = [
        ".git",
        ".venv",
        "venv",
        "node_modules",
        "__pycache__",
        ".cache",
    ];
    let mut matches = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let p = e.path();
            if p.is_dir() {
                if !ignored.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(p);
                }
            } else if name.to_lowercase().contains(&query.to_lowercase()) {
                matches.push(p.to_string_lossy().to_string());
                if matches.len() >= 100 {
                    matches.push("(100 result limit reached)".into());
                    return matches.join("\n");
                }
            }
        }
    }
    if matches.is_empty() {
        "No matching files found.".into()
    } else {
        matches.join("\n")
    }
}

const MAX_READ_BYTES: u64 = 200_000;

pub fn read_file(cfg: &Config, path: &str) -> String {
    match resolve(cfg, path) {
        Ok(p) if p.is_file() => match fs::metadata(&p) {
            Ok(m) if m.len() > MAX_READ_BYTES => {
                format!("File is larger than the {MAX_READ_BYTES}-byte read limit.")
            }
            Ok(_) => fs::read_to_string(&p).unwrap_or_else(|e| format!("Could not read file: {e}")),
            Err(e) => format!("Could not read file: {e}"),
        },
        Ok(p) => format!("Not a file: {}", p.display()),
        Err(e) => format!("Could not read file: {e}"),
    }
}

pub fn write_file(cfg: &Config, path: &str, content: &str, append: bool, confirm: bool) -> String {
    let p = match resolve(cfg, path) {
        Ok(p) => p,
        Err(e) => return format!("Could not write file: {e}"),
    };
    if p.exists() {
        if let Err(e) = require(
            Risk::Destructive,
            confirm,
            &format!("update {}", p.display()),
        ) {
            return e;
        }
    } else if let Err(e) = require(Risk::Create, confirm, &format!("create {}", p.display())) {
        return e;
    }
    if let Some(parent) = p.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return format!("Could not write file: {e}");
        }
    }
    let result = if append {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(content.as_bytes())
            })
    } else {
        fs::write(&p, content)
    };
    match result {
        Ok(_) => format!(
            "{} {}",
            if append { "Appended to" } else { "Wrote" },
            p.display()
        ),
        Err(e) => format!("Could not write file: {e}"),
    }
}

pub fn create_folder(cfg: &Config, path: &str) -> String {
    match resolve(cfg, path) {
        Ok(p) => {
            if !p.exists() {
                if let Err(e) = require(Risk::Create, false, &format!("create {}", p.display())) {
                    return e;
                }
            }
            match fs::create_dir_all(&p) {
            Ok(_) => format!("Folder ready: {}", p.display()),
            Err(e) => format!("Could not create folder: {e}"),
            }
        },
        Err(e) => format!("Could not create folder: {e}"),
    }
}

pub fn move_path(cfg: &Config, source: &str, destination: &str, confirm: bool) -> String {
    if let Err(e) = require(
        Risk::Destructive,
        confirm,
        &format!("move {source} to {destination}"),
    ) {
        return e;
    }
    let (src, dst) = match (resolve(cfg, source), resolve(cfg, destination)) {
        (Ok(s), Ok(d)) => (s, d),
        (Err(e), _) | (_, Err(e)) => return format!("Could not move path: {e}"),
    };
    match fs::rename(&src, &dst) {
        Ok(_) => format!("Moved {} to {}", src.display(), dst.display()),
        Err(e) => format!("Could not move path: {e}"),
    }
}

pub fn delete_path(cfg: &Config, path: &str, confirm: bool) -> String {
    if let Err(e) = require(Risk::Destructive, confirm, &format!("delete {path}")) {
        return e;
    }
    let p = match resolve(cfg, path) {
        Ok(p) => p,
        Err(e) => return format!("Could not delete path: {e}"),
    };
    let result = if p.is_dir() {
        fs::remove_dir_all(&p)
    } else {
        fs::remove_file(&p)
    };
    match result {
        Ok(_) => format!("Deleted {}", p.display()),
        Err(e) => format!("Could not delete path: {e}"),
    }
}

// Keep Path import used even in minimal builds.
#[allow(dead_code)]
fn _p(p: &Path) -> bool {
    p.exists()
}
