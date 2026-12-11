//! The `rex` CLI faked at its argv boundary for the session suites: a port
//! of `test_team.py` `FakeRex` and its `Fixture`. Sessions, blocks with a
//! current status, recorded writes; the event stream is a real OS pipe fed
//! by a thread, so `Rex::wait_status` runs its own `poll` loop. `git` runs
//! for real in temporary repositories. No test starts Rex or an agent.

use crate::support::{self, Scratch};
use rexlead::commands::session::Seams;
use rexlead::commands::session::Timings;
use rexlead::commands::session::rex::{CallError, Done, EventStream, Transport};
use rexlead::context::Env;
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::os::fd::RawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

pub const SESSION: &str = support::SESSION;
pub const LEAD: &str = "block:01a1b968-0000-7000-8000-00000000000a";
/// Rex 0.1.0 (1853) stamps `updated_at` to the microsecond, in local time.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub const AFTER: &str = "2026-11-07T07:00:05.250117-05:00";
pub const BEFORE: &str = "2026-11-07T06:59:00.004211-05:00";
#[allow(dead_code)] // not every suite that mounts this module uses it
pub const FIRST_BLOCK: &str = "block:01a1b969-0000-7000-8000-000000000001";

/// A program status record as Rex reports it.
pub fn status(state: &str, at: &str) -> Value {
    support::j(&format!(
        r#"{{"app": "claude-code", "effective_app": "claude-code", "owner": {{"name": "2.1.319", "pid": 301}}, "state": "{state}", "updated_at": "{at}"}}"#
    ))
}

/// A status with extra fields, such as `kind` on `blocked`.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn status_with(state: &str, at: &str, extra: &[(&str, Value)]) -> Value {
    let mut s = status(state, at);
    for (k, v) in extra {
        support::set(&mut s, &[k], v.clone());
    }
    s
}

/// One `program_status_changed` event line.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn event(block: &str, record: &Value) -> String {
    let event = rexlead::object! {
        "type" => "session_event",
        "payload" => rexlead::object! {
            "session_id" => SESSION,
            "event" => rexlead::object! {
                "type" => "block_event",
                "payload" => rexlead::object! {
                    "block_id" => block,
                    "creator_name" => "com.superlogical.terminal",
                    "name" => "program_status_changed",
                    "payload" => rexlead::object! { "id" => "", "record" => record.clone(), "reason" => "report" },
                },
            },
        },
    };
    json::dumps(&event) + "\n"
}

/// How a call fails.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fail {
    #[default]
    No,
    Refuse,
    Timeout,
    /// An `OSError` reaching the call, so whether it took effect is unknown.
    Io,
}

#[derive(Clone, Debug)]
pub struct Launched {
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub cwd: String,
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub label: String,
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub argv: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    Paste(String, String),
    Keys(String, Vec<String>),
}

pub type Hook = Box<dyn FnMut(&FakeRex)>;
#[allow(dead_code)] // not every suite that mounts this module uses it
pub type Which = Rc<dyn Fn(&str) -> bool>;
pub type TextHook = Box<dyn FnMut(&FakeRex, &str)>;
pub type CountHook = Box<dyn FnMut(&FakeRex, usize)>;

/// The fake's state; tests set fields directly through [`FakeRex::with`].
#[derive(Default)]
pub struct State {
    /// Block -> its current status, in insertion order.
    pub statuses: Vec<(String, Value)>,
    pub fail_run: bool,
    /// `rex run` opens the tab, then gets no answer within the call budget.
    pub run_timeout: bool,
    /// `rex run` opens the tab, then answers this text instead of its JSON.
    pub run_answer: Option<String>,
    pub fail_label: bool,
    pub bad_ls: bool,
    pub bad_blocks: bool,
    pub bad_sessions: HashSet<String>,
    pub fail_paste: Fail,
    pub fail_keys: Fail,
    pub tab_labels: HashMap<String, String>,
    pub new_session_id: String,
    pub queued: Vec<String>,
    pub close_stream: bool,
    pub live: Vec<String>,
    pub launched: Vec<Launched>,
    pub writes: Vec<Write>,
    pub closed: Vec<String>,
    pub event_batches: Option<Vec<Vec<String>>>,
    pub fail_events: bool,
    pub next_block: usize,
    pub fail_capture: bool,
    pub fail_close: bool,
    /// `rex block close` fails with an OSError.
    pub close_io: bool,
    /// Block -> the last screen line `rex capture` returns.
    pub footers: HashMap<String, String>,
    /// Every argv the fake was called with, binary first.
    pub calls: Vec<Vec<String>>,
}

