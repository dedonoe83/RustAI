mod agents;
mod aum;
mod config;
mod history;
mod llm;
mod paths;
mod profile;
mod router;
mod skills;
mod tools;

use config::Config;
use history::History;
use llm::LlmClient;
use profile::ProfileStore;
use regex::Regex;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn main() {
    let cfg = Config::load().unwrap_or_else(|e| {
        eprintln!("Startup error: {e}");
        std::process::exit(1);
    });
    let llm = LlmClient::new(&cfg);
    let hist = History::load(&cfg.data_dir.join("chat_history.jsonl"));
    let profile = ProfileStore::load(&cfg.data_dir.join("user_profile.json"));
    let mut engine = tools::Engine::new(cfg.clone(), hist.clone(), profile.clone());
    let mut skills = skills::SkillSet::load(&cfg.workspace.join("skills"));
    let mut agents = agents::AgentRegistry::load(&cfg.workspace.join("agents"));

    println!("RustAI assistant. /help for commands, /quit to exit.");

    let stdin = io::stdin();
    loop {
        print!("you> ");
        io::stdout().flush().unwrap();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap() == 0 {
            break;
        }
        let input = line.trim().to_string();
        if input.is_empty() {
            continue;
        }

        if let Some(rest) = input.strip_prefix('/') {
            let mut parts = rest.splitn(2, ' ');
            match parts.next().unwrap_or("") {
                "quit" | "exit" => break,
                "help" => print_help(),
                "skills" => {
                    skills = skills::SkillSet::load(&cfg.workspace.join("skills"));
                    println!("Loaded relevant skill library ({} available):\n{}", skills.items.len(), skills.names());
                }
                "agents" => {
                    agents = agents::AgentRegistry::load(&cfg.workspace.join("agents"));
                    println!("Loaded agent profiles:\n{}", agents.names());
                }
                "clear" => {
                    hist.clear_file();
                    println!("Transcript cleared (preferences kept).");
                }
                "remember" => match rest.strip_prefix("remember ") {
                    Some(text) if !text.trim().is_empty() => {
                        if let Err(e) = engine.remember(text.trim()) {
                            println!("{e}");
                        }
                    }
                    _ => println!("Usage: /remember <text>"),
                },
                "memories" => engine.list_memories(),
                "forget" => match rest
                    .strip_prefix("forget ")
                    .and_then(|n| n.trim().parse::<usize>().ok())
                {
                    Some(i) => engine.forget(i).unwrap_or_else(|e| println!("{e}")),
                    None => println!("Usage: /forget <number>"),
                },
                other => println!("Unknown command /{other}"),
            }
            continue;
        }

        hist.append("user", &input);

        // Deterministic shortcut: "cat <file> in <folder>" goes straight to the terminal tool.
        if let Some(result) = direct_terminal_cat(&input, &engine) {
            println!("assistant> {result}");
            hist.append("assistant", &result);
            continue;
        }

        let groups = router::route(&input);
        let team = agents.select_team(&input);
        let selected = if team.is_empty() {
            vec![agents::Agent {
                name: "general-assistant".into(), description: "General assistant".into(),
                keywords: Vec::new(), tools: default_agent_tools(),
                instructions: "Handle general user requests carefully and directly.".into(),
            }]
        } else { team };
        let mut handoff_messages = hist.recent(16);
        let skill_context = skills.selected_context(&input);
        let agent_context = selected.iter().map(|a| format!("- {}: {}", a.name, a.description)).collect::<Vec<_>>().join("\n");
        let mut reply = String::new();
        for (agent_index, agent) in selected.iter().enumerate() {
            println!("[agent {}/{}] {}", agent_index + 1, selected.len(), agent.name);
            let mut active_agent = agent.clone();
            if agent_index > 0 {
                active_agent.tools.retain(|tool| matches!(tool.as_str(), "list_files" | "search_files" | "read_file" | "web_search" | "browse_page" | "list_saved_preferences" | "search_chat_history"));
                active_agent.instructions.push_str("\nReview the preceding specialist handoff. Validate or improve it using only your remaining read-only tools. Do not repeat completed actions or claim to have changed anything.");
            }
            match llm.turn(
                &handoff_messages,
                &profile.personalization_context(),
                &active_agent,
                &agent_context,
                &skill_context,
                &groups,
                &mut engine,
            ) {
                Ok(result) => {
                    reply = result;
                    if selected.len() > 1 {
                        handoff_messages.push(serde_json::json!({"role":"assistant", "content":format!("Handoff from {}: {}", agent.name, reply)}));
                        handoff_messages.push(serde_json::json!({"role":"user", "content":"Review the previous agent's handoff for this same task. Continue only where useful, use read-only tools, and do not repeat completed changes."}));
                    }
                }
                Err(e) => {
                    reply = format!("I could not complete that request with {}: {e}", agent.name);
                    break;
                }
            }
        }
        println!("assistant> {reply}");
        hist.append("assistant", &reply);
    }
}

