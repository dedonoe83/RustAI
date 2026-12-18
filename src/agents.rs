use crate::skills::{field, score};
use std::fs;
use std::path::Path;

const MAX_AGENT_BYTES: u64 = 24_000;
const MAX_AGENTS: usize = 64;
const MAX_ACTIVE_AGENTS: usize = 2;

#[derive(Clone, Debug)]
pub struct Agent {
    pub name: String,
    pub description: String,
    pub keywords: Vec<String>,
    pub tools: Vec<String>,
    pub instructions: String,
}

#[derive(Clone, Debug, Default)]
pub struct AgentRegistry {
    agents: Vec<Agent>,
}

impl AgentRegistry {
    pub fn load(dir: &Path) -> Self {
        let Ok(entries) = fs::read_dir(dir) else { return Self::default() };
        let mut folders: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).collect();
        folders.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        let agents = folders.into_iter().take(MAX_AGENTS).filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.eq_ignore_ascii_case("_template") { return None; }
            let path = entry.path().join("AGENT.md");
            let meta = fs::metadata(&path).ok()?;
            if meta.len() == 0 || meta.len() > MAX_AGENT_BYTES { return None; }
            let instructions = fs::read_to_string(&path).ok()?;
            let description = field(&instructions, "Description");
            let keywords = field(&instructions, "Keywords").split(',').map(str::trim).filter(|v| !v.is_empty()).map(str::to_lowercase).collect();
            let tools = field(&instructions, "Tools").split(',').map(str::trim).filter(|v| !v.is_empty()).map(str::to_string).collect();
            Some(Agent { name, description, keywords, tools, instructions })
        }).collect();
        Self { agents }
    }

    pub fn names(&self) -> String {
        if self.agents.is_empty() { return "No agents found. Add a folder with an AGENT.md file under agents/.".into(); }
        self.agents.iter().map(|a| format!("- {} — {}", a.name, a.description)).collect::<Vec<_>>().join("\n")
    }

    pub fn select_team(&self, request: &str) -> Vec<Agent> {
        let mut ranked: Vec<_> = self.agents.iter().map(|a| (score(request, &a.name, &a.description, &a.keywords), a)).collect();
        ranked.retain(|(score, _)| *score > 0);
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        let Some((best, _)) = ranked.first() else { return Vec::new() };
        let best = *best;
        let complex = [" and then ", " then ", " also ", " compare ", "research and", "plan and", "create and", "write and"]
            .iter().any(|marker| request.to_lowercase().contains(marker))
            || request.split_whitespace().count() > 24;
        let limit = if complex { MAX_ACTIVE_AGENTS } else { 1 };
        ranked.into_iter().take(limit).filter(|(n, _)| *n * 3 >= best).map(|(_, a)| a.clone()).collect()
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_developer_agent_for_rust_request() {
        let dir = std::env::temp_dir().join(format!("rustai-agents-{}", std::process::id()));
        let dev = dir.join("developer");
        let creator = dir.join("content-creator");
        fs::create_dir_all(&dev).unwrap();
        fs::create_dir_all(&creator).unwrap();
        fs::write(dev.join("AGENT.md"), "Description: Rust development\nKeywords: rust, code, developer\nTools: read_file\nHelp debug code safely.").unwrap();
        fs::write(creator.join("AGENT.md"), "Description: Content planning\nKeywords: blog, video, creator\nCreate editorial content.").unwrap();
        let registry = AgentRegistry::load(&dir);
        let team = registry.select_team("Help debug my Rust code");
        assert_eq!(team.len(), 1);
        assert!(team[0].name.contains("developer"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn complex_related_request_can_select_a_small_team() {
        let dir = std::env::temp_dir().join(format!("rustai-team-{}", std::process::id()));
        for (folder, contents) in [
            ("developer", "Description: Rust coding and testing\nKeywords: rust, code, developer\nTools: read_file, run_command"),
            ("content-creator", "Description: Developer documentation\nKeywords: documentation, README, tutorial\nTools: read_file, write_file"),
        ] {
            let path = dir.join(folder);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("AGENT.md"), contents).unwrap();
        }
        let registry = AgentRegistry::load(&dir);
        let team = registry.select_team("Review this Rust code and then write a developer tutorial");
        assert!(team.len() >= 2);
        assert!(team.iter().any(|a| a.name == "developer"));
        assert!(team.iter().any(|a| a.name == "content-creator"));
        fs::remove_dir_all(dir).unwrap();
    }
}
