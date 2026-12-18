# RustAI

A local Rust assistant that connects to an OpenAI-compatible chat API (for example, Ollama) and provides guarded tools for files, apps, terminal diagnostics, web access, and saved preferences.

## Build and run

```bash
cargo build --release
./target/release/rust-ai
```

## Configure

Copy `.env.example` to `.env` and set the model endpoint and options for your environment. Keep `.env` private; it is excluded from Git.

## Skills

Add a folder under `skills/` containing a `SKILL.md` file. See [skills/README.md](skills/README.md) and `skills/_template/SKILL.md`. Type `/skills` in the assistant to reload and list skill files.

## Commands

Type `/help` in the running assistant for the interactive command list.
