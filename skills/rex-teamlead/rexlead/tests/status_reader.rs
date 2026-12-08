//! The record boundary between this crate, the task records' owner, and the
//! session-start reader `hooks/rex-team-status.sh` (a non-owner that reads one
//! record version): a record `team up` and `team spawn` write is read, never
//! skipped as an older or unknown version. `rex` is a fake that cannot answer,
//! so the reader only counts the workers it read.

mod fake_rex;
mod support;

use fake_rex::{FakeRex, Fixture};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository root")
        .to_path_buf()
}

#[test]
fn a_record_the_owner_writes_is_read_by_the_session_start_reader() {
    let f = Fixture::new("status-reader");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let rex = f.root().join("rex-down");
    std::fs::write(&rex, "#!/bin/sh\nexit 1\n").expect("fake rex");
    std::fs::set_permissions(&rex, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let output = {
        let _fork = fake_rex::spawning();
        Command::new("bash")
            .arg(repo().join("hooks/rex-team-status.sh"))
            .env_remove("REX_SESSION")
            .env_remove("REX_TEAM_TASK")
            .env_remove("REX_TEAM_ROLE")
            .env_remove("SESSION_START_CHILD_DEADLINE_SEC")
            .env("REX_BLOCK", "block:the-lead")
            .env("REX_TEAM_HOME", f.home())
            .env("REX_TEAM_REX_BIN", &rex)
            .stdin(Stdio::null())
            .output()
            .expect("run the status hook")
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(stderr, "", "the reader warned about the owner's record");
    assert_eq!(
        stdout,
        "{\"additionalContext\": \"Session-start status — rex team: state unknown, `rex ls` gave no answer (1 recorded workers)\"}\n"
    );
}
