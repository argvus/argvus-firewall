//! Atomic replacement of the files the helper writes as root.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// The files hold no secrets, and the interfaces read them without root.
const FILE_MODE: u32 = 0o644;

/// Writes `contents` to `path`; the previous file stays until the new one is
/// complete on disk. A symbolic link is refused, so root never replaces what
/// it points to.
pub fn write(path: &Path, contents: &str) -> io::Result<()> {
  let invalid = |message: &str| io::Error::new(io::ErrorKind::InvalidInput, message);
  let parent = path
    .parent()
    .filter(|parent| !parent.as_os_str().is_empty())
    .ok_or_else(|| invalid("path has no parent"))?;
  let name = path
    .file_name()
    .ok_or_else(|| invalid("path has no file name"))?;
  if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_symlink()) {
    return Err(invalid("refusing to replace a symbolic link"));
  }
  fs::create_dir_all(parent)?;
  let temporary = parent.join(format!(
    ".{}.tmp-{}",
    name.to_string_lossy(),
    std::process::id()
  ));
  let result = (|| {
    let mut file = OpenOptions::new()
      .write(true)
      .create_new(true)
      .mode(FILE_MODE)
      .open(&temporary)?;
    // The umask may have removed bits.
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
  })();
  if result.is_err() {
    // Ours alone; a failed cleanup only leaves an orphan.
    let _ = fs::remove_file(&temporary);
  }
  result
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn replaces_files_and_refuses_symbolic_links() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("new/file");
    write(&path, "one").unwrap();
    write(&path, "two").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "two");
    assert_eq!(
      fs::metadata(&path).unwrap().permissions().mode() & 0o777,
      FILE_MODE
    );
    let link = directory.path().join("link");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(write(&link, "three").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "two");
  }
}
