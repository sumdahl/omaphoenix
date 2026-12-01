# F-035: the post-update snapshot gives up when the daily one is running

| | |
|---|---|
| Product | OmaPhoenix |
| Version | 0.1.2 |
| Found | 2026-12-01, Sumiran's laptop: `omarchy update` while the daily timer's catch-up run was taking a snapshot |
| Severity | medium |
| Status | fixed in the next release |

## What happens

`omarchy update` prints `error: a snapshot or restore is already running (maybe the automatic one); try again when it finishes` and `Hook failed: …/post-update.d/90-omaphoenix-snapshot`. The update's changes are not snapshotted until the next timer run. The running snapshot started mid-update, so it holds the system before the update finished (here: before the mise and AUR steps).

## Reproduce

1. Start `omaphoenix snapshot` (or let the timer start it).
2. While it runs, start a second `omaphoenix snapshot`: it fails at once with the error above.

## Cause

A snapshot takes an exclusive lock on the repo and gave up immediately when another run held it. On a laptop that was off at midnight, the timer's catch-up run (`Persistent=true`) fires right after boot, which is also when people run updates.

## Workaround

Run `omaphoenix snapshot` after the update finishes.

## Fix

A snapshot that finds the lock held logs `another snapshot is running; waiting for it to finish`, waits up to 10 minutes for it (a full snapshot takes about a minute), then takes its own snapshot, so the state after the update is captured. Only after 10 minutes does it give up with the same error. The TUI and the desktop app run the same command in the background, so they don't freeze while it waits. Test: `lock_within_waits_for_the_running_snapshot_and_gives_up_after_the_limit`.

## Not a problem: memory

systemd reported a 4.1 GB memory peak for that run. Measured per process on the same laptop: `omaphoenix` itself peaks at 7 MB, and all its processes together at 75 MB (the largest are `pacman` queries, about 59 MB). The rest is page cache from reading the configs and git objects, which systemd charges to the service and the kernel reclaims under pressure.
