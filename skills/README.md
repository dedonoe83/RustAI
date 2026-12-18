# RustAI skills

Add one skill per folder under `skills/`, with a `SKILL.md` file. Each file should start with a one-line description and comma-separated keywords:

```markdown
# Skill title
Description: What this skill helps with.
Keywords: request terms, related phrase

## Instructions
Specific steps and boundaries for the skill.
```

RustAI scores keywords and description terms against the current request, then includes only the top three matching skills. This keeps unrelated instructions out of the model context. Use `/skills` to reload and list the library; adding or editing skills does not require recompiling. Keep instructions focused and never include passwords, API keys, or other secrets.
