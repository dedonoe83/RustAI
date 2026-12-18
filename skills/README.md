# RustAI skills

Add one skill per folder. Copy `_template` and rename the copied folder, then edit its `SKILL.md`. For example:

```text
skills/
  _template/SKILL.md
  my-workflow/SKILL.md
```

Use plain Markdown. Describe when the skill applies and the steps RustAI should follow. Skills are included in the assistant instructions for each user turn. Run `/skills` to reload and list them; adding a folder does not require recompiling RustAI.

Keep skills focused and concise. Do not put passwords, API keys, or other secrets in skill files.
