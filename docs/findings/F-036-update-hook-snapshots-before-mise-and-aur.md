# F-036: the post-update snapshot misses mise and AUR updates

| | |
|---|---|
| Product | OmaPhoenix |
| Version | 0.1.2 |
| Found | 2026-12-04, Sumiran's laptop: `omarchy update` printed `✓ snapshot` while mise was still downloading codex; on 2026-12-01 postman-bin (AUR) was updated after the snapshot too |
| Severity | medium |
| Status | fixed in the next release |

## What happens

The snapshot OmaPhoenix takes after `omarchy update` holds the system packages but not the mise tools or AUR packages that the same update installs. They are captured only by the next timer run.

## Reproduce

1. `omaphoenix timer on daily` (which writes `~/.config/omarchy/hooks/post-update.d/90-omaphoenix-snapshot`).
2. Run `omarchy update` with a mise tool or AUR package out of date: `✓ snapshot` is printed before `Update mise tools` and `Update AUR packages`.

## Cause

`omarchy-update` runs `omarchy-hook post-update` after the system packages and service restarts, then updates mise tools and AUR packages, then checks the boot files. The hook ran `omaphoenix snapshot` straight away.

## Workaround

Run `omaphoenix snapshot` after the update finishes.

## Fix

The hook queues the snapshot instead of taking it: `systemd-run --user` starts a transient unit, `omaphoenix-after-update`, that waits with `flock` for the lock `omarchy-update` holds for the whole update (`$XDG_RUNTIME_DIR/omarchy-update.lock`), then snapshots. The update prints `omaphoenix: snapshot queued for when the update finishes`; the result is in `journalctl --user -u omaphoenix-after-update`, and a failure sends a desktop notification. A transient unit and not `&`: a child of the hook inherits the update's open lock and would wait on itself. A second run while one is queued adds nothing. Without a user systemd the hook snapshots at once, as before.

Upgrades need no step: every snapshot replaces the 0.1.x hook text with the new one, and leaves a hook the user edited alone.

Checked: tests `the_update_hook_waits_for_the_whole_update_and_falls_back_to_a_direct_snapshot` and `an_upgrade_rewrites_the_old_update_hook_but_not_one_the_user_edited`; and the generated hook run twice inside a shell holding the update lock, as `omarchy-update` does, with a stand-in binary: both runs printed "queued", and the binary ran once, 2 ms after the lock was released.
