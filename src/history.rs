use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[cfg(test)]
const MAX_RESULTS: usize = 12;

#[derive(Clone)]
pub struct History {
    path: PathBuf,
}

impl History {
    pub fn load(path: &PathBuf) -> Self {
        Self { path: path.clone() }
    }

    pub fn append(&self, role: &str, content: &str) {
        if !matches!(role, "user" | "assistant") {
            return;
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let entry = json!({
            "role": role,
            "content": content,
            "timestamp": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
        });
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(f, "{}", entry);
        }
    }

    pub fn read(&self) -> Vec<Value> {
        let text = fs::read_to_string(&self.path).unwrap_or_default();
        text.lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|e| {
                matches!(e["role"].as_str(), Some("user") | Some("assistant"))
                    && e["content"].is_string()
            })
            .collect()
    }

    pub fn recent(&self, limit: usize) -> Vec<Value> {
        self.read()
            .iter()
            .rev()
            .take(limit)
            .rev()
            .map(|e| json!({"role": e["role"], "content": e["content"]}))
            .collect()
    }

    pub fn search(&self, query: &str, limit: usize) -> String {
        let entries = self.read();
        let terms: Vec<String> = query
            .split_whitespace()
            .filter(|t| t.len() > 2)
            .map(|t| t.to_lowercase())
            .collect();
        let mut matches = Vec::new();
        for e in entries.iter().rev() {
            let content = e["content"].as_str().unwrap_or("");
            let lowered = content.to_lowercase();
            if terms.is_empty() || terms.iter().any(|t| lowered.contains(t)) {
                matches.push(format!(
                    "{} — {}: {}",
                    e["timestamp"].as_str().unwrap_or("unknown time"),
                    e["role"].as_str().unwrap_or("?"),
                    truncate(content, 1200)
                ));
                if matches.len() >= limit {
                    break;
                }
            }
        }
        if matches.is_empty() {
            if entries.is_empty() {
                return "There is no saved conversation history yet.".into();
            }
            return format!(
                "No exact text matches. Most recent saved conversation messages:\n{}",
                entries
                    .iter()
                    .rev()
                    .take(limit.min(6))
                    .map(|e| format!(
                        "{} — {}: {}",
                        e["timestamp"].as_str().unwrap_or("unknown time"),
                        e["role"].as_str().unwrap_or("?"),
                        truncate(e["content"].as_str().unwrap_or(""), 1200)
                    ))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            );
        }
        matches.join("\n\n")
    }

    pub fn clear_file(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&self.path, "");
    }
}

fn truncate(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_read_search_clear() {
        let dir = std::env::temp_dir().join(format!("kali-hist-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let h = History::load(&dir.join("chat_history.jsonl"));
        h.clear_file();
        h.append("user", "We planned a weekly report workflow.");
        h.append("assistant", "I saved the report workflow details.");
        assert_eq!(h.read().len(), 2);
        assert!(h
            .search("weekly report", MAX_RESULTS)
            .contains("weekly report workflow"));
        let recent = h.recent(2);
        assert_eq!(recent[0]["content"], "We planned a weekly report workflow.");
        h.clear_file();
        assert!(h.read().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
