//! All-or-nothing file output: write a temporary file next to the destination and rename it over
//! the destination only when every write succeeded.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Removes the temporary file on drop, so no error or panic path leaves it behind.
struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        // After a successful rename the name no longer exists.
        let _ = fs::remove_file(&self.0);
    }
}

/// Creates a new file in `dir`; an existing one is never opened or truncated.
fn create_temp(dir: &Path) -> io::Result<(Temp, File)> {
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".ns4-write-{}-{n}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((Temp(path), file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// The most links [`follow_links`] follows before it calls the chain a loop.
const MAX_LINKS: usize = 40;

/// The path a write to `dst` lands on: its symbolic links followed by hand, so a link whose target
/// does not exist yet is followed too (`canonicalize` fails there).
fn follow_links(dst: &Path) -> io::Result<PathBuf> {
    let mut path = dst.to_path_buf();
    // one more pass than links: the last one looks at the file the chain ends on
    for _ in 0..=MAX_LINKS {
        let Ok(next) = fs::read_link(&path) else {
            return Ok(path);
        };
        path = match path.parent() {
            Some(dir) => dir.join(next),
            None => next,
        };
    }
    Err(io::Error::other("too many levels of symbolic links"))
}

/// Runs `write` into a temporary file and moves it onto `dst` on success. On failure `dst` is as
/// before. A `dst` that is a symbolic link stays one and its target is replaced; an existing
/// file's permissions carry over, a read-only one is refused. Other hard links to the old `dst`
/// keep the old content. `fail` turns an I/O error of this function into the caller's error.
pub(crate) fn write_atomically<T, E>(
    dst: &Path,
    fail: impl Fn(&str, io::Error) -> E,
    write: impl FnOnce(&mut BufWriter<File>) -> Result<T, E>,
) -> Result<T, E> {
    let target = follow_links(dst).map_err(|e| fail("resolve output failed", e))?;
    let old = fs::metadata(&target).ok().map(|m| m.permissions());
    if old.as_ref().is_some_and(|p| p.readonly()) {
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        return Err(fail("output is read-only", denied));
    }
    let dir = match target.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let (temp, file) = create_temp(dir).map_err(|e| fail("create output failed", e))?;
    if let Some(perms) = old {
        file.set_permissions(perms)
            .map_err(|e| fail("set permissions failed", e))?;
    }
    let mut writer = BufWriter::new(file);
    let value = write(&mut writer)?;
    writer.flush().map_err(|e| fail("flush failed", e))?;
    writer
        .get_ref()
        .sync_all()
        .map_err(|e| fail("sync failed", e))?;
    drop(writer);
    fs::rename(&temp.0, &target).map_err(|e| fail("rename onto output failed", e))?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_destination_changes_only_when_the_writer_succeeds() {
        let dir = std::env::temp_dir().join(format!("ns4-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let dst = dir.join("out.bin");
        fs::write(&dst, b"old").unwrap();
        let fail = |_: &str, e: io::Error| e;
        let failed: io::Result<()> = write_atomically(&dst, fail, |w| {
            w.write_all(b"partial")?;
            Err(io::Error::other("stop"))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"old");
        write_atomically(&dst, fail, |w| w.write_all(b"new")).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "no temporary left");
        fs::remove_dir_all(&dir).unwrap();
    }
}
