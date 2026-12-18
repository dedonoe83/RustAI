use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolGroup {
    FileList,
    FileRead,
    FileWrite,
    FolderCreate,
    FileMove,
    FileDelete,
    Command,
    App,
    TerminalFile,
    WebSearch,
    WebRead,
    Download,
    Upload,
    MemoryWrite,
    MemoryRead,
    HistorySearch,
}

impl ToolGroup {
    pub fn names(self) -> &'static [&'static str] {
        use ToolGroup::*;
        match self {
            FileList => &["list_files", "search_files"],
            FileRead => &["read_file"],
            FileWrite => &["write_file"],
            FolderCreate => &["create_folder"],
            FileMove => &["move_path"],
            FileDelete => &["delete_path"],
            Command => &["run_command"],
            App => &["open_app"],
            TerminalFile => &["show_file_in_terminal"],
            WebSearch => &["web_search"],
            WebRead => &["browse_page"],
            Download => &["download_file"],
            Upload => &["upload_file"],
            MemoryWrite => &["remember_preference"],
            MemoryRead => &["list_saved_preferences"],
            HistorySearch => &["search_chat_history"],
        }
    }
}

fn has(req: &str, words: &[&str]) -> bool {
    words.iter().any(|w| req.contains(w))
}

/// Port of `_select_tools`: keyword routing, scale with request breadth.
pub fn route(request: &str) -> Vec<ToolGroup> {
    let req = request.to_lowercase();
    let mut groups = Vec::new();
    let mentions_file = has(
        &req,
        &[
            "file",
            "files",
            "folder",
            "folders",
            "directory",
            "directories",
            "document",
        ],
    );
    let mentions_web = has(
        &req,
        &[
            "web", "website", "webpage", "internet", "online", "url", "http",
        ],
    );
    let wants_terminal_file = req.contains("terminal")
        && has(&req, &["cat", "output", "print", "display"])
        && (mentions_file || req.contains(".txt") || req.contains(".md"));

    if mentions_file
        && has(
            &req,
            &[
                "list",
                "find",
                "search",
                "locate",
                "show",
                "look for",
                "what is in",
                "what's in",
            ],
        )
    {
        groups.push(ToolGroup::FileList);
    }
    if !wants_terminal_file
        && has(
            &req,
            &[
                "read file",
                "read it",
                "open file",
                "read the",
                "summarize file",
                "contents of",
                "show me the content",
                "cat ",
                "print file",
            ],
        )
    {
        groups.push(ToolGroup::FileRead);
    }
    if mentions_file
        && has(
            &req,
            &["write", "edit", "modify", "update", "save", "create file"],
        )
    {
        groups.push(ToolGroup::FileWrite);
    }
    if has(
        &req,
        &[
            "create folder",
            "make folder",
            "create directory",
            "make directory",
        ],
    ) {
        groups.push(ToolGroup::FolderCreate);
    }
    if has(&req, &["move", "rename", "reorganize", "reorganise"])
        && (mentions_file || req.contains("folder"))
    {
        groups.push(ToolGroup::FileMove);
    }
    if has(&req, &["delete", "remove", "trash"]) && (mentions_file || req.contains("folder")) {
        groups.push(ToolGroup::FileDelete);
    }
    if wants_terminal_file {
        groups.push(ToolGroup::TerminalFile);
    }
    if has(
        &req,
        &[
            "run command",
            "execute command",
            "terminal command",
            "shell command",
            "run this command",
        ],
    ) {
        groups.push(ToolGroup::Command);
    }
    if has(
        &req,
        &[
            "open app",
            "launch app",
            "start app",
            "open firefox",
            "open chromium",
            "open calculator",
        ],
    ) || (req.contains("open terminal") && !wants_terminal_file)
    {
        groups.push(ToolGroup::App);
    }
    if mentions_web && has(&req, &["search", "look up", "find"]) {
        groups.push(ToolGroup::WebSearch);
    }
    if mentions_web && has(&req, &["open", "visit", "browse", "read", "summarize"]) {
        groups.push(ToolGroup::WebRead);
    }
    if req.contains("download") {
        groups.push(ToolGroup::Download);
    }
    if req.contains("upload") {
        groups.push(ToolGroup::Upload);
    }
    if has(
        &req,
        &[
            "remember that",
            "remember this",
            "remember i",
            "remember my",
            "save my preference",
            "save this preference",
            "remember my workflow",
        ],
    ) {
        groups.push(ToolGroup::MemoryWrite);
    }
    if has(
        &req,
        &[
            "what do you remember",
            "what have you saved",
            "my saved preferences",
            "my saved workflows",
            "list my preferences",
        ],
    ) {
        groups.push(ToolGroup::MemoryRead);
    }
    if has(
        &req,
        &[
            "what did we work on",
            "what have we worked on",
            "what were we working on",
            "previous session",
            "last session",
            "last month",
            "chat history",
            "conversation history",
            "what did we build",
            "from last time",
            "older conversation",
            "past conversation",
        ],
    ) {
        groups.push(ToolGroup::HistorySearch);
    }
    groups
}

