# Specialist agents

RustAI loads each `agents/<agent-id>/AGENT.md` profile. Add a `Description:`, comma-separated `Keywords:`, and explicit comma-separated `Tools:` list, followed by role instructions. Only listed tools are exposed and enforced at dispatch.

Copy `_template` to add an agent. RustAI chooses one specialist for a straightforward request and may hand a complex request to a second relevant specialist. Handoffs run sequentially on the same model/runtime; later agents are restricted to read-only tools. Type `/agents` to reload and list profiles.

The current profiles share the local model endpoint, memory store, and approval-protected tool implementations.
