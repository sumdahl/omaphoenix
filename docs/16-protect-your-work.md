# 16: Protect your work

**Status:** spec, v0.2. Issues: see the "Protect your work" group in milestone v0.2.

## Problem

A snapshot keeps the user's setup, not their code. Git repos under `~` with uncommitted changes, unpushed commits or no remote at all are lost on a reinstall. Today `doctor` lists them as `repos:` risks and the terminal app shows the first four on Pulse, but nothing helps the user act, and nothing asks before a restore or a migration.

Two bugs in today's scan (`doctor/repos.rs`) hide risks:
- A repo git refuses to read (`safe.directory`, "dubious ownership") counts as fully pushed, because a failed `rev-list` returns "no risk".
- A new repo with no commits but files in it is never flagged.

## Goal

When work exists only on this machine, OmaPhoenix says so calmly, shows exactly what is at risk, and with one confirmation commits it on the current branch and pushes it, creating a private GitHub repo when there is no remote. It never force-pushes, never commits a secret, never changes a branch, and never acts without a yes. The same flow works from the command line for scripts and AI agents.

## Behaviour

### What counts as at risk

A repo under `~` (the same walk and skip list as today: depth below 4, no dot-directories, no `REPO_SCAN_SKIP`) is at risk when any of these hold:
- it has commits and no remote;
- commits on any branch that no remote has;
- uncommitted changes (staged, modified, untracked not ignored, conflicted);
- an unborn branch with files in it;
- git can't read it (reported as at risk, with git's reason).

Skipped: submodules (their superproject is checked), the snapshot repo itself, repos the user snoozed (until the snooze ends).

### The repo state

One `git status --porcelain=v2 --branch -z` call per repo, plus `git remote` and two `rev-list` counts, parsed into types at the edge:

```rust
pub struct RepoState { path, name /* "~/x" */, head: Head, upstream: Upstream, remotes: Vec<String>,
                       commits: u64, unpushed: u64, changes: Changes, op: Option<Op>, error: Option<String> }
pub enum Head { Branch(String), Detached(String), Unborn(String) }
pub enum Upstream { None, Gone(String), Tracking { name: String, ahead: u64, behind: u64 } }
pub struct Changes { staged: u32, modified: u32, untracked: u32, conflicted: u32 }
pub enum Op { Merge, Rebase, CherryPick, Revert }
```

`doctor` keeps its messages and its `--json` shape byte for byte ("no remote at all (N commits exist only here)", "N unpushed commit(s), M uncommitted change(s)"); new states only append (", not on a branch", ", rebase in progress", "can't be read: …").

### Protecting one repo

`plan` is read-only and never touches the network. `protect` does the plan, then commits, then pushes.

