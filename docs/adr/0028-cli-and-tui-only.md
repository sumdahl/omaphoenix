# ADR-0028: CLI and terminal app only; the desktop apps are removed now

- **Status:** Accepted
- **Date:** 2026-12-04
- **Decided by:** Sumiran Dahal, with Manish Karki's agreement

## Context
ADR-0025 froze the desktop apps and planned to remove them in 0.3. Since then every new feature (the restore picker, protecting unpushed work, colour and layout) has been designed for the terminal, the two Slint apps and the Tauri spike still cost a required CI job, a release job, their own lockfiles, RUSTSEC ignores and an installer prompt that defaults to Yes, and no user has asked for them. Manish, who co-owns the audit desktop app, agreed to drop them.

## Decision
OmaPhoenix ships two front ends over one Rust core: the command line and the terminal app (`omaphoenix tui`).

1. ADR-0025 is accepted, and its step 3 moves up: `apps/omaphoenix-gui`, `apps/omaphoenix-audit-gui` and the spike `crates/omaphoenix-desktop` (with `ui/desktop`) are removed in v0.2, not 0.3.
2. The installer stops installing them and removes binaries and launchers that earlier versions installed. The terminal app keeps its launchers and icons.
3. CI drops the `gui` job; the owner removes `gui` from main's required checks in the same change. The release drops its desktop build.
4. Every user-facing feature must be reachable in the terminal app (docs/15), and every feature must be usable by an AI agent from the command line (docs/18).

## Consequences
- One place to build and test each feature; faster CI; no Slint license attribution (ADR-0020) to carry.
- Users who preferred a window use the terminal app, which still opens from the app launcher.
- Supersedes ADR-0007 and the desktop parts of ADR-0019 and ADR-0020. ADR-0025's step 2 (one terminal app with the audit folded in) still stands.
