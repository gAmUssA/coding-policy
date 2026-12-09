//! A regular file's bytes, read without following a symlink, without
//! blocking on a FIFO or device, and never past a byte cap: the primitive
//! the board and the session-start reader share. Each caller words its own
//! message from the [`Refusal`].

use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Why a file was not read.
#[derive(Debug)]
pub enum Refusal {
    /// No file at the path.
    Missing,
    /// The path is a symbolic link, which is never followed.
    Symlink,
    /// The file could not be opened.
    Open(io::Error),
    /// The path is a directory, FIFO, socket or device.
    NotRegular,
    /// The file holds more than the cap.
    TooLarge,
    /// The open file could not be inspected or read.
    Read(io::Error),
}

/// The bytes of the regular file at `path`, at most `limit` of them.
pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>, Refusal> {
    let mut file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(Refusal::Missing),
        Err(err) if err.raw_os_error() == Some(libc::ELOOP) => return Err(Refusal::Symlink),
        Err(err) => return Err(Refusal::Open(err)),
    };
    let info = file.metadata().map_err(Refusal::Read)?;
    if !info.file_type().is_file() {
        return Err(Refusal::NotRegular);
    }
    if info.len() > limit {
        return Err(Refusal::TooLarge);
    }
    let mut data = Vec::new();
    let mut chunk = vec![0u8; 1 << 20];
    loop {
        let n = match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(Refusal::Read(err)),
        };
        data.extend_from_slice(&chunk[..n]);
        if data.len() as u64 > limit {
            return Err(Refusal::TooLarge);
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rexlead-regular-{}-{name}", std::process::id()));
        match fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!(
                "cannot clear the scratch directory {}: {error}",
                dir.display()
            ),
        }
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn a_regular_file_within_the_cap_is_read_whole() {
        let dir = scratch("whole");
        fs::write(dir.join("f"), b"12345").expect("write");
        assert_eq!(read(&dir.join("f"), 5).expect("read"), b"12345".to_vec());
        fs::remove_dir_all(&dir).expect("clean");
    }

    #[test]
    fn each_unusable_path_is_refused_by_kind() {
        let dir = scratch("refused");
        fs::write(dir.join("big"), b"123456").expect("write");
        fs::write(dir.join("target"), b"{}").expect("write");
        std::os::unix::fs::symlink(dir.join("target"), dir.join("link")).expect("symlink");
        fs::create_dir(dir.join("dir")).expect("mkdir");
        let fifo =
            std::ffi::CString::new(dir.join("fifo").as_os_str().as_encoded_bytes()).expect("path");
        // SAFETY: mkfifo reads a NUL-terminated path this test owns.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0, "mkfifo");
        let kinds: Vec<&str> = ["missing", "link", "dir", "fifo", "big"]
            .iter()
            .map(|name| match read(&dir.join(name), 5) {
                Err(Refusal::Missing) => "missing",
                Err(Refusal::Symlink) => "symlink",
                Err(Refusal::NotRegular) => "not_regular",
                Err(Refusal::TooLarge) => "too_large",
                Err(Refusal::Open(_) | Refusal::Read(_)) => "error",
                Ok(_) => "read",
            })
            .collect();
        fs::remove_dir_all(&dir).expect("clean");
        assert_eq!(
            kinds,
            [
                "missing",
                "symlink",
                "not_regular",
                "not_regular",
                "too_large"
            ]
        );
    }
}
