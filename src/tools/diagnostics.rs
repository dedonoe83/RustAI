use super::require;
use crate::aum::Risk;
use crate::config::Config;
use std::path::Path;
use std::process::Command;

/// Read-only allowlist; `cat` restricted to a single allowed file.
const DIAGNOSTICS: &[&str] = &[
    "pwd",
    "whoami",
    "date",
    "uname",
    "df",
    "free",
    "ls",
    "ps",
    "git status",
];


pub fn run_command(cfg: &Config, command: &str, cwd: &str, confirm: bool) -> String {
    if command
        .contains(|c: char| c == ';' || c == '|' || c == '&' || c == '>' || c == '<' || c == '`')
    {
        return "Shell operators are not allowed. Run one simple command at a time.".into();
    }
    let trimmed = command.trim();
    let known = DIAGNOSTICS
        .iter()
        .any(|d| trimmed == *d || trimmed.starts_with(&format!("{d} ")));
    let cat_one_file = {
        let mut parts = trimmed.split_whitespace();
        parts.next() == Some("cat")
            && parts.clone().count() == 1
            && Path::new(parts.next().unwrap_or("")).is_file()
    };
    let risk = if known || cat_one_file { Risk::ReadOnly } else { Risk::Destructive };
    if let Err(e) = require(risk, confirm, &format!("run the command `{trimmed}`")) {
        return e.replace("update", "run");
    }
    let dir = if cwd.is_empty() {
        cfg.workspace.clone()
    } else {
        match crate::paths::resolve_allowed(cwd, &cfg.workspace, &cfg.allowed_roots) {
            Ok(p) => p,
            Err(e) => return format!("Could not run command: {e}"),
        }
    };
    let mut parts = trimmed.split_whitespace();
    let program = parts.next().unwrap_or("");
    let args: Vec<_> = parts.collect();
    match Command::new(program).args(&args).current_dir(&dir).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if stdout.is_empty() {
                String::from_utf8_lossy(&out.stderr).trim().to_string()
            } else {
                stdout
            }
        }
        Err(e) => format!("I could not run that command: {e}"),
    }
}

/// Display a file in a read-only terminal window (`cat -- <path>`).
pub fn display_in_terminal(path: &Path) -> Result<String, String> {
    let terminal = [
        "/usr/bin/x-terminal-emulator",
        "/usr/bin/gnome-terminal",
        "/usr/bin/xterm",
    ]
    .iter()
    .find(|p| Path::new(p).exists())
    .ok_or("no terminal emulator installed")?;
    let child = Command::new(terminal)
        .args(["-e", &format!("cat -- {}", path.display())])
        .spawn();
    match child {
        Ok(mut c) => {
            std::thread::sleep(std::time::Duration::from_millis(600));
            match c.try_wait() {
                Ok(Some(code)) if !code.success() => {
                    Err(format!("display unavailable (exit {code})"))
                }
                _ => Ok(format!("Displayed {}", path.display())),
            }
        }
        Err(e) => Err(e.to_string()),
    }
}
