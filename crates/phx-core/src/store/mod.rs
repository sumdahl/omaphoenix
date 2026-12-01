//! Snapshots as commits in a git repository, read back with `git archive`.

mod archive;
mod history;
#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::sys::{self, CmdError};

pub use archive::untar;

/// Why a store operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// A git command failed.
    #[error(transparent)]
    Git(#[from] CmdError),
    /// Filesystem trouble.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// Another run holds the repo lock.
    #[error(
        "a snapshot or restore is already running (maybe the automatic one); try again when it finishes"
    )]
    Locked,
    /// No snapshot matches.
    #[error("{0}")]
    NotFound(String),
    /// A snapshot archive tried to write outside the extraction directory.
    #[error("refusing path outside the snapshot: {0}")]
    Traversal(String),
}

/// The snapshot repository.
#[derive(Clone, Debug)]
pub struct Repo {
    /// Its working tree.
    pub dir: PathBuf,
}

/// One snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Short commit hash.
    pub id: String,
    /// ISO 8601 commit date.
    pub time: String,
    /// Commit subject.
    pub subject: String,
}

/// The repo lock; released on drop.
#[derive(Debug)]
pub struct Lock {
    _file: File,
    /// Git lock files left by an interrupted run, removed when the lock was taken.
    pub cleared: Vec<PathBuf>,
}

impl Repo {
    fn git(&self, args: &[&str]) -> Result<String, CmdError> {
        let mut cmd = vec!["git"];
        cmd.extend_from_slice(args);
        sys::output(Some(&self.dir), &cmd)
    }

    /// Whether `init` (or a clone) has run.
    #[must_use]
    pub fn exists(&self) -> bool {
        self.dir.join(".git").exists()
    }

    /// Creates the repo, optionally with an `origin` remote.
    ///
    /// # Errors
    /// When git or the filesystem fails.
    pub fn init(&self, remote: &str) -> Result<(), StoreError> {
        create_private_dir(&self.dir)?;
        self.git(&["init", "-q", "-b", "main"])?;
        if !remote.is_empty() {
            self.git(&["remote", "add", "origin", remote])?;
        }
        Ok(())
    }

    /// Clones an existing snapshot repo (a fresh machine).
    ///
    /// # Errors
    /// When the clone fails.
    pub fn clone_from(url: &str, dir: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = dir.parent() {
            create_private_dir(parent)?;
        }
        let dir_s = dir.to_string_lossy();
        let mut argv = vec!["git"];
        argv.extend_from_slice(sys::git_auth());
        argv.extend_from_slice(&["clone", "-q", "--", url, &dir_s]);
        sys::output(None, &argv)?;
        Ok(Self {
            dir: dir.to_path_buf(),
        })
    }

    /// The `origin` URL, or empty.
    #[must_use]
    pub fn remote(&self) -> String {
        self.git(&["remote", "get-url", "origin"])
            .unwrap_or_default()
    }

    /// An exclusive lock held by the guard, so a timer run and a manual run never collide.
    ///
    /// # Errors
    /// [`StoreError::Locked`] when another run holds it.
    pub fn lock(&self) -> Result<Lock, StoreError> {
        let f = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.dir.join(".git/omaphoenix.lock"))?;
        match f.try_lock() {
            Ok(()) => Ok(Lock {
                _file: f,
                cleared: self.clear_stale_git_locks(),
            }),
            Err(fs::TryLockError::WouldBlock) => Err(StoreError::Locked),
            Err(fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    /// [`Repo::lock`], retrying until `wait` has passed, so a run that starts while another
    /// is finishing (the post-update hook during the timer's run, F-035) still gets its turn.
    ///
    /// # Errors
    /// [`StoreError::Locked`] when another run still holds it after `wait`.
    pub fn lock_within(&self, wait: Duration) -> Result<Lock, StoreError> {
        let deadline = Instant::now() + wait;
        loop {
            match self.lock() {
                Err(StoreError::Locked) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                r => return r,
            }
        }
    }
}

impl Repo {
    // Only a lock from before this boot is surely a crash's: a detached `git gc` or a user's git may hold a newer one.
    fn clear_stale_git_locks(&self) -> Vec<PathBuf> {
        let Some(boot) = boot_time() else {
            return Vec::new();
        };
        let git = self.dir.join(".git");
        let heads = fs::read_dir(git.join("refs/heads"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "lock"));
        ["index.lock", "HEAD.lock", "packed-refs.lock", "config.lock"]
            .iter()
            .map(|n| git.join(n))
            .chain(heads)
            .filter(|p| older_than(p, boot) && fs::remove_file(p).is_ok())
            .collect()
    }
}

/// When the machine booted, from `btime` in `/proc/stat`.
fn boot_time() -> Option<SystemTime> {
    let stat = BufReader::new(File::open("/proc/stat").ok()?);
    let secs = stat
        .lines()
        .map_while(Result::ok)
        .find_map(|l| l.strip_prefix("btime ")?.trim().parse().ok())?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(secs))
}

fn older_than(path: &Path, time: SystemTime) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.modified().is_ok_and(|t| t < time))
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}
