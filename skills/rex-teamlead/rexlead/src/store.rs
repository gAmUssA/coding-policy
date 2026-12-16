//! The task records: `team.py` `Store`, file for file.
//!
//! One record per task at `<home>/<task>.json`, written whole: a uniquely
//! named temporary file in the same directory, flushed to disk, renamed
//! over the record, and the directory flushed. Writers serialise on `flock(2)` of `<home>/<task>.lock`,
//! the same file and lock Python takes, so Python and Rust exclude each
//! other. A lock is reentrant within a thread. A current-version read takes
//! no lock; an older record is migrated by its owner under the lock, on a
//! fresh read, and saved.

use crate::error::Failure;
use crate::json::{self, Object, Value};
use crate::pytext;
use crate::schema::{self, SCHEMA_VERSION};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::ThreadId;

/// A lock another holder has and the caller chose not to wait for: `team.py` `Busy`.
#[derive(Debug, PartialEq)]
pub struct Busy(pub String);

/// Why a lock was not taken.
#[derive(Debug)]
pub enum LockError {
    Busy(Busy),
    Io(io::Error),
}

impl From<LockError> for Failure {
    fn from(err: LockError) -> Failure {
        match err {
            // Python's Busy is no TeamError: reaching main() it is an unexpected failure.
            LockError::Busy(_) => Failure::internal("Busy"),
            LockError::Io(err) => Failure::from(err),
        }
    }
}

struct Held {
    file: File,
    count: usize,
}

/// How a save flushes the records directory: `File::sync_all`, or a test's failing stand-in.
pub type DirectorySync = fn(&File) -> io::Result<()>;

/// The records under one home directory.
pub struct Store {
    home: PathBuf,
    held: Mutex<HashMap<(ThreadId, String), Held>>,
    directory_sync: DirectorySync,
}

/// A held lock, released when the last guard of its thread drops.
#[must_use = "the lock is released when the guard drops"]
pub struct Lock<'a> {
    store: &'a Store,
    name: String,
}

impl Lock<'_> {
    /// The lock's name: a task id, or `lead-<marker>`.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for Lock<'_> {
    fn drop(&mut self) {
        let key = (std::thread::current().id(), self.name.clone());
        let mut held = self
            .store
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = held.get_mut(&key) {
            entry.count -= 1;
            if entry.count == 0 {
                // Closing the descriptor releases the flock.
                if let Some(entry) = held.remove(&key) {
                    drop(entry.file);
                }
            }
        }
    }
}

/// Python `Path(text)`: repeated and trailing slashes and `.` parts removed;
/// a leading `//` (exactly two) is kept, as POSIX allows.
pub fn python_path(text: &OsStr) -> PathBuf {
    let bytes = text.as_bytes();
    let root: &[u8] = if bytes.starts_with(b"//") && !bytes.starts_with(b"///") {
        b"//"
    } else if bytes.starts_with(b"/") {
        b"/"
    } else {
        b""
    };
    let parts: Vec<&[u8]> = bytes
        .split(|&b| b == b'/')
        .filter(|p| !p.is_empty() && *p != b".")
        .collect();
    let mut out = root.to_vec();
    out.extend(parts.join(&b'/'));
    if out.is_empty() {
        out.push(b'.');
    }
    PathBuf::from(OsStr::from_bytes(&out))
}

/// Python `Path(p).stem`.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[..i],
        _ => name,
    }
}

impl Store {
    pub fn new(home: impl AsRef<OsStr>) -> Store {
        Store {
            home: python_path(home.as_ref()),
            held: Mutex::new(HashMap::new()),
            directory_sync: File::sync_all,
        }
    }

