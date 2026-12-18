# RustAI

A local Rust assistant that connects to an OpenAI-compatible chat API (for example, Ollama) and provides guarded tools for files, apps, terminal diagnostics, web access, and saved preferences.

## Build and run

```bash
cargo build --release
./target/release/rust-ai
```

## Configure

Copy `.env.example` to `.env` and set the model endpoint and options for your environment. Keep `.env` private; it is excluded from Git.

## Agents and skills

RustAI includes specialist agents for freelancers, small businesses, developers, and content creators. The best matching agents and up to three relevant skills are selected for each request. Profiles are editable Markdown files under `agents/` and `skills/`; see their README files and templates. Type `/agents` or `/skills` to reload and list them.

## Commands

Type `/help` in the running assistant for the interactive command list.

## Current scope

Specialist profiles share one RustAI runtime, the configured model endpoint, memory, and permission-guarded tools. Ordinary requests use one specialist. Complex requests can hand off sequentially to a second specialist; follow-up agents receive read-only tools so they can review results without repeating changes. Agents do not run concurrently, avoiding multiple simultaneous model loads on a local PC. The default model endpoint is local Ollama.
