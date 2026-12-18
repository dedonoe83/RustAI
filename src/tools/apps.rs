use std::process::Command;

/// Desktop app allowlist. Each entry maps to launch commands, tried in order.
const APPS: &[(&str, &[&str])] = &[
    ("firefox", &["firefox"]),
    ("chromium", &["chromium", "chromium-browser"]),
    (
        "terminal",
        &["x-terminal-emulator", "gnome-terminal", "xterm"],
    ),
    (
        "file manager",
        &["nautilus", "thunar", "pcmanfm", "dolphin"],
    ),
    ("editor", &["gedit", "kate", "mousepad", "xed"]),
    ("calculator", &["gnome-calculator", "kcalc", "galculator"]),
];

pub fn open_app(name: &str) -> String {
    let key = name.to_lowercase();
    let entry = APPS.iter().find(|(label, _)| key.contains(label));
    let Some((label, candidates)) = entry else {
        return format!("Unsupported app: {name}. Allowed: firefox, chromium, terminal, file manager, editor, calculator.");
    };
    for cmd in *candidates {
        if which(cmd) {
            return match Command::new(cmd).spawn() {
                Ok(_) => format!("Opened {label}."),
                Err(e) => format!("Could not open {label}: {e}"),
            };
        }
    }
    format!("{label} is not installed.")
}

fn which(cmd: &str) -> bool {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|dir| std::path::Path::new(dir).join(cmd).is_file())
}