    /// Replace how a save flushes the records directory: the filesystem seam the tests fail on purpose.
    pub fn set_directory_sync(&mut self, sync: DirectorySync) {
        self.directory_sync = sync;
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// `<home>/<task>.json`.
    pub fn path(&self, task: &str) -> PathBuf {
        self.home.join(format!("{task}.json"))
    }

    /// The record on disk, validated against its own version's shape: `(record, version)`.
    pub fn read(&self, task: &str) -> Result<(Object, i64), Failure> {
        let path = self.path(task);
        let shown = path.display();
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Err(Failure::team(
                    "no_task",
                    format!("no team state for task {task} — run `team up --task {task}` first"),
                ));
            }
            Err(err) => return Err(err.into()),
        };
        let text = String::from_utf8(bytes).map_err(|_| Failure::internal("UnicodeDecodeError"))?;
        // Strict: a repeated key would let its last value decide the read silently.
        let strict = json::Options { strict: true };
        let record = match json::loads(&pytext::universal_newlines(&text), strict) {
            Ok(record) => record,
            Err(json::ParseError::Decode { .. }) => {
                return Err(Failure::team(
                    "state_corrupt",
                    format!(
                        "{shown} is not JSON — restore it or remove it and run `team up` again"
                    ),
                ));
            }
            Err(err @ (json::ParseError::Duplicate(_) | json::ParseError::Constant(_))) => {
                return Err(Failure::team(
                    "state_corrupt",
                    format!(
                        "{shown} is malformed: {} — restore it, or remove it and run `team up` again",
                        err.message()
                    ),
                ));
            }
            Err(err) => return Err(Failure::internal(err.class())),
        };
        let version_value = record.as_object().and_then(|r| r.get("schema_version"));
        let version = version_value.and_then(Value::as_int);
        if let Some(v) = version
            && v.gt(SCHEMA_VERSION)
        {
            return Err(Failure::team(
                "state_newer",
                format!(
                    "{shown} has schema_version {v}, newer than this plugin reads ({SCHEMA_VERSION}) — update coding-policy and retry"
                ),
            ));
        }
        let version = match version
            .and_then(json::Int::as_i64)
            .filter(|v| (1..=SCHEMA_VERSION).contains(v))
        {
            Some(v) => v,
            None => {
                let shown_version = match version {
                    Some(v) => v.to_string(),
                    None => "None".to_string(),
                };
                return Err(Failure::team(
                    "state_corrupt",
                    format!(
                        "{shown} has schema_version {shown_version}, which no writer produced — restore it, or remove it and run `team up` again"
                    ),
                ));
            }
        };
        let Value::Object(record) = record else {
            return Err(Failure::internal("TypeError"));
        };
        let problem = schema::invalid(&record, version).or_else(|| {
            let recorded = record.get("task").and_then(Value::as_text)?;
            (*recorded != *task).then(|| format!("it records task {}", pytext::repr_text(recorded)))
        });
        if let Some(problem) = problem {
            return Err(Failure::team(
                "state_corrupt",
                format!(
                    "{shown} is malformed: {problem} — restore it, or remove it and run `team up` again"
                ),
            ));
        }
        Ok((record, version))
    }

    /// The record, migrated to the current version under the task's lock;
    /// `wait == false` answers Busy rather than block for that lock.
    pub fn load(&self, task: &str, wait: bool) -> Result<Object, LoadError> {
        let (record, version) = self.read(task)?;
        if version == SCHEMA_VERSION {
            return Ok(record);
        }
        // Another writer may have migrated and added entries since this copy was read: migrate a fresh read.
        let lock = self.lock(task, wait)?;
        let (mut record, version) = self.read(task)?;
        if version < SCHEMA_VERSION {
            migrate(&mut record);
            self.save(&record, &lock)?;
        }
        Ok(record)
    }

    /// Hold the advisory lock `name` (a task id, or `lead-<marker>`).
    pub fn lock(&self, name: &str, wait: bool) -> Result<Lock<'_>, LockError> {
        let key = (std::thread::current().id(), name.to_string());
        {
            let mut held = self
                .held
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(entry) = held.get_mut(&key) {
                entry.count += 1;
                return Ok(Lock {
                    store: self,
                    name: name.to_string(),
                });
            }
        }
        fs::create_dir_all(&self.home).map_err(LockError::Io)?;
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.home.join(format!("{name}.lock")))
            .map_err(LockError::Io)?;
        if wait {
            loop {
                match file.lock() {
                    Ok(()) => break,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(err) => return Err(LockError::Io(err)),
                }
            }
        } else {
            match file.try_lock() {
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => {
                    return Err(LockError::Busy(Busy(name.to_string())));
                }
                Err(std::fs::TryLockError::Error(err)) => return Err(LockError::Io(err)),
            }
        }
        let mut held = self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        held.insert(key, Held { file, count: 1 });
        Ok(Lock {
            store: self,
            name: name.to_string(),
        })
    }

    /// Write `record` whole under its task's lock: a temporary file of its
    /// own, synced, then renamed over the record, then the directory synced.
    pub fn save(&self, record: &Object, lock: &Lock<'_>) -> Result<(), Failure> {
        let task = record
            .get("task")
            .and_then(Value::as_str)
            .ok_or_else(|| Failure::internal("TypeError"))?;
        if lock.name() != task || !std::ptr::eq(lock.store, self) {
            // A save without its own task's lock could interleave with another writer.
            return Err(Failure::internal("AssertionError"));
        }
        fs::create_dir_all(&self.home)?;
        // Opened before anything is written: a directory that cannot be synced fails the save with the record untouched.
        let directory = File::open(&self.home)?;
        let path = self.path(task);
        let text = json::dumps_indent(&Value::Object(record.clone())) + "\n";
        // A temporary file of its own: two saves at once never replace each other's half-written file.
        let (tmp, mut file) = loop {
            let tmp = self.home.join(format!("{task}.json.{}.tmp", token_hex(4)));
            match OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(file) => break (tmp, file),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        };
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .and_then(|()| {
                drop(file);
                fs::rename(&tmp, &path)
            });
        if let Err(err) = written {
            // Only this call's own temporary file is removed; the record is untouched.
            match fs::remove_file(&tmp) {
                Err(cleanup) if cleanup.kind() != io::ErrorKind::NotFound => {
                    return Err(cleanup.into());
                }
                _ => return Err(err.into()),
            }
        }
        // The rename is durable only once the directory entry is: without this a power loss can roll the record back.
        (self.directory_sync)(&directory)?;
        Ok(())
    }

    /// `<home>/<task>/reports`, created.
    pub fn reports(&self, task: &str) -> Result<PathBuf, Failure> {
        let directory = self.home.join(task).join("reports");
        fs::create_dir_all(&directory)?;
        Ok(directory)
    }
}

