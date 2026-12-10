---
name: skillterm
description: Get accurate Agent Skills for any CLI or product with the `skillterm` command, so you use real flags instead of guessing. Use before running an unfamiliar command-line tool, when you're unsure of a CLI's syntax, when the user wants a skill for an internal or team CLI, or when asked to find, install, create, update or remove agent skills. Triggers on "is there a skill for", "install a skill", "make a skill for our CLI", "skillterm".
metadata:
  version: "1.0.0"
  generator: skillterm
---

# skillterm for agents

`skillterm` finds, installs and writes Agent Skills (SKILL.md) and puts them where you load skills. Add `--json` to every command. It never prompts when it isn't attached to a terminal.

Run each `skillterm` command on its own: don't chain it with `;`, `&&` or `echo $?`. Your harness already reports a non-zero exit code, `--json` errors include `error.exit_code`, and a plain `skillterm ...` command is what users usually pre-approve.

## Before using an unfamiliar CLI

1. Already have it? `skillterm list --json` (or `skillterm show <tool> --json`).
2. Ready-made one? `skillterm search <tool or topic> --json`, then `skillterm install <install> --json` with the `install` field of the result you pick. Free, takes seconds, files are hash-checked.
3. Nothing suitable, and the tool is installed here? `skillterm generate <tool> --json`. It reads the tool's own `--help` (and subcommands) and man page, then calls an LLM:
   - it takes 1–3 minutes, so use a timeout of at least 600 seconds;
   - it costs the user money (the result includes `cost_usd` when known), so tell them;
   - not installed locally: add `--from-url <official docs URL>` (repeatable);
   - add `--instructions "..."` for team conventions, `--name` to choose the skill name.
4. Use it now: `skillterm show <name> --raw` prints the SKILL.md. Most agents only load new skills in the next session, so read it yourself for the current task.

## Where skills go

skillterm detects which agent is running it and installs where that agent reads skills (Codex: `~/.agents/skills`; Claude Code: `~/.claude/skills`). If your sandbox can't write there, it uses this repository's project folder (`.agents/skills` or `.claude/skills`) and says so. Every JSON result has `path` and `loaded_by`.

**If the sandbox protects both folders** (Codex keeps `.agents/` read-only), skillterm still fetches, verifies or generates the skill, stages it in a temp folder, and exits **5** with `"staged": true`:

- use it right away by reading the file in `use_now`;
- to make it permanent, run `finish_with` with the user's approval (or ask the user to run it);
- don't re-run `generate` after exit 5: the skill is already written and paid for.

- Share with the repo's other users: add `--project`, then commit the folder.
- Target a specific agent: `--agent codex|claude|gemini|cursor|opencode|agents`.
- `--skills-dir <folder>` overrides everything.

## Keep skills current

- `skillterm list --outdated --json`, then `skillterm update --all --json`.
- `update` won't overwrite a skill with local edits (`action: kept_local_changes`); only pass `--force` if the user agrees to lose them.

## Exit codes

| Code | Meaning | What to do |
|---|---|---|
| 0 | Success | |
| 1 | Error | Read `error.message` |
| 2 | Bad usage | Fix the arguments (`skillterm <command> --help`) |
| 3 | Network | No network in your sandbox? Ask for network access or tell the user |
| 4 | Login, API key or payment needed | Tell the user; don't try to log in yourself |
| 5 | Staged, not installed (sandbox) | Read `use_now`; run `finish_with` with approval |

With `--json`, errors are `{"error": {"message", "exit_code", "hint"}}` on stdout.

## Rules

- Ask before `generate` (it spends money) unless the user already asked for a skill to be made.
- Never run `skillterm auth login`, `publish`, or `config set` unless the user asks.
- `remove` needs `--force` when not in a terminal; only remove skills the user asked about.
- `skillterm assist` and `init` are for people at a shell prompt; you don't need them.
- Review a generated skill before relying on it, like any code.

## Commands

| Command | Use |
|---|---|
| `skillterm list --json` | Installed skills |
| `skillterm search <query> --json` | Installed + registries (community, AgentSkillsPro) |
| `skillterm install <source> --json` | `name`, `pro:slug`, `gh:owner/repo/path@ref`, a `.git` URL, or a local folder/archive |
| `skillterm generate <tool> --json` | Write a skill from the tool's own docs |
| `skillterm show <name> --raw` | Print a skill |
| `skillterm update [name\|--all] --json` | Update from the original source |
| `skillterm remove <name> --force --json` | Delete a skill |
| `skillterm doctor --json` | What skillterm detected: LLM, folders, registries |
| `skillterm guide` | This guide |
