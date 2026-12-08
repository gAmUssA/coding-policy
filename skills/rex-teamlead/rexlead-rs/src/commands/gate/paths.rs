//! Paths the gate commands take from a record or the command line, and the
//! directories under `REX_TEAM_HOME` they write into.
//!
//! A directory the gates write into must be a real directory this user owns:
//! a symlink or another user's directory there is refused (`unsafe_path`),
//! where `team.py` would follow it.

use crate::error::Failure;
use crate::json::{Text, Value};
use crate::records::os_path;
use crate::store::python_path;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Python `Path(text)` for a record's path field: opened as `os_path`, shown normalised.
pub fn record_path(text: &Text) -> Result<PathBuf, Failure> {
    let path = os_path(text).map_err(Failure::internal)?;
    Ok(python_path(path.as_os_str()))
}

/// A record field as a path, or the error Python raises for a missing or non-string one.
pub fn field_path(object: &crate::json::Object, field: &str) -> Result<PathBuf, Failure> {
    match object.get(field) {
        Some(Value::Str(text)) => record_path(text),
        Some(_) => Err(Failure::internal("TypeError")),
        None => Err(Failure::internal("KeyError")),
    }
}

/// A command-line path as Python's `Path(arg)` opens it: `""` is `.`.
pub fn arg_path(arg: &std::ffi::OsStr) -> PathBuf {
    if arg.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(arg)
    }
}

/// A string from a record as a process argument: lone surrogates of
/// `surrogateescape` become their bytes; a NUL is Python's ValueError.
pub fn arg_of(text: &Text) -> Result<OsString, Failure> {
    if text.code_points().contains(&0) {
        return Err(Failure::internal("ValueError"));
    }
    let path = os_path(text).map_err(Failure::internal)?;
    if text.is_empty() {
        return Ok(OsString::new());
    }
    Ok(path.into_os_string())
}

/// `str(path)` as a record stores it.
pub fn shown(path: &Path) -> Text {
    Text::from_os_bytes(path.as_os_str().as_bytes())
}

/// `home/<task>/<leaf>`, created, after checking that `home/<task>` and the
/// leaf are directories (not symlinks) this user owns.
pub fn owned_dir(home: &Path, task: &str, leaf: &str) -> Result<PathBuf, Failure> {
    let task_dir = home.join(task);
    let directory = task_dir.join(leaf);
    fs::create_dir_all(&directory)?;
    for path in [&task_dir, &directory] {
        trusted_dir(path)?;
    }
    Ok(directory)
}

fn trusted_dir(path: &Path) -> Result<(), Failure> {
    let meta = fs::symlink_metadata(path)?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let me = unsafe { libc::geteuid() };
    if meta.file_type().is_dir() && meta.uid() == me {
        return Ok(());
    }
    Err(Failure::team(
        "unsafe_path",
        format!(
            "{} is not a directory this user owns (a symlink or another user's entry) — move it away, then run the command again",
            path.display()
        ),
    ))
}

/// Whether nothing exists at `path`, or a regular file this user owns
/// (never following a symlink there): `Ok(Some(bytes))` for that file.
pub fn owned_file(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    // SAFETY: geteuid has no preconditions and cannot fail.
    let me = unsafe { libc::geteuid() };
    if !meta.file_type().is_file() || meta.uid() != me {
        return Err(Failure::team(
            "unsafe_path",
            format!(
                "{} is not a regular file this user owns (a symlink, a directory or another user's entry) — move it away, then run the command again",
                path.display()
            ),
        ));
    }
    Ok(Some(fs::read(path)?))
}

/// Writes `bytes` to `path` through a fresh temporary file beside it, then
/// renames it over `path`: a symlink at `path` is replaced, never followed.
pub fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let name = path
        .file_name()
        .map(|n| n.as_bytes().to_vec())
        .unwrap_or_default();
    let directory = path.parent().unwrap_or(Path::new("."));
    let (tmp, mut file) = loop {
        let mut tmp_name = name.clone();
        tmp_name.extend(format!(".{}.tmp", crate::store::token_hex(4)).as_bytes());
        let tmp = directory.join(OsString::from_vec(tmp_name));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o644)
            .open(&tmp)
        {
            Ok(file) => break (tmp, file),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err.into()),
        }
    };
    let written = file.write_all(bytes).and_then(|()| {
        drop(file);
        fs::rename(&tmp, path)
    });
    if let Err(err) = written {
        // Only this call's own temporary file is removed; a failed removal never replaces the write's error.
        let _removed = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rexlead-paths-{}-{name}-{}",
            std::process::id(),
            crate::store::token_hex(4)
        ));
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn a_symlinked_task_directory_is_refused_and_a_real_one_is_used() {
        let dir = scratch("dirs");
        let elsewhere = dir.join("elsewhere");
        fs::create_dir_all(&elsewhere).expect("target");
        std::os::unix::fs::symlink(&elsewhere, dir.join("t1")).expect("link");
        let refused = owned_dir(&dir, "t1", "memory").expect_err("a symlinked task directory");
        assert_eq!(refused.code(), "unsafe_path");
        assert!(owned_dir(&dir, "t2", "memory").is_ok());
        fs::remove_dir_all(&dir).expect("clean");
    }

    #[test]
    fn a_replaced_file_never_writes_through_a_symlink() {
        let dir = scratch("files");
        let target = dir.join("target");
        fs::write(&target, b"keep").expect("target");
        let link = dir.join("out");
        std::os::unix::fs::symlink(&target, &link).expect("link");
        assert_eq!(
            owned_file(&link).expect_err("a symlink").code(),
            "unsafe_path"
        );
        replace_file(&link, b"new").expect("replace");
        assert_eq!(fs::read(&target).expect("target"), b"keep");
        assert_eq!(fs::read(&link).expect("out"), b"new");
        assert!(
            !fs::symlink_metadata(&link)
                .expect("out")
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            owned_file(&link).expect("a regular file"),
            Some(b"new".to_vec())
        );
        fs::remove_dir_all(&dir).expect("clean");
    }
}
