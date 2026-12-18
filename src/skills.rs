use std::collections::HashSet;
use std::fs;
use std::path::Path;

const MAX_SKILL_BYTES: u64 = 32_000;
const MAX_SKILL_COUNT: usize = 64;
const MAX_ACTIVE_SKILLS: usize = 3;

#[derive(Clone, Debug)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub keywords: Vec<String>,
    pub instructions: String,
}

#[derive(Clone, Debug, Default)]
pub struct SkillSet {
    pub items: Vec<Skill>,
}

impl SkillSet {
    pub fn load(dir: &Path) -> Self {
        let Ok(entries) = fs::read_dir(dir) else {
            return Self::default();
        };
        let mut dirs: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).collect();
        dirs.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        let items = dirs
            .into_iter()
            .take(MAX_SKILL_COUNT)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name.eq_ignore_ascii_case("_template") {
                    return None;
                }
                let path = entry.path().join("SKILL.md");
                let metadata = fs::metadata(&path).ok()?;
                if metadata.len() == 0 || metadata.len() > MAX_SKILL_BYTES {
                    return None;
                }
                let instructions = fs::read_to_string(&path).ok()?;
                let description = field(&instructions, "Description");
                let keywords = csv_field(&instructions, "Keywords");
                Some(Skill { name, description, keywords, instructions })
            })
            .collect();
        Self { items }
    }

    pub fn names(&self) -> String {
        if self.items.is_empty() {
            return "No skills found. Add a folder with a SKILL.md file under skills/.".into();
        }
        self.items
            .iter()
            .map(|s| format!("- {} — {}", s.name, s.description))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn selected_context(&self, request: &str) -> String {
        let mut ranked: Vec<_> = self.items.iter().map(|s| (score(request, &s.name, &s.description, &s.keywords), s)).collect();
        ranked.retain(|(n, _)| *n > 0);
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        if ranked.is_empty() { return String::new(); }
        let mut out = String::from("Relevant skills (follow only these skills when applicable; normal safety and permission rules still apply):\n");
        for (_, skill) in ranked.into_iter().take(MAX_ACTIVE_SKILLS) {
            out.push_str(&format!("\n## {}\n{}\n", skill.name, skill.instructions));
        }
        out
    }
}

pub fn field(text: &str, name: &str) -> String {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_string())
    }).unwrap_or_default()
}

fn csv_field(text: &str, name: &str) -> Vec<String> {
    field(text, name).split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_lowercase).collect()
}

pub(crate) fn score(request: &str, name: &str, description: &str, keywords: &[String]) -> usize {
    let request_lower = request.to_lowercase();
    let request_words: HashSet<_> = request_lower.split(|c: char| !c.is_alphanumeric()).filter(|s| s.len() > 2).collect();
    let mut score = 0;
    for keyword in keywords.iter().chain(std::iter::once(&name.to_lowercase())) {
        let keyword = keyword.trim().to_lowercase();
        if keyword.is_empty() { continue; }
        if keyword.contains(' ') {
            if request_lower.contains(&keyword) { score += 3; }
        } else if request_words.contains(keyword.as_str()) {
            score += 2;
        }
    }
    for word in description.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|s| s.len() > 3) {
        if request_words.contains(word) { score += 1; }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_only_relevant_skills() {
        let set = SkillSet { items: vec![
            Skill { name: "proposal-writing".into(), description: "Write client proposals".into(), keywords: vec!["proposal".into(), "client".into()], instructions: "proposal rules".into() },
            Skill { name: "code-review".into(), description: "Review source code".into(), keywords: vec!["rust".into(), "code".into()], instructions: "review rules".into() },
        ]};
        let context = set.selected_context("Draft a proposal for my client");
        assert!(context.contains("proposal rules"));
        assert!(!context.contains("review rules"));
    }
}
