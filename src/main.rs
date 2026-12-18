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
                    if rest.trim() == "skills reload" || rest.trim() == "skills" {
                        skills = skills::SkillSet::load(&cfg.workspace.join("skills"));
                        println!("Loaded skills:\n{}", skills.names());
                    } else {
                        println!("Usage: /skills [reload]");
                    }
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
        let reply = match llm.turn(
            &hist.recent(16),
            &profile.personalization_context(),
            &skills.prompt_context(),
            &groups,
            &mut engine,
        ) {
            Ok(r) => r,
            Err(e) => {
                let msg = format!("I could not complete that request: {e}");
                println!("assistant> {msg}");
                hist.append("assistant", &msg);
                continue;
            }
        };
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

fn print_help() {
    println!(
        "Commands:\n  /help            show this help\n  /skills          list and reload skills\n  /skills reload   reload skill files\n  /remember <text> save a preference\n  /memories        list saved memories\n  /forget <n>      remove memory n\n  /clear           clear saved chat history\n  /quit            exit"
    );
}
