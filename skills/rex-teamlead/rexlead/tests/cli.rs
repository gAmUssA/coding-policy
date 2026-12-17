//! The `rexlead` binary as a process: exit code, stdout and stderr bytes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A directory removed when dropped; unique per test within this process.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("rexlead-cli-{}-{n}-{name}", std::process::id()));
        fs::create_dir_all(&dir).expect("create the scratch directory");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("warning: could not remove {}: {err}", self.0.display());
        }
    }
}

/// Runs the binary with only HOME and REX_TEAM_HOME set, both inside `scratch`.
fn rexlead(scratch: &Path, argv: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rexlead"))
        .args(argv)
        .env_clear()
        .env("HOME", scratch.join("home"))
        .env("REX_TEAM_HOME", scratch.join("state"))
        .current_dir(scratch)
        .output()
        .expect("run rexlead")
}

fn envelope(code: &str, message: &str) -> String {
    format!("{{\"error\": {{\"code\": \"{code}\", \"message\": \"{message}\"}}}}\n")
}

fn assert_outcome(output: &Output, code: i32, stdout: &str, stderr: &str, argv: &[&str]) {
    assert_eq!(output.status.code(), Some(code), "{argv:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), stdout, "{argv:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), stderr, "{argv:?}");
}

/// Every subcommand with every option it takes, and the options it requires.
const COMMANDS: &[(&str, &[&str], &str)] = &[
    (
        "up",
        &["--task", "t1", "--repo", "/r", "--title", "Round"],
        "--task, --repo",
    ),
    (
        "spawn",
        &[
            "--task",
            "t1",
            "--role",
            "dev",
            "--agent",
            "claude",
            "--model",
            "m",
            "--effort",
            "e",
            "--ref",
            "abc",
            "--read-only",
            "--timeout",
            "5",
            "--safe",
        ],
        "--task, --role, --agent",
    ),
    (
        "assign",
        &["--task", "t1", "--role", "dev", "--brief", "b.md", "--fix"],
        "--task, --role, --brief",
    ),
    (
        "wait",
        &["--task", "t1", "--role", "dev", "--timeout", "5"],
        "--task, --role",
    ),
    (
        "candidate",
        &["--task", "t1", "--role", "dev", "--sha", "abc"],
        "--task, --role, --sha",
    ),
    (
        "check",
        &[
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            "abc",
            "--run",
            "true",
            "--run",
            "false",
            "--timeout",
            "5",
        ],
        "--task, --role, --candidate, --run",
    ),
    (
        "verdict",
        &["--task", "t1", "--role", "rev", "--candidate", "abc"],
        "--task, --role, --candidate",
    ),
    (
        "diagnose",
        &[
            "--task",
            "t1",
            "--role",
            "judge",
            "--assessment",
            "spec-investigator",
            "--candidate",
            "abc",
        ],
        "--task, --role, --assessment, --candidate",
    ),
    ("attention", &["--task", "t1", "--all"], "--task"),
    (
        "resolve",
        &["--task", "t1", "--id", "a1", "--resolution", "done"],
        "--task, --id, --resolution",
    ),
    ("stow", &["--task", "t1", "--note", "n"], "--task, --note"),
    ("resume", &["--task", "t1", "--id", "s1"], "--task"),
    (
        "standup",
        &["--task", "t1", "--ask", "--timeout", "2.5"],
        "--task",
    ),
    ("retro", &["--task", "t1", "--note", "n"], "--task, --note"),
    ("retros", &["--task", "t1", "--id", "r1"], "--task"),
    ("ledger", &["--task", "t1"], "--task"),
    (
        "package",
        &["--task", "t1", "--candidate", "abc"],
        "--task, --candidate",
    ),
    (
        "evidence",
        &[
            "--task",
            "t1",
            "--candidate",
            "abc",
            "--kind",
            "release",
            "--result",
            "pending",
            "--pr",
            "12",
        ],
        "--task, --candidate, --kind, --result",
    ),
    ("authority", &["--task", "t1"], "--task"),
    (
        "suggest",
        &[
            "--task", "t1", "--role", "dev", "--avoid", "codex", "--avoid", "grok", "--writer",
        ],
        "--task, --role",
    ),
    ("status", &["--task", "t1"], "--task"),
    ("down", &["--task", "t1", "--role", "dev"], "--task"),
    ("board", &["--project", "/r", "--width", "100"], ""),
];