1. **Refuse** (each with a reason code and the exact command that fixes it): not a repo · outside `~` · the snapshot repo · unreadable · detached HEAD · merge/rebase/cherry-pick/revert in progress · conflicts · no `user.name`/`user.email` (OmaPhoenix never sets an identity) · more than 5000 untracked files.
2. **Choose files.** Tracked changes (`git add -u`). Untracked files from `git ls-files --others --exclude-standard`, so `.gitignore` is respected, staged by explicit path in chunks (never `git add -A`). Left out, with the reason shown: build output (`node_modules`, `target`, `dist`, `build`, `.venv`, `__pycache__`, `.next`) even without a `.gitignore`, files over 50 MiB, and paths the user excluded.
3. **Check for secrets** before anything is written: untracked files with the snapshot's own check (`has_secret_shape`), tracked changes by running their diff through `SECRET_SHAPE`, and unpushed commits with the check `gitdirs/bundle.rs` uses. Any hit stops the run and names the paths, never the value. The user can exclude a flagged file and continue; a secret already inside an unpushed commit can't be excluded and stops the push (the fix is the user's: rewrite that commit).
4. **Commit** on the current branch with the user's message (default: `Work in progress (saved by OmaPhoenix before a reinstall)`). Hooks run; a failing hook, or failed GPG signing, stops with git's last lines. Time limit 2 minutes.
5. **Push** with a normal `git push` (never `--force`): to the upstream, or `-u origin <branch>` when there is none or it is gone (the only remote if there is no `origin`; several remotes and no upstream stops and asks which). Time limit 5 minutes. Without a terminal, SSH runs in batch mode so it fails instead of hanging on a passphrase.
6. **Rejected push** (the remote has newer work): the commit stays, nothing is forced, and the result says "Your commit is saved here. The remote has newer work: run `git pull --rebase` in ~/x, then protect again."
7. **No remote**: only when the user says yes for that repo. Needs `gh` installed and logged in; creates a **private** repo (`<gh user>/<folder name>` unless named), adds it as `origin`, pushes with `-u`. Never creates a public repo, never changes an existing remote.

### Command line (for people, scripts and AI agents)

```
omaphoenix repos [--all] [--json]
omaphoenix repos protect <PATH> [-m MSG] [--exclude PATH]... [--create-remote [OWNER/NAME]]
                                [--no-verify] [--dry-run] [--json]
omaphoenix repos snooze <PATH> [--days N | --forever | --clear]
```

- `repos` lists at-risk repos (`--all`: every repo) and always exits 0; `doctor` is the command that fails on risks.
- `repos protect` never prompts. Exit 0: `protected`, `nothing-to-do` or `planned` (dry run). Exit 1: anything else; the JSON `reason` is the contract.
- `repos snooze` hides a repo from reminders for 7 days by default.

`repos protect --json`:
```json
{"path":"/home/u/x","outcome":"blocked","reason":"secret","message":"…","branch":"main",
 "commit":null,"pushed_to":null,"remote_created":null,
 "files":[{"path":"src/a.rs","status":"modified","bytes":120}],
 "left_out":[{"path":"node_modules/","why":"build-output"}],"secrets":["config/.env"]}
```
`outcome`: `protected` · `nothing-to-do` · `planned` · `blocked` · `committed-not-pushed`.
`reason`: `not-a-repo` · `outside-home` · `snapshot-repo` · `unreadable` · `detached-head` · `operation-in-progress` · `conflicts` · `no-identity` · `too-many-untracked` · `secret` · `secret-in-commits` · `no-remote` · `choose-remote` · `gh-missing` · `gh-unauthenticated` · `hook-failed` · `signing-failed` · `push-rejected` · `push-auth` · `timeout`.

`repos --json`: `[{"path","name","head":{"branch":"main"}|{"detached":"abc1234"}|{"unborn":"main"},"upstream":null|"origin/main","upstream_gone":false,"ahead","behind","remotes":[],"commits","unpushed","changes":{"staged","modified","untracked","conflicted"},"operation":null|"rebase","risk":"…","snoozed_until":null,"error":null}]`

The agent skill (`share/skills/omaphoenix/protect.md`) tells agents to run `--dry-run --json` first, show the user the plan (files, left-out, secrets, where it pushes), and only then run it with the user's OK; and never to pass `--no-verify` or `--create-remote` unless the user asked.

### Terminal app

- **Pulse banner**, above Health, when any unsnoozed repo is at risk: `! 3 git repos hold work that exists only on this machine.   p protect · x not now`. `x` hides it until the app is reopened. Not a popup: it never blocks anything.
- **Protect sheet** (`p` on Pulse, the palette entry "Protect your work", Migrate's step): every at-risk repo, one line each (`~/proj  main  2 unpushed · 3 changed · no remote`).
  - `Enter`: the plan for that repo: branch and where it pushes, files with a diff stat, files left out and why, files that look like secrets.
  - `m` edit the message · `e` exclude the highlighted flagged file · `l` remind me in 7 days · `Esc` back.
  - `c` asks "Commit 4 files on main and push to origin/main? [y/N]"; `g` (no remote) asks "Create a private GitHub repo you/proj and push? [y/N]". Yes hands the terminal to `omaphoenix repos protect …` so hooks, GPG pinentry and SSH passphrases work; Enter returns and the list refreshes.
- **Before a restore** (Timeline `r`): the question adds "3 repos have work only here (p protects first)."
- **Migrate**: new step 3 "Protect your work", before "Take a snapshot".

### Elsewhere

- `restore` (not `--dry-run`) on the command line prints one warning to stderr with the count and `omaphoenix repos`, then continues: the installer runs restore after its own question, so this must not block it.
- The daily login notification adds one line when unsnoozed repos are at risk ("N git repos hold work that exists only here. Open omaphoenix and press p."). A changing count alone doesn't notify again.
- `doctor` walks `~` once for both its findings and the TUI's repo list.

## Out of scope

Bare repos (no work tree). Pulling or rebasing for the user. Choosing files one by one (exclude covers the need). A `--no-push` mode. Add them if users ask.

## Acceptance

- The two scan bugs are fixed and tested.
- `doctor` output and `doctor --json` are unchanged for repos that were already flagged.
- Each refusal above has a test with a real git repo; push tests use a local bare remote; a rejected push leaves the remote unchanged.
- A secret-shaped value in a changed file blocks the run and nothing is committed; excluding that file commits the rest.
- `--dry-run` changes nothing (`git status` and `HEAD` identical before and after).
- Terminal app tests (TestBackend): banner shown and dismissed; `p` → `Enter` → `c` → `y` hands over the right command; restore question mentions repos; Migrate fits 80×24.
- One pty smoke test: a temp home with an unpushed repo shows the banner.
- docs/15, the README command table and the skill are updated in the same PR.
