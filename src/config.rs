use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub model_name: String,
    pub model_base_url: String,
    pub model_api_key: String,
    pub model_timeout_seconds: u64,
    pub max_tool_steps: u32,
    pub workspace: PathBuf,
    pub allowed_roots: Vec<PathBuf>,
    pub data_dir: PathBuf,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let _ = dotenvy::dotenv();
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());

        let workspace = match std::env::var("ASSISTANT_WORKSPACE") {
            Ok(v) if !v.trim().is_empty() => expand_home(&v)?,
            _ => std::env::current_dir().map_err(|e| e.to_string())?,
        };
        let mut allowed_roots = vec![expand_home("~").map_err(|e| e.to_string())?];
        for item in env("ASSISTANT_ALLOWED_ROOTS", "").split(':') {
            if !item.trim().is_empty() {
                allowed_roots.push(expand_home(item)?);
            }
        }

        Ok(Self {
            model_name: env("MODEL_NAME", "llama3.1"),
            model_base_url: env("MODEL_BASE_URL", "http://localhost:11434/v1"),
            model_api_key: env("MODEL_API_KEY", "ollama"),
            model_timeout_seconds: env("MODEL_TIMEOUT_SECONDS", "180").parse().unwrap_or(180),
            max_tool_steps: env("MAX_TOOL_STEPS", "8").parse().unwrap_or(8),
            workspace: workspace.canonicalize().unwrap_or(workspace),
            allowed_roots,
            data_dir: PathBuf::from("data"),
        })
    }
}

fn expand_home(path: &str) -> Result<PathBuf, String> {
    if path == "~" || path.starts_with("~/") {
        let home = dirs::home_dir().ok_or("cannot resolve home directory")?;
        return Ok(if path == "~" {
            home
        } else {
            home.join(&path[2..])
        });
    }
    Ok(PathBuf::from(path))
}