impl State {
    pub fn status_of(&self, block: &str) -> Option<&Value> {
        self.statuses
            .iter()
            .find(|(b, _)| b == block)
            .map(|(_, v)| v)
    }

    pub fn set_status(&mut self, block: &str, value: Value) {
        match self.statuses.iter_mut().find(|(b, _)| b == block) {
            Some(entry) => entry.1 = value,
            None => self.statuses.push((block.to_string(), value)),
        }
    }
}

/// The fake `rex`.
pub struct FakeRex {
    pub state: RefCell<State>,
    responders: RefCell<HashMap<String, TextHook>>,
    key_hooks: RefCell<HashMap<String, CountHook>>,
    on_events: RefCell<Option<Hook>>,
    on_capture: RefCell<Option<Hook>>,
    on_launch: RefCell<Option<TextHook>>,
}

impl FakeRex {
    pub fn new() -> Rc<FakeRex> {
        Rc::new(FakeRex {
            state: RefCell::new(State {
                new_session_id: SESSION.to_string(),
                live: vec![SESSION.to_string()],
                next_block: 1,
                ..State::default()
            }),
            responders: RefCell::new(HashMap::new()),
            key_hooks: RefCell::new(HashMap::new()),
            on_events: RefCell::new(None),
            on_capture: RefCell::new(None),
            on_launch: RefCell::new(None),
        })
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn with(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.borrow_mut());
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn status_of(&self, block: &str) -> Option<Value> {
        self.state.borrow().status_of(block).cloned()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn set_status(&self, block: &str, value: Value) {
        self.state.borrow_mut().set_status(block, value);
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn queue(&self, line: String) {
        self.state.borrow_mut().queued.push(line);
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn launched(&self) -> Vec<Launched> {
        self.state.borrow().launched.clone()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn writes(&self) -> Vec<Write> {
        self.state.borrow().writes.clone()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn closed(&self) -> Vec<String> {
        self.state.borrow().closed.clone()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn tab(&self, window: &str) -> Option<String> {
        self.state.borrow().tab_labels.get(window).cloned()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn respond(&self, block: &str, hook: impl FnMut(&FakeRex, &str) + 'static) {
        self.responders
            .borrow_mut()
            .insert(block.to_string(), Box::new(hook));
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn on_keys(&self, block: &str, hook: impl FnMut(&FakeRex, usize) + 'static) {
        self.key_hooks
            .borrow_mut()
            .insert(block.to_string(), Box::new(hook));
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn on_events(&self, hook: impl FnMut(&FakeRex) + 'static) {
        *self.on_events.borrow_mut() = Some(Box::new(hook));
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn on_capture(&self, hook: impl FnMut(&FakeRex) + 'static) {
        *self.on_capture.borrow_mut() = Some(Box::new(hook));
    }

    /// Runs after each `rex run` with the new block, as a test wrapping Python's runner does.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn on_launch(&self, hook: impl FnMut(&FakeRex, &str) + 'static) {
        *self.on_launch.borrow_mut() = Some(Box::new(hook));
    }

    fn run_hook(slot: &RefCell<Option<Hook>>, fake: &FakeRex) {
        let hook = slot.borrow_mut().take();
        if let Some(mut hook) = hook {
            hook(fake);
            slot.borrow_mut().get_or_insert(hook);
        }
    }

    fn answer(&self, argv: &[String]) -> Result<Done, CallError> {
        let ok = |out: String| {
            Ok(Done {
                code: 0,
                stdout: out.into_bytes(),
            })
        };
        let refused = || {
            Ok(Done {
                code: 1,
                stdout: Vec::new(),
            })
        };
        let verb = argv[1].as_str();
        if verb == "capture" {
            FakeRex::run_hook(&self.on_capture, self);
        }
        let mut st = self.state.borrow_mut();
        st.calls.push(argv.to_vec());
        let arg_after = |flag: &str| {
            argv.iter()
                .position(|a| a == flag)
                .and_then(|i| argv.get(i + 1))
                .cloned()
                .unwrap_or_default()
        };
        match verb {
            "capture" if st.fail_capture => refused(),
            "capture" => {
                let footer = st
                    .footers
                    .get(&arg_after("-b"))
                    .cloned()
                    .unwrap_or_default();
                ok(format!("welcome\n\n{footer}\n"))
            }
            "ls" if st.bad_ls => ok(r#"{"error": "shape changed"}"#.to_string()),
            "ls" => {
                let sessions: Vec<Value> = st
                    .live
                    .iter()
                    .map(|s| rexlead::object! { "session_id" => s.as_str(), "label" => "team" })
                    .collect();
                ok(json::dumps(&rexlead::object! { "sessions" => sessions }))
            }
            "new" => {
                let id = st.new_session_id.clone();
                if !st.live.contains(&id) {
                    st.live.push(id.clone());
                }
                ok(format!(
                    r#"{{"session_id": "{id}", "initial_windows": [{{"window_id": "window:shell", "block_ids": ["{LEAD}"]}}]}}"#
                ))
            }
            "run" if st.fail_run => refused(),
            "run" => {
                let block = format!("block:01a1b969-0000-7000-8000-{:012}", st.next_block);
                st.next_block += 1;
                let dash = argv.iter().position(|a| a == "--").unwrap_or(argv.len());
                let launched = Launched {
                    cwd: arg_after("-c"),
                    label: arg_after("--label"),
                    argv: argv[dash + 1..].to_vec(),
                };
                st.launched.push(launched);
                if st.status_of(&block).is_none() {
                    st.set_status(&block, status("idle", BEFORE));
                }
                drop(st);
                let hook = self.on_launch.borrow_mut().take();
                if let Some(mut hook) = hook {
                    hook(self, &block);
                    self.on_launch.borrow_mut().get_or_insert(hook);
                }
                let st = self.state.borrow();
                if st.run_timeout {
                    return Err(CallError::TimedOut);
                }
                if let Some(answer) = st.run_answer.clone() {
                    return ok(answer);
                }
                ok(format!(
                    r#"{{"window_id": "{}", "block_ids": ["{block}"], "revision": 2}}"#,
                    block.replace("block:", "window:")
                ))
            }
            "do" if argv[5].contains("set_window_label") => {
                if st.fail_label {
                    return refused();
                }
                let parts: Vec<String> = argv[5]
                    .split("([[")
                    .skip(1)
                    .map(|p| {
                        let raw = p.split("]]").next().unwrap_or_default();
                        json::loads(raw, json::Options::default())
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_string))
                            .unwrap_or_default()
                    })
                    .collect();
                st.tab_labels.insert(parts[0].clone(), parts[1].clone());
                ok(r#"[{"revision":3}]"#.to_string())
            }
            "do" if argv[5].contains("list_blocks") && st.bad_sessions.contains(&argv[3]) => {
                ok("{}".to_string())
            }
            "do" if argv[5].contains("list_blocks") && st.bad_blocks => ok("{}".to_string()),
            "do" if argv[5].contains("list_blocks") => {
                let mut blocks: Vec<Value> = st
                    .statuses
                    .iter()
                    .map(|(b, _)| rexlead::object! { "block_id" => b.as_str() })
                    .collect();
                blocks.push(rexlead::object! { "block_id" => LEAD });
                ok(json::dumps(&rexlead::object! { "blocks" => blocks }))
            }
            "do" => {
                let block = argv[5]
                    .split("([[")
                    .nth(1)
                    .and_then(|p| p.split("]]").next())
                    .unwrap_or_default()
                    .trim_matches('"')
                    .to_string();
                let records = match st.status_of(&block) {
                    Some(record) => Value::Array(vec![record.clone()]),
                    None => Value::Object(json::Object::new()),
                };
                ok(json::dumps(&rexlead::object! { "records" => records }))
            }
            "api" if st.fail_paste == Fail::Timeout => Err(CallError::TimedOut),
            "api" if st.fail_paste == Fail::Io => {
                Err(CallError::Io(io::Error::from_raw_os_error(libc::EIO)))
            }
            "send-key" if st.fail_keys == Fail::Io => {
                Err(CallError::Io(io::Error::from_raw_os_error(libc::EIO)))
            }
            "api" if st.fail_paste == Fail::Refuse => refused(),
            "send-key" if st.fail_keys == Fail::Timeout => Err(CallError::TimedOut),
            "send-key" if st.fail_keys == Fail::Refuse => refused(),
            "api" => {
                let payload = support::j(&argv[4]);
                let block = support::at(&payload, &["block_id"])
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let text = support::at(&payload, &["event", "payload", "text"])
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                st.writes.push(Write::Paste(block.clone(), text.clone()));
                drop(st);
                let hook = self.responders.borrow_mut().remove(&block);
                if let Some(mut hook) = hook {
                    hook(self, &text);
                    self.responders.borrow_mut().entry(block).or_insert(hook);
                }
                ok("{}".to_string())
            }
            "send-key" => {
                let block = argv[5].clone();
                st.writes
                    .push(Write::Keys(block.clone(), argv[6..].to_vec()));
                let count = st
                    .writes
                    .iter()
                    .filter(|w| matches!(w, Write::Keys(b, _) if *b == block))
                    .count();
                drop(st);
                let hook = self.key_hooks.borrow_mut().remove(&block);
                if let Some(mut hook) = hook {
                    hook(self, count);
                    self.key_hooks.borrow_mut().entry(block).or_insert(hook);
                }
                ok(String::new())
            }
            "block" if st.fail_close => refused(),
            "block" if st.close_io => Err(CallError::Io(io::Error::from_raw_os_error(libc::EIO))),
            "block" => {
                let block = argv[argv.len() - 1].clone();
                st.closed.push(block.clone());
                st.statuses.retain(|(b, _)| *b != block);
                ok(String::new())
            }
            _ => panic!("unexpected rex call: {argv:?}"),
        }
    }
}

/// The transport the commands see: the fake behind an `Rc`.
pub struct FakeTransport(pub Rc<FakeRex>);

impl Transport for FakeTransport {
    fn run(&self, argv: &[OsString]) -> Result<Done, CallError> {
        let argv: Vec<String> = argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        self.0.answer(&argv)
    }

    fn events(&self, _argv: &[OsString]) -> io::Result<Box<dyn EventStream>> {
        let fake = &self.0;
        if fake.state.borrow().fail_events {
            return Err(io::Error::from_raw_os_error(libc::ENOENT));
        }
        FakeRex::run_hook(&fake.on_events, fake);
        let mut st = fake.state.borrow_mut();
        let lines = match st.event_batches.as_mut() {
            Some(batches) if !batches.is_empty() => batches.remove(0),
            Some(_) => Vec::new(),
            None => std::mem::take(&mut st.queued),
        };
        Ok(Box::new(Stream::new(
            lines.concat().into_bytes(),
            st.close_stream,
        )))
    }
}

/// A real pipe: queued bytes are fed concurrently; with `close == false` the
/// write end stays open, so a wait blocks until its deadline.
pub struct Stream {
    read: RawFd,
    write: Option<RawFd>,
    writer: Option<std::thread::JoinHandle<()>>,
}

impl Stream {
    pub fn new(bytes: Vec<u8>, close: bool) -> Stream {
        let mut fds = [0; 2];
        // SAFETY: a two-element array for pipe(2).
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0, "pipe");
        let (read, write) = (fds[0], fds[1]);
        let writer = std::thread::spawn(move || {
            let mut pending = &bytes[..];
            while !pending.is_empty() {
                // SAFETY: writing from a live slice to our own pipe end.
                let n = unsafe { libc::write(write, pending.as_ptr().cast(), pending.len()) };
                if n <= 0 {
                    break; // The consumer reached its verdict and closed the stream.
                }
                pending = &pending[n as usize..];
            }
            if close {
                // SAFETY: closing the write end this thread owns.
                unsafe { libc::close(write) };
            }
        });
        Stream {
            read,
            write: (!close).then_some(write),
            writer: Some(writer),
        }
    }
}

impl EventStream for Stream {
    fn fd(&self) -> RawFd {
        self.read
    }

    fn terminate(&mut self) {
        // SAFETY: closing the read end this stream owns, once.
        unsafe { libc::close(self.read) };
        if let Some(writer) = self.writer.take() {
            writer.join().expect("the feeder thread");
        }
        if let Some(write) = self.write.take() {
            // SAFETY: the write end the feeder left open.
            unsafe { libc::close(write) };
        }
    }
}

/// The test threads of one binary share one process. A child spawned while a
/// command holds a task lock carries that lock's descriptor until its exec, so
/// a released `flock` stays held and the next non-waiting try reads it as busy.
/// Commands therefore run exclusively ([`exclusive`]), and every child a test
/// spawns itself takes [`spawning`].
static FORKS: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Held while a command runs: no test thread spawns a child meanwhile.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn exclusive() -> std::sync::RwLockWriteGuard<'static, ()> {
    FORKS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Held while a test spawns a child of its own.
pub fn spawning() -> std::sync::RwLockReadGuard<'static, ()> {
    FORKS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `git <args>` in `cwd`, which must succeed.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn git(cwd: &Path, args: &[&str]) {
    let _fork = spawning();
    let done = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run git");
    assert!(
        done.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn git_out(cwd: &Path, args: &[&str]) -> String {
    let _fork = spawning();
    let done = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run git");
    assert!(done.status.success(), "git {args:?}");
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn head(cwd: &Path) -> String {
    git_out(cwd, &["rev-parse", "HEAD"])
}

/// What one CLI call returned: exit code, stdout JSON, the envelope, warning lines.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub struct Ran {
    pub code: u8,
    pub out: Value,
    pub err: Value,
    pub warnings: Vec<String>,
}

impl Ran {
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn code(&self) -> &str {
        support::code(&self.err)
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn message(&self) -> &str {
        support::message(&self.err)
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn out(&self, path: &[&str]) -> &Value {
        support::at(&self.out, path)
    }
}

/// `test_team.py` `Fixture`: a scratch directory, a one-commit repository,
/// a brief, the environment, a counting nonce source and a fixed clock.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub struct Fixture {
    pub scratch: Scratch,
    pub repo: PathBuf,
    pub brief: PathBuf,
    pub env: RefCell<Vec<(String, OsString)>>,
    nonces: Rc<Cell<u64>>,
    /// Seconds added to SENT, the clock every command reads.
    pub offset: Rc<Cell<f64>>,
    pub timings: Cell<Timings>,
    pub which: RefCell<Which>,
    /// How each command's record saves flush the records directory; `None` is the real flush.
    pub directory_sync: Cell<Option<rexlead::store::DirectorySync>>,
    pub expects_retro_refusal: Cell<bool>,
    unchecked: RefCell<Vec<Vec<String>>>,
}

impl Fixture {
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn new(name: &str) -> Fixture {
        let scratch = Scratch::new(name);
        let repo = scratch.0.join("repo");
        std::fs::create_dir_all(&repo).expect("repo dir");
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("lib.py"), "x = 1\n").expect("lib.py");
        git(&repo, &["add", "-A"]);
        git(
            &repo,
            &[
                "-c",
                "user.email=t@t",
                "-c",
                "user.name=t",
                "commit",
                "-qm",
                "init",
            ],
        );
        let brief = scratch.0.join("brief.md");
        std::fs::write(&brief, "# Brief\n\nAdd a function.\n").expect("brief");
        let env = vec![
            ("REX_TEAM_HOME".to_string(), scratch.home().into_os_string()),
            ("HOME".to_string(), scratch.0.join("home").into_os_string()),
        ];
        Fixture {
            scratch,
            repo,
            brief,
            env: RefCell::new(env),
            nonces: Rc::new(Cell::new(0xA11CE)),
            offset: Rc::new(Cell::new(0.0)),
            timings: Cell::new(Timings::default()),
            directory_sync: Cell::new(None),
            which: RefCell::new(Rc::new(|_: &str| true)),
            expects_retro_refusal: Cell::new(false),
            unchecked: RefCell::new(Vec::new()),
        }
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn root(&self) -> &Path {
        &self.scratch.0
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn home(&self) -> PathBuf {
        self.scratch.home()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn repo_str(&self) -> String {
        self.repo.display().to_string()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn set_env(&self, name: &str, value: &str) {
        let mut env = self.env.borrow_mut();
        env.retain(|(k, _)| k != name);
        env.push((name.to_string(), OsString::from(value)));
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn unset_env(&self, name: &str) {
        self.env.borrow_mut().retain(|(k, _)| k != name);
    }

    /// The clock: SENT plus the offset.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn now(&self) -> Stamp {
        clock_at(self.offset.get())
    }

    /// One CLI call against `fake`.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn cli(&self, fake: &Rc<FakeRex>, argv: &[&str]) -> Ran {
        let env = Env::of(self.env.borrow().clone());
        let offset = self.offset.clone();
        let nonces = self.nonces.clone();
        let argv_os: Vec<OsString> = argv.iter().map(OsString::from).collect();
        let seams = Seams {
            transport: Rc::new(FakeTransport(fake.clone())),
            which: self.which.borrow().clone(),
            timings: self.timings.get(),
            directory_sync: self.directory_sync.get(),
        };
        let _only = exclusive();
        let outcome = rexlead::run_with_seams(
            &argv_os,
            &env,
            Box::new(move || clock_at(offset.get())),
            Box::new(move || {
                let n = nonces.get();
                nonces.set(n + 1);
                format!("{n:016x}")
            }),
            seams,
        );
        let out = if outcome.stdout.is_empty() {
            Value::Null
        } else {
            support::j(&outcome.stdout)
        };
        let mut lines: Vec<String> = outcome
            .stderr
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect();
        let err = if lines.last().is_some_and(|l| l.starts_with('{')) {
            support::j(&lines.pop().unwrap_or_default())
        } else {
            Value::Null
        };
        if outcome.code == 1
            && argv[0] == "down"
            && !self.expects_retro_refusal.get()
            && support::code(&err) == "retro_required"
        {
            self.unchecked
                .borrow_mut()
                .push(argv.iter().map(|a| a.to_string()).collect());
        }
        Ran {
            code: outcome.code,
            out,
            err,
            warnings: lines,
        }
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn up(&self, fake: &Rc<FakeRex>) -> Ran {
        let repo = self.repo_str();
        let ran = self.cli(fake, &["up", "--task", "t1", "--repo", &repo]);
        assert_eq!(ran.code, 0, "up: {:?}", ran.err);
        ran
    }

    /// `up`, then `spawn --role <role> --agent claude --model haiku <extra>`.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn spawned(&self, fake: &Rc<FakeRex>, role: &str, extra: &[&str]) -> Ran {
        self.up(fake);
        let mut argv = vec![
            "spawn", "--task", "t1", "--role", role, "--agent", "claude", "--model", "haiku",
        ];
        argv.extend_from_slice(extra);
        let ran = self.cli(fake, &argv);
        assert_eq!(ran.code, 0, "spawn: {:?}", ran.err);
        ran
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn state(&self) -> Value {
        self.scratch.state("t1")
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn put_state(&self, record: &Value) {
        self.scratch.put("t1", record);
    }

    /// Runs `f` on the record and writes it back.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn edit_state(&self, f: impl FnOnce(&mut Value)) {
        let mut record = self.state();
        f(&mut record);
        self.put_state(&record);
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn shorten(&self, f: impl FnOnce(&mut Timings)) {
        let mut t = self.timings.get();
        f(&mut t);
        self.timings.set(t);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(
                *self.unchecked.borrow(),
                Vec::<Vec<String>>::new(),
                "a `down` was refused with retro_required and the test never checked it"
            );
        }
    }
}

/// SENT plus `offset` seconds: read on every call, as `test_team.py` `Fixture.clock` is.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn clock_at(offset: f64) -> Stamp {
    let sent = Stamp::parse(support::SENT).expect("SENT");
    let micros = sent.unix_micros().expect("aware") + (offset * 1e6) as i128;
    Stamp::from_unix_micros(i64::try_from(micros).expect("micros"))
}

/// `record[path]` as a string.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn s<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    support::at(value, path).as_str().unwrap_or_default()
}

#[allow(dead_code)] // not every suite that mounts this module uses it
fn step<'v>(here: &'v mut Value, key: &str) -> &'v mut Value {
    match here {
        Value::Object(o) => o.get_mut(key).expect("an existing key"),
        Value::Array(a) => {
            let i: usize = key.parse().expect("an index");
            &mut a[i]
        }
        _ => panic!("no container at {key}"),
    }
}

/// Sets `record[path...]`, where a numeric step indexes an array.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn put(record: &mut Value, path: &[&str], value: Value) {
    let (last, parents) = path.split_last().expect("a path");
    let mut here = record;
    for key in parents {
        here = step(here, key);
    }
    here.as_object_mut()
        .expect("an object")
        .insert(*last, value);
}

/// Removes `record[path...]`, where a numeric step indexes an array.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn remove(record: &mut Value, path: &[&str]) {
    let (last, parents) = path.split_last().expect("a path");
    let mut here = record;
    for key in parents {
        here = step(here, key);
    }
    here.as_object_mut().expect("an object").remove(last);
}
