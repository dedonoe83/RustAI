use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_MEMORIES: usize = 200;
const MAX_CHARS: usize = 400;
const SENSITIVE: &[&str] = &[
    "password",
    "passphrase",
    "secret",
    "api key",
    "access token",
    "refresh token",
    "private key",
    "recovery code",
    "credit card",
    "bank account",
    "social security",
];

#[derive(Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub text: String,
    pub category: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Profile {
    #[serde(default)]
    memories: Vec<Memory>,
}

#[derive(Clone)]
pub struct ProfileStore {
    path: PathBuf,
}

impl ProfileStore {
    pub fn load(path: &PathBuf) -> Self {
        Self { path: path.clone() }
    }

    pub fn memories(&self) -> Vec<Memory> {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Profile>(&t).ok())
            .map(|p| p.memories)
            .unwrap_or_default()
    }

    /// Add or update a memory. Rejects secrets like the Python version.
    pub fn add(&self, text: &str, category: &str) -> Result<Memory, String> {
        let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            return Err("Memory cannot be empty.".into());
        }
        if clean.chars().count() > MAX_CHARS {
            return Err(format!("Memory must be {MAX_CHARS} characters or fewer."));
        }
        let lowered = clean.to_lowercase();
        if SENSITIVE.iter().any(|m| lowered.contains(m)) {
            return Err("Do not store credentials, secrets, financial details, or recovery information as memory.".into());
        }
        let mut memories = self.memories();
        if let Some(existing) = memories
            .iter_mut()
            .find(|m| m.text.to_lowercase() == lowered)
        {
            existing.category = category.into();
            existing.updated_at = Some(now());
            let updated = existing.clone();
            self.save(&memories)?;
            return Ok(updated);
        }
        let item = Memory {
            id: new_id(),
            text: clean,
            category: category.into(),
            created_at: now(),
            updated_at: None,
        };
        memories.push(item.clone());
        if memories.len() > MAX_MEMORIES {
            memories.remove(0);
        }
        self.save(&memories)?;
        Ok(item)
    }

    pub fn remove(&self, id: &str) -> bool {
        let memories = self.memories();
        let updated: Vec<_> = memories.iter().filter(|m| m.id != id).cloned().collect();
        if updated.len() == memories.len() {
            return false;
        }
        self.save(&updated).is_ok()
    }

    pub fn personalization_context(&self) -> String {
        let memories = self.memories();
        if memories.is_empty() {
            return "No user preferences or workflows have been saved yet.".into();
        }
        let lines: Vec<String> = memories
            .iter()
            .rev()
            .take(20)
            .rev()
            .map(|m| format!("- [{}] {}", m.category, m.text))
            .collect();
        format!(
            "Saved user preferences and workflows (apply when relevant):\n{}",
            lines.join("\n")
        )
    }

    fn save(&self, memories: &[Memory]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        atomic_write(
            &self.path,
            &serde_json::to_string_pretty(&Profile {
                memories: memories.to_vec(),
            })
            .unwrap(),
        )
    }
}

fn now() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

fn new_id() -> String {
    // 12-hex id like uuid4().hex[:12]; time+counter is unique enough locally.
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:012x}", (nanos as u64) ^ ((c as u64) << 32))
}

fn atomic_write(path: &Path, data: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persist_reject_secrets_remove() {
        let dir = std::env::temp_dir().join(format!("kali-prof-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let p = ProfileStore::load(&dir.join("profile.json"));
        let saved = p.add("Keep answers concise", "preference").unwrap();
        assert!(p.personalization_context().contains("Keep answers concise"));
        assert!(p
            .add("Remember my API key is abc123", "preference")
            .is_err());
        assert!(p.remove(&saved.id));
        assert!(p.memories().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
