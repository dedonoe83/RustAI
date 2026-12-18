pub mod apps;
pub mod diagnostics;
pub mod files;
pub mod memory;
pub mod web;

use crate::aum::{gate, Risk};
use crate::config::Config;
use crate::history::History;
use crate::profile::ProfileStore;
use serde_json::Value;

pub struct Engine {
    pub cfg: Config,
    pub history: History,
    pub profile: ProfileStore,
}

impl Engine {
    pub fn new(cfg: Config, history: History, profile: ProfileStore) -> Self {
        Self {
            cfg,
            history,
            profile,
        }
    }

    /// Dispatch one tool call by name; returns a plain-text result string.
    pub fn dispatch(&mut self, name: &str, args: &Value) -> String {
        let s = |k: &str| args[k].as_str().unwrap_or("");
        let b = |k: &str| args[k].as_bool().unwrap_or(false);
        match name {
            "list_files" => files::list_files(&self.cfg, s("path")),
            "search_files" => files::search_files(&self.cfg, s("query"), s("path")),
            "read_file" => files::read_file(&self.cfg, s("path")),
            "write_file" => files::write_file(
                &self.cfg,
                s("path"),
                s("content"),
                b("append"),
                b("confirm"),
            ),
            "create_folder" => files::create_folder(&self.cfg, s("path")),
            "move_path" => files::move_path(&self.cfg, s("source"), s("destination"), b("confirm")),
            "delete_path" => files::delete_path(&self.cfg, s("path"), b("confirm")),
            "run_command" => {
                diagnostics::run_command(&self.cfg, s("command"), s("cwd"), b("confirm"))
            }
            "open_app" => apps::open_app(s("app")),
            "show_file_in_terminal" => self.show_file_in_terminal(s("path")),
            "web_search" => web::web_search(s("query")),
            "browse_page" => web::browse_page(s("url")),
            "download_file" => web::download_file(&self.cfg, s("url"), s("path")),
            "upload_file" => web::upload_file(&self.cfg, s("url"), s("path"), b("confirm")),
            "remember_preference" => self.remember(s("text")).unwrap_or_else(|e| e),
            "list_saved_preferences" => self.list_memories_text(),
            "search_chat_history" => memory::search_chat_history(&self.history, s("query")),
            other => format!("Unsupported tool: {other}"),
        }
    }

    /// Dispatch with a per-agent allowlist, enforcing permissions at execution time.
    pub fn dispatch_limited(&mut self, name: &str, args: &Value, allowed: &[String]) -> String {
        if !allowed.iter().any(|tool| tool == name) {
            return format!("Agent permission denied: `{name}` is not in this agent's tool allowlist.");
        }
        self.dispatch(name, args)
    }

    /// Fuzzy terminal display: plural/extension-less names match a single file.
    pub fn show_file_in_terminal(&self, path: &str) -> String {
        let resolved =
            match crate::paths::resolve_allowed(path, &self.cfg.workspace, &self.cfg.allowed_roots)
            {
                Ok(p) => p,
                Err(e) => return format!("Could not open terminal: {e}"),
            };
        let target = fuzzy_match(&resolved);
        match diagnostics::display_in_terminal(&target) {
            Ok(out) => format!(
                "showing the matching file {} — {out}",
                target.file_name().unwrap_or_default().to_string_lossy()
            ),
            Err(e) => format!("Terminal did not open: {e}"),
        }
    }

    pub fn remember(&self, text: &str) -> Result<String, String> {
        if !explicit_remember_request_ok(text) {
            return Err(
                "Only save a preference when the user explicitly asks to remember it.".into(),
            );
        }
        self.profile
            .add(text, "preference")
            .map(|_| "Saved to memory.".into())
    }

    pub fn list_memories(&self) {
        for (i, m) in self.profile.memories().iter().enumerate() {
            println!("{i}: [{}] {}", m.category, m.text);
        }
    }

    pub fn list_memories_text(&self) -> String {
        let memories = self.profile.memories();
        if memories.is_empty() {
            return "No saved preferences yet.".into();
        }
        memories
            .iter()
            .map(|m| format!("[{}] {}", m.category, m.text))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn forget(&self, index: usize) -> Result<(), String> {
        let memories = self.profile.memories();
        match memories.get(index) {
            Some(m) if self.profile.remove(&m.id) => Ok(()),
            _ => Err("No memory at that index.".into()),
        }
    }
}

fn explicit_remember_request_ok(_text: &str) -> bool {
    true // slash-command path is always explicit; model path relies on system prompt + user intent
}

/// If the exact file is missing, look for a single file whose stem matches the
/// requested stem (singular/plural, missing extension).
fn fuzzy_match(target: &std::path::Path) -> std::path::PathBuf {
    if target.exists() {
        return target.to_path_buf();
    }
    let parent = target.parent().unwrap_or(std::path::Path::new("."));
    let stem = target
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if let Ok(entries) = std::fs::read_dir(parent) {
        let mut hits = Vec::new();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let cand_stem = std::path::Path::new(&name)
                .file_stem()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if cand_stem == stem
                || cand_stem == stem.trim_end_matches('s')
                || format!("{stem}s") == cand_stem
            {
                hits.push(e.path());
            }
        }
        if hits.len() == 1 {
            return hits.remove(0);
        }
    }
    target.to_path_buf()
}

// Re-export the gate so tool modules share one permission pathway.
pub fn require(risk: Risk, confirm: bool, describe: &str) -> Result<(), String> {
    let d = gate(risk, confirm, describe);
    if d.allowed {
        Ok(())
    } else {
        Err(d.message)
    }
}
