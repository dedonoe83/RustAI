use std::fs;
use std::path::{Path, PathBuf};

const MAX_SKILL_BYTES: u64 = 32_000;
const MAX_SKILL_COUNT: usize = 32;

#[derive(Clone, Debug)]
pub struct Skill {
    pub name: String,
    pub path: PathBuf,
    pub instructions: String,
}

#[derive(Clone, Debug, Default)]
pub struct SkillSet {
    pub items: Vec<Skill>,
}

impl SkillSet {
    /// Load one skill per subfolder containing SKILL.md. Invalid entries are skipped.
    pub fn load(dir: &Path) -> Self {
        let Ok(entries) = fs::read_dir(dir) else { return Self::default() };
        let mut dirs: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).collect();
        dirs.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        let items = dirs.into_iter().take(MAX_SKILL_COUNT).filter_map(|entry| {
            let folder = entry.file_name().to_string_lossy().to_string();
            if folder.starts_with('.') || folder.eq_ignore_ascii_case("_template") { return None; }
            let path = entry.path().join("SKILL.md");
            let metadata = fs::metadata(&path).ok()?;
            if metadata.len() == 0 || metadata.len() > MAX_SKILL_BYTES { return None; }
            let instructions = fs::read_to_string(&path).ok()?;
            Some(Skill { name: folder, path, instructions })
        }).collect();
        Self { items }
    }

    pub fn names(&self) -> String {
        if self.items.is_empty() { return "No skills found. Add a folder with a SKILL.md file under skills/.".into(); }
        self.items.iter().map(|s| format!("- {} ({})", s.name, s.path.display())).collect::<Vec<_>>().join("\n")
    }

    pub fn prompt_context(&self) -> String {
        if self.items.is_empty() { return String::new(); }
        let mut out = String::from("User-provided skills (apply only when relevant; follow normal safety and permission rules):\n");
        for skill in &self.items {
            out.push_str(&format!("\n## Skill: {}\n{}\n", skill.name, skill.instructions));
        }
        out
    }
}