/// OpenAI tool schemas filtered by an agent's explicit tool allowlist.
pub fn tool_schemas_for_agent(groups: &[ToolGroup], allowed: &[String]) -> Vec<Value> {
    let all = tool_schemas(groups);
    all.into_iter().filter(|schema| {
        schema["function"]["name"].as_str().is_some_and(|name| allowed.iter().any(|a| a == name))
    }).collect()
}

/// OpenAI tool schemas for the selected groups.
pub fn tool_schemas(groups: &[ToolGroup]) -> Vec<Value> {
    let mut names: Vec<&str> = groups
        .iter()
        .flat_map(|g| g.names().iter().copied())
        .collect();
    names.sort_unstable();
    names.dedup();
    names.into_iter().map(schema_for).collect()
}

fn schema_for(name: &str) -> Value {
    let (desc, props): (&str, Value) = match name {
        "list_files" => ("List files and folders in an allowed directory.", json!({"path": {"type": "string", "description": "Defaults to the workspace"}})),
        "search_files" => ("Find files by name in an allowed folder.", json!({"query": {"type": "string"}, "path": {"type": "string"}})),
        "read_file" => ("Read a UTF-8 text file inside an allowed folder (up to 200 KB).", json!({"path": {"type": "string"}})),
        "write_file" => ("Create or update a UTF-8 text file. Updating needs confirm=true.", json!({"path": {"type": "string"}, "content": {"type": "string"}, "append": {"type": "boolean"}, "confirm": {"type": "boolean"}})),
        "create_folder" => ("Create a folder inside an allowed folder.", json!({"path": {"type": "string"}})),
        "move_path" => ("Move or rename a path. Needs confirm=true.", json!({"source": {"type": "string"}, "destination": {"type": "string"}, "confirm": {"type": "boolean"}})),
        "delete_path" => ("Delete a path permanently. Needs confirm=true.", json!({"path": {"type": "string"}, "confirm": {"type": "boolean"}})),
        "run_command" => ("Run a read-only diagnostic command. Other commands need confirm=true.", json!({"command": {"type": "string"}, "cwd": {"type": "string"}, "confirm": {"type": "boolean"}})),
        "open_app" => ("Launch an allowed desktop app (firefox, chromium, terminal, file manager, editor, calculator).", json!({"app": {"type": "string"}})),
        "show_file_in_terminal" => ("Show a text file in a read-only terminal window.", json!({"path": {"type": "string"}})),
        "web_search" => ("Search the web via DuckDuckGo.", json!({"query": {"type": "string"}})),
        "browse_page" => ("Read a public http(s) page.", json!({"url": {"type": "string"}})),
        "download_file" => ("Download an http(s) file up to 50 MB.", json!({"url": {"type": "string"}, "path": {"type": "string"}})),
        "upload_file" => ("Upload a workspace file via multipart POST. Needs confirm=true.", json!({"url": {"type": "string"}, "path": {"type": "string"}, "confirm": {"type": "boolean"}})),
        "remember_preference" => ("Save a short preference or workflow when the user explicitly asks.", json!({"text": {"type": "string"}, "category": {"type": "string"}})),
        "list_saved_preferences" => ("List saved preferences and workflows.", json!({})),
        "search_chat_history" => ("Search saved conversation history.", json!({"query": {"type": "string"}})),
        _ => ("", json!({})),
    };
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": desc,
            "parameters": {
                "type": "object",
                "properties": props,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_schema_contains_only_allowed_tools() {
        let groups = vec![ToolGroup::FileRead, ToolGroup::FileWrite];
        let allowed = vec!["read_file".to_string()];
        let schemas = tool_schemas_for_agent(&groups, &allowed);
        assert_eq!(schemas.len(), 1);
        assert_eq!(schemas[0]["function"]["name"], "read_file");
    }

    #[test]
    fn simple_chat_selects_nothing() {
        assert!(route("How are you?").is_empty());
    }

    #[test]
    fn list_request_selects_file_list() {
        let g = route("List the files in the project.");
        assert_eq!(g, vec![ToolGroup::FileList]);
    }

    #[test]
    fn history_request_selects_history_search() {
        let g = route("What did we work on last month?");
        assert_eq!(g, vec![ToolGroup::HistorySearch]);
    }

    #[test]
    fn terminal_cat_selects_only_terminal_file() {
        let g = route(
            "Open terminal in ~/Documents/ and cat recomendation.txt file to output in terminal",
        );
        assert_eq!(g, vec![ToolGroup::TerminalFile]);
    }

    #[test]
    fn multi_part_selects_superset() {
        let g = route("Find a file, read it, then upload it to this website.");
        let names: Vec<_> = g.iter().flat_map(|x| x.names()).collect();
        for n in ["list_files", "search_files", "read_file", "upload_file"] {
            assert!(names.iter().any(|name| **name == n), "missing {n}");
        }
    }
}