#[test]
fn every_command_the_parser_accepts_has_a_handler() {
    let missing: Vec<&str> = rexlead::cli::COMMANDS
        .iter()
        .map(|c| c.name)
        .filter(|name| rexlead::commands::find(name).is_none())
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
    let named: Vec<&str> = COMMANDS.iter().map(|(name, _, _)| *name).collect();
    for command in rexlead::cli::COMMANDS {
        assert!(
            named.contains(&command.name),
            "{} has a sample",
            command.name
        );
    }
}

#[test]
fn every_ported_task_command_parses_every_option_and_reads_the_record() {
    let scratch = Scratch::new("ported");
    let ported: Vec<_> = COMMANDS
        .iter()
        .filter(|(name, _, _)| {
            !matches!(*name, "board" | "up") && rexlead::commands::find(name).is_some()
        })
        .collect();
    let names: Vec<&str> = ported.iter().map(|(name, _, _)| *name).collect();
    for name in [
        "attention",
        "ledger",
        "retros",
        "resume",
        "spawn",
        "assign",
        "wait",
        "status",
        "suggest",
        "down",
        "standup",
        "candidate",
        "check",
        "verdict",
        "package",
        "authority",
        "diagnose",
        "resolve",
        "stow",
        "retro",
    ] {
        assert!(names.contains(&name), "{name} is ported");
    }
    for (name, options, _) in ported {
        let mut argv = vec!["--rex", "/bin/rex", *name];
        argv.extend_from_slice(options);
        let expected = envelope(
            "no_task",
            "no team state for task t1 \\u2014 run `team up --task t1` first",
        );
        assert_outcome(&rexlead(&scratch.0, &argv), 1, "", &expected, &argv);
    }
}

#[test]
fn every_command_names_its_missing_required_options() {
    let scratch = Scratch::new("required");
    for (name, _, required) in COMMANDS
        .iter()
        .filter(|(_, _, required)| !required.is_empty())
    {
        let expected = envelope(
            "usage_error",
            &format!("the following arguments are required: {required}"),
        );
        assert_outcome(&rexlead(&scratch.0, &[name]), 2, "", &expected, &[name]);
    }
}

#[test]
fn usage_errors_are_the_json_envelope() {
    let scratch = Scratch::new("envelope");
    let expected = envelope(
        "usage_error",
        "the following arguments are required: --role, --agent",
    );
    assert_outcome(
        &rexlead(&scratch.0, &["spawn", "--task", "t1"]),
        2,
        "",
        &expected,
        &["spawn"],
    );
}

#[test]
fn task_ids_are_validated() {
    let scratch = Scratch::new("task-ids");
    for task in ["../x", "a/b", "Up"] {
        let argv = ["up", "--task", task, "--repo", "/r"];
        let expected = envelope("usage_error", "task must match [a-z][a-z0-9-]{0,30}");
        assert_outcome(&rexlead(&scratch.0, &argv), 2, "", &expected, &argv);
    }
    let written: Vec<_> = fs::read_dir(&scratch.0)
        .expect("list the scratch directory")
        .collect();
    assert!(written.is_empty(), "a refused task wrote {written:?}");
}