/// Why a load failed: the command's failure, or a Busy lock the caller may answer itself.
#[derive(Debug)]
pub enum LoadError {
    Failed(Failure),
    Busy(Busy),
}

impl From<Failure> for LoadError {
    fn from(f: Failure) -> LoadError {
        LoadError::Failed(f)
    }
}

impl From<LockError> for LoadError {
    fn from(err: LockError) -> LoadError {
        match err {
            LockError::Busy(b) => LoadError::Busy(b),
            LockError::Io(err) => LoadError::Failed(err.into()),
        }
    }
}

impl From<LoadError> for Failure {
    fn from(err: LoadError) -> Failure {
        match err {
            LoadError::Failed(f) => f,
            LoadError::Busy(_) => Failure::internal("Busy"),
        }
    }
}

/// The owner's migration of a validated older record to the current version:
/// each field a later version added, at its default, in `team.py`'s order.
pub fn migrate(record: &mut Object) {
    let prior = record
        .get("schema_version")
        .and_then(Value::as_int)
        .and_then(json::Int::as_i64)
        .unwrap_or(0);
    record.insert("schema_version", Value::int(SCHEMA_VERSION));
    if let Some(Value::Object(workers)) = record.get_mut("workers") {
        for (_, worker) in workers.iter_mut() {
            if let Value::Object(worker) = worker {
                worker.setdefault("check", Value::Null);
                // Before version 9 the record has no allow-all flag; launch_mode says what that means.
                worker.setdefault("allow_all", Value::Bool(false));
                // Below 13 a false allow_all bit does not mean ask-first flags were passed.
                if prior < 13 {
                    let mode = if worker.get("allow_all") == Some(&Value::Bool(true)) {
                        schema::LAUNCH_ALLOW_ALL
                    } else {
                        schema::LAUNCH_LEGACY
                    };
                    worker.insert("launch_mode", Value::str(mode));
                }
            }
        }
    }
    for field in ["diagnoses", "ledger", "attention", "stows"] {
        record.setdefault(field, Value::Array(Vec::new()));
    }
    record.setdefault("prior_fixes", Value::Null);
    // A migrated writer can already have spent more than today's allowance.
    // Cover only the excess, after applying any recorded judge grants.
    if prior < 16 {
        let spent = crate::records::task_fixes(record).unwrap_or(0);
        let excess = spent - crate::records::allowance(record);
        if excess > 0 {
            record.insert("legacy_fixes", Value::int(excess));
        }
    }
    record.setdefault("lead_session", Value::Null);
    record.setdefault("retros", Value::Array(Vec::new()));
    // Below 14 the round has no title. setdefault keeps one a later bump already stored.
    record.setdefault("title", Value::Null);
}

