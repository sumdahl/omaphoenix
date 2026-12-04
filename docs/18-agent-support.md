# 18: OmaPhoenix for AI agents

**Status:** spec, v0.2. Builds on #43–#47; issues: the "Agents" group in milestone v0.2.

## Goal

An AI coding agent (Claude Code, Codex, Gemini CLI, Hermes or any tool that runs shell commands) can do everything a person can, from the command line, without a terminal UI, without guessing at text output, and without ever doing something the user did not approve. The agent learns how from the skills the installer links (`share/skills/omaphoenix`, `share/skills/omaphoenix-audit`).

## Where it stands (main, 2026-12-04)

Works without a terminal: `snapshot`, `list`, `doctor [--json]`, `reaudit`, `timer`, `undo [--dry-run]`, `restore [--dry-run]`, `select --all`, `init`, `audit`. Gaps:
1. `--json` only on `doctor` (and audit to a file). Text output and free-text errors elsewhere.
2. The selection can only be chosen in the terminal app or all at once (`--all`); nothing lists items and their state.
3. A restore dry run and the real run are not tied together: what the user approved may not be what runs.
4. Restore and undo call `sudo` mid-run; an agent can't answer the password prompt.
5. Secrets need a terminal or `OMAPHOENIX_PASSPHRASE`, which the skill forbids agents to set.
6. Audit JSON goes to a file only; accepting a risk, history and export are terminal-app-only.
7. No redacted report for bug reports (#47).
8. The skills still mention the desktop apps (removed by ADR-0028).

## The contract

### Output

- **Every command takes `--json`** and then prints exactly one JSON document on stdout (an object, or an array for lists), nothing else on stdout; progress and warnings go to stderr as today. Field names are `snake_case`, stable within a minor version; new fields may be added, none removed or renamed without a changelog entry.
- **Errors with `--json`:** `{"error":{"code":"not-initialised","message":"…","hint":"omaphoenix init"}}` on stdout, exit 1. Codes are kebab-case and listed in the skill; the message is for people and may change.
- **Exit codes:** 0 success · 1 the operation failed or found risks (`doctor`, `reaudit`, `audit`) · 2 bad usage (clap's default).
- **Never colour or decorate JSON** (docs/17).

### Commands and flags (new or changed)

| Need | Command |
|---|---|
| Snapshots as data | `list --json` (#43) |
| Take one, know what changed | `snapshot --json` (#44) |
| What is and isn't backed up | `select --list --json` (#46): every detected item with `id`, `category`, `selected`, `reviewed`, `reason` |
| Change the selection without the UI | `select --include ID... / --exclude ID... [--dry-run] [--json]` (globs as in `selection.conf`); marks the items reviewed |
| Plan a restore | `restore --dry-run --json` returns the plan and a `plan_id` (hash of snapshot id, items and actions) |
| Run exactly the approved plan | `restore --plan-id ID [--json]`: refuses with `plan-changed` if the plan no longer matches (#45) |
| Undo the same way | `undo --dry-run --json` → `undo --plan-id ID` (#45) |
| Privileged steps | before running, the plan lists `needs_sudo: true` steps; with no cached sudo and no terminal, those stages are skipped with `needs-sudo` and the rest runs. The skill tells the agent to ask the user to run `sudo -v` first |
| Repos at risk | `repos --json`, `repos protect --dry-run --json`, `repos protect` (docs/16) |
| Audit as data | `audit --json -` writes the finding contract to stdout; `audit history --json`; `audit accept ID --reason TEXT` and `audit export --format md|json` reach the TUI-only features |
| Bug report | `report [--json]` (#47): versions, `doctor`, the last run's errors, redacted paths and no secrets |
| Secrets | unchanged: an agent never handles the passphrase. It asks the user to run `omaphoenix secrets init` themselves (in Claude Code: type `! omaphoenix secrets init`) |

### Safety rules the skills enforce

- Read before writing: `doctor --json`, `list --json`, `select --list --json` first.
- Every change that touches the machine or a remote (`restore`, `undo`, `repos protect`, `select --include/--exclude`, `timer on/off`, `init --github`) is shown to the user as a plan first and run only after the user says yes, with the `plan_id` where one exists.
- Never: set `OMAPHOENIX_PASSPHRASE`, pass `--no-verify` or `--create-remote` unless asked, change or delete the snapshot repo's remote, run `sudo` itself, print a secret or a file flagged as secret-shaped.
- Report the `error.code`, not a paraphrase, when something fails.

### Skills

- Remove every desktop-app mention; the terminal app is "the app".
- Add `agents.md`: the JSON contract, error codes, the plan-then-confirm flow, and examples for the common jobs (back up now, what would a reinstall lose, restore onto a new laptop, protect my repos, why did last night's snapshot fail).
- The installer already links the skills into `~/.claude/skills`, `~/.agents/skills` and `~/.hermes/skills`; check which directories Codex, Gemini CLI and Cursor read and add them to `agent_skill_dirs`.

## Acceptance

- Every command in the table has a test that parses its `--json` output with `serde_json` and checks the documented fields, and a test for one error code.
- `restore --plan-id` with a stale id refuses and changes nothing.
- No command prompts when stdin is not a terminal; a pty-free test runs each command with stdin closed and a 10 s limit.
- The skills mention no desktop app (a CI grep), and `agents.md` lists every error code the code can return (a test compares the two).
