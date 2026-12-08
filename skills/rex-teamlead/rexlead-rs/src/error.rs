//! How a command fails, mapped to `team.py` `main()`'s envelope and exit code.

use crate::json;
use std::io;

/// One failed command: the code, message and exit status the lead reads.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// `UsageError`: exit 2, code `usage_error`.
    Usage(String),
    /// `TeamError(code, message)`: exit 1.
    Team { code: String, message: String },
    /// `RexError`: exit 1, code `rex_failed`.
    Rex(String),
    /// An `OSError` that reached `main()`: exit 1, code `io_failed`.
    Io {
        class: &'static str,
        strerror: String,
    },
    /// Any other exception that reached `main()`: exit 1, code `internal_error`.
    Internal { class: String },
}

impl Failure {
    pub fn team(code: &str, message: impl Into<String>) -> Failure {
        Failure::Team {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn internal(class: &str) -> Failure {
        Failure::Internal {
            class: class.to_string(),
        }
    }

    /// The process exit status.
    pub fn exit_code(&self) -> u8 {
        match self {
            Failure::Usage(_) => 2,
            _ => 1,
        }
    }

    /// The envelope's code.
    pub fn code(&self) -> &str {
        match self {
            Failure::Usage(_) => "usage_error",
            Failure::Team { code, .. } => code,
            Failure::Rex(_) => "rex_failed",
            Failure::Io { .. } => "io_failed",
            Failure::Internal { .. } => "internal_error",
        }
    }

    /// The envelope's message.
    pub fn message(&self) -> String {
        match self {
            Failure::Usage(m) | Failure::Team { message: m, .. } | Failure::Rex(m) => m.clone(),
            Failure::Io { class, strerror } => {
                format!(
                    "{class} failed: {strerror} — check the paths under REX_TEAM_HOME and the brief"
                )
            }
            Failure::Internal { class } => format!(
                "team failed unexpectedly ({class}) — rerun the same command; if it repeats, report it with the command"
            ),
        }
    }

    /// The stderr line: `{"error": {"code": …, "message": …}}` and a newline.
    pub fn envelope(&self) -> String {
        json::envelope(self.code(), &self.message())
    }
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Failure {
        Failure::Io {
            class: os_error_class(&err),
            strerror: strerror(&err),
        }
    }
}

/// The Python `OSError` subclass its `errno` selects.
pub fn os_error_class(err: &io::Error) -> &'static str {
    match err.raw_os_error() {
        Some(libc::ENOENT) => "FileNotFoundError",
        Some(libc::EACCES | libc::EPERM) => "PermissionError",
        Some(libc::EISDIR) => "IsADirectoryError",
        Some(libc::ENOTDIR) => "NotADirectoryError",
        Some(libc::EEXIST) => "FileExistsError",
        Some(libc::EAGAIN | libc::EALREADY | libc::EINPROGRESS) => "BlockingIOError",
        Some(libc::EINTR) => "InterruptedError",
        Some(libc::ECHILD) => "ChildProcessError",
        Some(libc::EPIPE | libc::ESHUTDOWN) => "BrokenPipeError",
        Some(libc::ECONNABORTED) => "ConnectionAbortedError",
        Some(libc::ECONNREFUSED) => "ConnectionRefusedError",
        Some(libc::ECONNRESET) => "ConnectionResetError",
        Some(libc::ESRCH) => "ProcessLookupError",
        Some(libc::ETIMEDOUT) => "TimeoutError",
        _ => "OSError",
    }
}

/// Python `exc.strerror`: the C library's text for the error number.
pub fn strerror(err: &io::Error) -> String {
    match err.raw_os_error() {
        // SAFETY: strerror returns a pointer to a NUL-terminated static or thread-local message.
        Some(code) => unsafe { std::ffi::CStr::from_ptr(libc::strerror(code)) }
            .to_string_lossy()
            .into_owned(),
        None => err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_os_error_reads_as_pythons_io_failed() {
        // team.py main(): IsADirectoryError(21, 'Is a directory') on macOS.
        let failure = Failure::from(io::Error::from_raw_os_error(libc::EISDIR));
        assert_eq!(
            failure.envelope(),
            "{\"error\": {\"code\": \"io_failed\", \"message\": \"IsADirectoryError failed: Is a directory \\u2014 check the paths under REX_TEAM_HOME and the brief\"}}\n"
        );
        assert_eq!(failure.exit_code(), 1);
    }
}