/// Python `secrets.token_hex(n)`: `n` random bytes from the OS, as hex.
pub fn token_hex(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    // SAFETY: arc4random_buf fills exactly `len` bytes of the buffer it is given.
    unsafe { libc::arc4random_buf(bytes.as_mut_ptr().cast(), bytes.len()) };
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_path_normalises_as_pathlib_does() {
        // str(Path(p)) for each p, Python 3.13.
        for (given, shown) in [
            ("/a//b/", "/a/b"),
            ("a/./b", "a/b"),
            ("//a", "//a"),
            ("///a", "/a"),
            ("", "."),
            ("a/../b", "a/../b"),
        ] {
            assert_eq!(
                python_path(OsStr::new(given)),
                PathBuf::from(shown),
                "{given}"
            );
        }
    }

    /// A save syncs the records directory after its rename: a directory that
    /// cannot be opened to sync fails the save before the record is replaced.
    #[test]
    fn a_save_that_cannot_sync_the_records_directory_fails_and_keeps_the_record() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("rexlead-store-sync-{}", std::process::id()));
        fs::create_dir_all(&home).expect("home");
        let store = Store::new(&home);
        let lock = store.lock("t1", true).expect("lock");
        store
            .save(&Object::from_pairs([("task", Value::str("t1"))]), &lock)
            .expect("first save");
        let first = fs::read_to_string(store.path("t1")).expect("record");
        // Write and search only: files can still be created and renamed, the directory cannot be opened.
        fs::set_permissions(&home, fs::Permissions::from_mode(0o300)).expect("chmod");
        let second = store.save(
            &Object::from_pairs([("task", Value::str("t1")), ("n", Value::int(2))]),
            &lock,
        );
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).expect("chmod back");
        let kept = fs::read_to_string(store.path("t1")).expect("record");
        let leftovers: Vec<_> = fs::read_dir(&home)
            .expect("list")
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .filter(|n| n.to_string_lossy().ends_with(".tmp"))
            .collect();
        drop(lock);
        fs::remove_dir_all(&home).expect("clean");
        assert_eq!(
            second.map_err(|f| f.code().to_string()),
            Err("io_failed".to_string())
        );
        assert_eq!((kept, leftovers.len()), (first, 0));
    }

    /// The directory is flushed after the rename: a flush that fails is the save's failure, and the record is already replaced.
    #[test]
    fn a_failed_directory_sync_after_the_rename_fails_the_save_with_the_record_published() {
        let home = std::env::temp_dir().join(format!("rexlead-store-flush-{}", std::process::id()));
        fs::create_dir_all(&home).expect("home");
        let mut store = Store::new(&home);
        store.set_directory_sync(|_| Err(io::Error::from_raw_os_error(libc::EIO)));
        let lock = store.lock("t1", true).expect("lock");
        let saved = store.save(&Object::from_pairs([("task", Value::str("t1"))]), &lock);
        let published = fs::read_to_string(store.path("t1")).expect("record");
        drop(lock);
        fs::remove_dir_all(&home).expect("clean");
        assert_eq!(
            saved.map_err(|f| f.code().to_string()),
            Err("io_failed".to_string())
        );
        assert!(published.contains("\"task\": \"t1\""), "{published}");
    }

    #[test]
    fn stem_matches_pathlib() {
        for (name, s) in [
            ("t1.json", "t1"),
            (".json", ".json"),
            ("a.b.json", "a.b"),
            ("x.", "x."),
        ] {
            assert_eq!(stem(name), s, "{name}");
        }
    }
}