/// `up` creates the record, so only `up` refuses a `lead-` task id; a refused `up` writes nothing.
#[test]
fn a_new_task_id_in_the_lead_marker_lock_namespace_is_refused_naming_why() {
    let scratch = Scratch::new("lead-task");
    let expected = envelope(
        "usage_error",
        "a new task must not start with `lead-`: the lead-marker locks use `lead-<session>.lock` in REX_TEAM_HOME; pick another task id",
    );
    let argv = ["up", "--task", "lead-x", "--repo", "/r"];
    assert_outcome(&rexlead(&scratch.0, &argv), 2, "", &expected, &argv);
    let written: Vec<_> = fs::read_dir(&scratch.0)
        .expect("list the scratch directory")
        .collect();
    assert!(written.is_empty(), "a refused task wrote {written:?}");
    // Every other command still takes a `lead-` id, and only the prefix is reserved for `up`.
    for argv in [
        &["status", "--task", "lead-x"][..],
        &["up", "--task", "leader", "--repo", "/r"][..],
    ] {
        let ran = rexlead(&scratch.0, argv);
        assert!(
            !String::from_utf8_lossy(&ran.stderr).contains("usage_error"),
            "{argv:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

#[test]
fn a_command_line_without_a_command_is_a_usage_error() {
    let scratch = Scratch::new("no-command");
    let expected = envelope(
        "usage_error",
        "the following arguments are required: command",
    );
    assert_outcome(&rexlead(&scratch.0, &[]), 2, "", &expected, &[]);
}

#[test]
fn help_prints_usage_on_stdout_and_exits_0() {
    let scratch = Scratch::new("help");
    let output = rexlead(&scratch.0, &["status", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .starts_with("usage: team status [-h] --task TASK\n")
    );
}

/// Outcomes Python 3.13.17's `int` and `float` give for these option values.
#[test]
fn numbers_are_accepted_exactly_where_python_3_13_accepts_them() {
    let scratch = Scratch::new("numbers");
    let nines_4300 = "9".repeat(4300);
    let nines_4301 = "9".repeat(4301);
    let accepted: &[(&str, &str)] = &[
        ("--timeout", "\u{663}"),
        ("--timeout", "\u{661}_\u{660}"),
        ("--timeout", "\u{ff13}"),
        ("--timeout", "-\u{663}"),
        ("--timeout", "\u{a0}5\u{3000}"),
        ("--timeout", "\u{b}7\u{c}"),
        ("--timeout", "\u{85}1"),
        ("--timeout", &nines_4300),
    ];
    for (option, value) in accepted {
        let argv = ["wait", "--task", "t", "--role", "r", option, value];
        let output = rexlead(&scratch.0, &argv);
        assert_eq!(output.status.code(), Some(1), "{value:?} should parse");
    }
    for value in [
        "\u{661}.\u{665}",
        "\u{663}e\u{663}",
        "\u{2003}1",
        "1_0e1_0",
        "+nan",
        "1e500",
    ] {
        let argv = ["standup", "--task", "t", "--timeout", value];
        assert_eq!(
            rexlead(&scratch.0, &argv).status.code(),
            Some(1),
            "{value:?} should parse"
        );
    }
    let argv = ["board", "--width", "\u{668}\u{660}"];
    assert_eq!(
        rexlead(&scratch.0, &argv).status.code(),
        Some(0),
        "board --width ٨٠ should parse and render"
    );

    let refused: &[(&str, &str, String)] = &[
        (
            "wait",
            "\u{1c}1",
            "argument --timeout: invalid int value: '\\\\x1c1'".to_string(),
        ),
        (
            "wait",
            "\u{7f}1",
            "argument --timeout: invalid int value: '\\\\x7f1'".to_string(),
        ),
        (
            "wait",
            "+ 1",
            "argument --timeout: invalid int value: '+ 1'".to_string(),
        ),
        (
            "wait",
            &nines_4301,
            format!("argument --timeout: invalid int value: '{nines_4301}'"),
        ),
        (
            "standup",
            "\u{1c}1.5",
            "argument --timeout: invalid float value: '\\\\x1c1.5'".to_string(),
        ),
        (
            "standup",
            "1e_1",
            "argument --timeout: invalid float value: '1e_1'".to_string(),
        ),
    ];
    for (command, value, message) in refused {
        let argv: Vec<&str> = if *command == "wait" {
            vec!["wait", "--task", "t", "--role", "r", "--timeout", value]
        } else {
            vec!["standup", "--task", "t", "--timeout", value]
        };
        let expected = envelope("usage_error", message);
        assert_outcome(&rexlead(&scratch.0, &argv), 2, "", &expected, &argv);
    }
}

#[test]
fn the_session_start_status_is_one_private_argument_outside_the_team_parser() {
    let scratch = Scratch::new("status-mode");
    assert_outcome(
        &rexlead(&scratch.0, &["--session-start-status"]),
        0,
        "",
        "",
        &["--session-start-status"],
    );
    for argv in [
        &["--session-start-status", "status"][..],
        &["status", "--session-start-status"][..],
    ] {
        let output = rexlead(&scratch.0, argv);
        assert_eq!(output.status.code(), Some(2), "{argv:?}");
        assert!(output.stdout.is_empty(), "{argv:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("\"code\": \"usage_error\""),
            "{argv:?}"
        );
    }
    let help = rexlead(&scratch.0, &["--help"]);
    assert!(!String::from_utf8_lossy(&help.stdout).contains("session-start"));
    let written: Vec<_> = fs::read_dir(&scratch.0)
        .expect("list the scratch directory")
        .collect();
    assert!(written.is_empty(), "the status mode wrote {written:?}");
}

/// `rexlead up` in a fresh repo with `rex` the script `body`, which reaches the
/// test on fd 3; the test's copy of that pipe's write end is closed once spawned.
/// `ignored` starts with SIG_IGN, as under `nohup` or a shell without job control.
fn up_with_rex(
    scratch: &Scratch,
    body: &str,
    ignored: Option<i32>,
) -> (std::process::Child, std::io::PipeReader) {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    let repo = scratch.0.join("repo");
    fs::create_dir_all(&repo).expect("repo");
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .expect("git init");
    assert!(init.success());
    let rex = scratch.0.join("rex");
    fs::write(&rex, format!("#!/bin/sh\n{body}\n")).expect("fake rex");
    fs::set_permissions(&rex, fs::Permissions::from_mode(0o755)).expect("chmod");
    let (reader, writer) = std::io::pipe().expect("pipe");
    let fd = writer.as_raw_fd();
    let mut command = Command::new(env!("CARGO_BIN_EXE_rexlead"));
    command
        .args(["up", "--task", "t1", "--repo"])
        .arg(&repo)
        .env_clear()
        .env("HOME", scratch.0.join("home"))
        .env("REX_TEAM_HOME", scratch.0.join("state"))
        .env("REX_TEAM_REX_BIN", &rex)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .current_dir(&scratch.0)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // SAFETY: dup2 and signal are async-signal-safe and touch only this child's own state.
    // Set dispositions: a test run under `nohup` or as a background job would otherwise ignore the signal.
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(fd, 3) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            for (signal, _) in SIGNALS {
                let disposition = if Some(signal) == ignored {
                    libc::SIG_IGN
                } else {
                    libc::SIG_DFL
                };
                if libc::signal(signal, disposition) == libc::SIG_ERR {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("rexlead");
    drop(writer);
    (child, reader)
}

const SIGNALS: [(i32, &str); 3] = [
    (libc::SIGINT, "INT"),
    (libc::SIGTERM, "TERM"),
    (libc::SIGHUP, "HUP"),
];

/// A signal that ends `rexlead` outside `check` ends the `rex` call it was waiting on first:
/// that call runs in its own process group, which the terminal's signal never reaches.
#[test]
fn a_signal_that_ends_rexlead_ends_the_rex_call_it_was_waiting_on() {
    use std::io::BufRead;
    use std::os::unix::process::ExitStatusExt;
    for (signal, name) in SIGNALS {
        let scratch = Scratch::new(&format!("signal-{name}"));
        // The fake writes its pid once it runs: the read returns then, or at EOF if rexlead never ran it.
        let (mut child, reader) = up_with_rex(&scratch, "echo $$ >&3\nexec sleep 30 3>&-", None);
        let mut line = String::new();
        std::io::BufReader::new(reader)
            .read_line(&mut line)
            .expect("read the fake's pid");
        let Ok(hung) = line.trim().parse::<i32>() else {
            let _killed = child.kill();
            panic!("{name}: the fake rex never ran: {line:?}");
        };
        let pid = i32::try_from(child.id()).expect("pid");
        // SAFETY: kill has no memory preconditions; the target is the rexlead child this test spawned.
        unsafe { libc::kill(pid, signal) };
        let status = child.wait().expect("rexlead exits");
        // rexlead reaps its direct child before raising the signal, so the fake is gone by now.
        // SAFETY: kill with signal 0 only checks that `hung` exists.
        let alive = unsafe { libc::kill(hung, 0) } == 0;
        if alive {
            // SAFETY: kill has no memory preconditions; this is the test's own fake rex.
            unsafe { libc::kill(hung, libc::SIGKILL) };
        }
        assert!(!alive, "{name}: the rex call {hung} outlived rexlead");
        // The command still dies of the signal: no caller reads a cancelled call as an answer.
        assert_eq!(status.signal(), Some(signal), "{name}: {status:?}");
    }
}

/// A signal caught while the `rex` call finishes is not lost: the wait returns the
/// finished call, then rexlead dies of the signal instead of going on with the command.
#[test]
fn a_signal_caught_as_the_rex_call_finishes_still_ends_rexlead() {
    use std::os::unix::process::ExitStatusExt;
    for (signal, name) in SIGNALS {
        let scratch = Scratch::new(&format!("finished-{name}"));
        // The fake signals rexlead, its parent, and exits at once: the wait sees a finished child.
        let (mut child, reader) =
            up_with_rex(&scratch, &format!("kill -{name} $PPID\nexit 0"), None);
        drop(reader);
        let status = child.wait().expect("rexlead exits");
        assert_eq!(status.signal(), Some(signal), "{name}: {status:?}");
    }
}

/// A signal rexlead was started ignoring stays ignored: the `rex` call it lands on
/// finishes, and the command ends as it does with no signal at all.
#[test]
fn a_signal_rexlead_was_started_ignoring_never_cancels_a_rex_call() {
    use std::io::Read;
    for (signal, name) in SIGNALS {
        // Only the first call signals: rexlead, then itself, whose disposition it inherited.
        let first = |kills: &str| {
            format!(
                "if [ ! -e \"$0.ran\" ]; then\n: > \"$0.ran\"\n{kills}echo finished >&3\nfi\nexit 0"
            )
        };
        let control = Scratch::new(&format!("ignored-control-{name}"));
        let (mut child, mut reader) = up_with_rex(&control, &first(""), Some(signal));
        let mut said = String::new();
        reader.read_to_string(&mut said).expect("read the control");
        let expected = child.wait().expect("rexlead exits");
        assert_eq!(said, "finished\n", "{name}: the control call");
        let scratch = Scratch::new(&format!("ignored-{name}"));
        let kills = format!("kill -{name} $PPID\nkill -{name} $$\n");
        let (mut child, mut reader) = up_with_rex(&scratch, &first(&kills), Some(signal));
        let mut said = String::new();
        reader.read_to_string(&mut said).expect("read the fake");
        let status = child.wait().expect("rexlead exits");
        // The fake outlives its own signal only with the SIG_IGN rexlead was started with.
        assert_eq!(said, "finished\n", "{name}: the rex call did not finish");
        assert_eq!(status, expected, "{name}: {status:?} against {expected:?}");
    }
}
