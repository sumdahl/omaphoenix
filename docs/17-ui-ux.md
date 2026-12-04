# 17: A calmer, clearer terminal: colour and layout for the CLI and the terminal app

**Status:** spec, v0.2. Implements DESIGN.md §3, §5.1, §8 and §12 in the terminal; replaces issue #56. Issues: the "UI/UX" group in milestone v0.2.

## Problem

Manish's verdict: "the UI looks very blunt, no colour highlighting". Measured on main:
- **Command line:** no colour at all. `doctor`, `list`, `snapshot`, `restore`, `undo`, `timer`, `init` print plain text; `✓ ! ✗` look the same; `list` prints raw timestamps in ragged columns; `doctor` prints every repo line (37 on the owner's laptop); errors are a plain `error: …`.
- **Terminal app:** the theme reads Omarchy's `colors.toml` but has six tokens and about 74 styled spans in total. Many status marks are uncoloured (Pulse "Automatic snapshots on/off", every Settings ✓/!, Migrate steps), headings are bold with no colour, error toasts look exactly like success toasts, the audit grade is coloured on Pulse but not on Audit, and a theme switch shows only after a restart (DESIGN §2.7 asks for live).

## Principles (from DESIGN.md, applied)

- **Calm by default, loud only when it matters** (§2.4): colour goes on the small mark and the number, never on whole lines or large areas (§5.1).
- **Colour never carries meaning alone:** every coloured mark keeps its glyph and word (`✓ fine`, `! worth a look`, `✗ risk`).
- **The user's theme, not ours:** colours come from the current Omarchy theme; truecolor when the terminal supports it, the 16 ANSI colours otherwise; nothing hardcoded.
- **One look everywhere:** the CLI and the terminal app use the same tokens, marks and words.
- **Scannable in three seconds:** the answer first ("Nothing would be lost in a reinstall"), details after, long lists summarised.

## Tokens

| Token | Theme key | Fallback | Used for |
|---|---|---|---|
| `text` | `foreground` | default | body |
| `text.secondary` | `light_foreground` | default | supporting text |
| `muted` | `muted` / `dark_foreground` | bright black | timestamps, hints, paths after the first |
| `accent` | `accent` | blue | the app name, focus, primary action, links |
| `selection` | `selection` | reversed | selected rows |
| `risk` | `red` | red | ✗ and fail counts |
| `attention` | `yellow` | yellow | ! and warn counts, questions |
| `fine` | `green` | green | ✓, "protected", grade A/B |
| `info` | `cyan` | cyan | progress, ▸ steps, notes |

`NO_COLOR` (any value) turns colour off; `TERM=dumb` too. Bold and dim stay off under `NO_COLOR` only if the terminal is `dumb`.

## Command line

One module, `crates/omaphoenix/src/style.rs` (the ~20-line `Style` pattern from `phx-audit-ui/src/cli/output.rs`, no new dependency), decided once per process: colour only when stdout (or stderr, for `log`) is a terminal and `NO_COLOR` is unset. Every command prints through it; no command writes escape codes itself. `--json` output never goes through it.

- **Marks:** `✓` fine (green), `!` attention (yellow), `✗` risk (red), `▸` step (cyan), `·` muted separator.
- **Headings:** bold, one blank line before a group, never boxes (§12).
- **Errors:** `✗ <what happened>` (red mark), then the next step on its own line, muted `error code: …` only with `--verbose`.
- **`list`:** aligned columns `id  when  changes`, with "2h ago" / "yesterday 21:14" / the date after 7 days; the newest first line marked `← latest`.
- **`doctor`:** the verdict line first (`✓ Nothing would be lost in a reinstall` / `✗ 3 things would be lost in a reinstall`), then one line per area; a long area (more than 5 lines, like repos) shows the first 3 and `… and 34 more (omaphoenix repos)`; `--verbose` shows all.
- **`snapshot`, `restore`, `undo`, `reaudit`:** a coloured summary line at the end (`✓ snapshot 29195fe saved and pushed`), skips in muted text, failures in red with the next step.
- **`timer status`:** `✓ Automatic snapshots: daily · next in 14h` / `! Automatic snapshots are off`.

## Terminal app

- **Theme** (`tui/theme.rs`): all tokens above; follow the theme live by re-reading `colors.toml` when its modification time changes (checked on the existing tick, no extra thread).
- **Every status mark coloured** with the same rules as the CLI, including Pulse, Settings and Migrate.
- **Headings:** accent bold with a muted rule under the section name; a blank line between groups.
- **Toasts:** a kind (`Done`, `Note`, `Error`); errors use the risk colour and stay until dismissed; done/note fade after 5 s as today.
- **Severity words** (DESIGN §3): `risk`, `worth a look`, `note`, `fine`, `skipped`, in place of FAIL/WARN in the Audit list (the mark keeps its colour).
- **Grades** coloured the same on Pulse and Audit.
- **Empty states** (§8) always name the one action that fills them, and show its key in accent.
- **Footer hints:** keys in accent, words in muted; the confirm question in attention with `[y/N]`.
- **Sizes:** usable at 80×24, readable at 60×20 (lines truncate with `…`, never wrap mid-word), and on `TERM=linux` (16 colours).

## Out of scope

Animations, mouse support beyond today's, custom fonts, a separate light/dark palette (the theme decides).

## Acceptance

- A test runs a command with colour forced on and off and checks escape codes appear only when on; `NO_COLOR=1` and a pipe give plain text; `--json` is byte-identical to before.
- Snapshot-style tests of `list` and `doctor` text (plain mode) for alignment, relative times and the "… and N more" summary.
- TestBackend tests read the buffer's cell styles: ✓ cells are green, ✗ red, error toasts red; the theme reload test changes `colors.toml` and sees the new accent.
- Existing screen-text tests keep passing (wording changes are updated in the same PR).
- Checked by eye on the owner's laptop in two themes and on a `TERM=linux` console; screenshots in the PR.
