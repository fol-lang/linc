//! Self-removing temporary directories with unpredictable names.

use std::{
    error, fmt, fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const RETRIES: u32 = 1 << 16;
const RANDOM_LEN: usize = 6;
const ALPHANUMERIC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A directory that is removed with its contents when dropped.
#[derive(Debug)]
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create `<parent>/<prefix><6 alphanumerics>`, retrying on name collisions.
    pub(crate) fn with_prefix_in(prefix: &str, parent: &Path) -> io::Result<Self> {
        let parent = if parent.is_absolute() {
            parent.to_path_buf()
        } else {
            std::env::current_dir()?.join(parent)
        };
        for _ in 0..RETRIES {
            let path = parent.join(unique_name(prefix));
            return match fs::DirBuilder::new().create(&path) {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::AlreadyExists | io::ErrorKind::AddrInUse
                    ) =>
                {
                    continue
                }
                Err(error) => Err(PathError::wrap(error, path)),
                Ok(()) => Ok(Self { path }),
            };
        }
        Err(PathError::wrap(
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "too many temporary files exist",
            ),
            parent,
        ))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Mix the process id, a call counter and the clock into one name.
fn unique_name(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut state = nanos ^ u64::from(std::process::id()).rotate_left(32) ^ count;
    let mut name = String::with_capacity(prefix.len() + RANDOM_LEN);
    name.push_str(prefix);
    for _ in 0..RANDOM_LEN {
        state = splitmix64(state);
        name.push(char::from(ALPHANUMERIC[(state % 62) as usize]));
    }
    name
}

fn splitmix64(state: u64) -> u64 {
    let mut value = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// An I/O error annotated with the path it occurred at.
#[derive(Debug)]
struct PathError {
    path: PathBuf,
    err: io::Error,
}

impl PathError {
    fn wrap(err: io::Error, path: PathBuf) -> io::Error {
        io::Error::new(err.kind(), Self { path, err })
    }
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at path {:?}", self.err, self.path)
    }
}

impl error::Error for PathError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.err.source()
    }
}

#[cfg(test)]
mod tests {
    use super::TempDir;

    #[test]
    fn directories_are_unique_and_removed_on_drop() {
        let parent = std::env::temp_dir();
        let first = TempDir::with_prefix_in("linc-tempdir-", &parent).unwrap();
        let second = TempDir::with_prefix_in("linc-tempdir-", &parent).unwrap();
        assert_ne!(first.path(), second.path());
        let name = first.path().file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("linc-tempdir-") && name.len() == "linc-tempdir-".len() + 6);
        std::fs::write(first.path().join("file"), b"x").unwrap();
        let path = first.path().to_path_buf();
        drop(first);
        assert!(!path.exists());
    }

    #[test]
    fn missing_parent_reports_the_attempted_path() {
        let parent = std::env::temp_dir().join("linc-tempdir-missing-parent");
        let error = TempDir::with_prefix_in("x-", &parent).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(error.to_string().contains(" at path \""));
    }
}
