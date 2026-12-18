use crate::history::History;

/// Tool-facing wrapper over old-conversation search (matches `search_chat_history`).
pub fn search_chat_history(history: &History, query: &str) -> String {
    history.search(query, 12)
}