/// Port of Python `_direct_terminal_cat`: handles cat requests and filename-only
/// corrections without asking the model to invent a shell action.
fn direct_terminal_cat(input: &str, engine: &tools::Engine) -> Option<String> {
    let cat_re = Regex::new(r"(?i)\bcat\b").unwrap();
    let file_re = Regex::new(r#"(?i)\bcat\s+(?:--\s+)?([`"']?[^`"',;\s]+[`"']?)"#).unwrap();
    let named_re = Regex::new(r#"(?i)\bfile\s+(?:named\s+)?([`"']?[^`"',;\s]+[`"']?)"#).unwrap();
    let cwd_re =
        Regex::new(r#"(?i)(?:open|start|launch)\s+(?:a\s+)?terminal\s+in\s+([^\s,]+)"#).unwrap();
    let home_re = Regex::new(
        r#"(?i)\bin\s+(?:the\s+)?(documents|downloads|desktop|music|pictures|videos)(?:\s+(?:folder|directory))?\b"#,
    )
    .unwrap();

    if !cat_re.is_match(input) {
        return None;
    }
    let file_value = file_re
        .captures(input)
        .filter(|c| !matches!(c[1].to_lowercase().as_str(), "command" | "file"))
        .map(|c| c[1].to_string())
        .or_else(|| named_re.captures(input).map(|c| c[1].to_string()))?;
    let clean = |v: &str| {
        v.trim()
            .trim_matches(|c| c == '`' || c == '"' || c == '\'')
            .trim_end_matches(['.', ','])
            .to_string()
    };
    let mut target = PathBuf::from(clean(&file_value));
    if target.is_relative() {
        let folder = cwd_re
            .captures(input)
            .map(|c| clean(&c[1]))
            .or_else(|| home_re.captures(input).map(|c| clean(&c[1])));
        if let Some(folder) = folder {
            let mut f = PathBuf::from(&folder);
            if f.is_relative() {
                f = dirs::home_dir().unwrap_or_default().join(f);
            }
            target = f.join(target);
        }
    }
    Some(engine.show_file_in_terminal(&target.to_string_lossy()))
}

fn default_agent_tools() -> Vec<String> {
    ["list_files", "search_files", "read_file", "write_file", "create_folder", "move_path", "delete_path", "run_command", "open_app", "show_file_in_terminal", "web_search", "browse_page", "download_file", "upload_file", "remember_preference", "list_saved_preferences", "search_chat_history"]
        .iter().map(|name| name.to_string()).collect()
}

fn print_help() {
    println!(
        "Commands:\n  /help            show this help\n  /agents          list and reload specialist agents\n  /skills          list and reload skill packs\n  /remember <text> save a preference\n  /memories        list saved memories\n  /forget <n>      remove memory n\n  /clear           clear saved chat history\n  /quit            exit"
    );
}
