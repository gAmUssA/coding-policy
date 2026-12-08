//! A worker's tab label, `<role> · <agent>[ · <suffix>]`: `team.py`
//! `Team._label` and the one `rex` call it makes (`Rex.set_window_label`).
//! The label is cosmetic: a failure is reported in the result, never raised.
//! Rex's stderr is never echoed: it can carry tokens or pasted text.

use super::paths::arg_of;
use super::process::{self, Timed};
use crate::context::Ctx;
use crate::error::{Failure, os_error_class};
use crate::json::{Object, Text, Value};
use crate::pytext;
use std::ffi::OsString;
use std::process::Command;
use std::time::Duration;

/// `rex.py` `CALL_TIMEOUT_SEC`.
pub const CALL_TIMEOUT_SEC: u64 = 30;

/// `rex.py` `lua_json`: a Lua expression decoding `value` from JSON in a long bracket.
pub fn lua_json(value: &Value) -> String {
    let text = crate::json::dumps(value);
    let mut level = 0;
    while text.contains(&format!("]{}]", "=".repeat(level))) {
        level += 1;
    }
    let eq = "=".repeat(level);
    format!("rex.json.decode([{eq}[{text}]{eq}])")
}

/// `rex do -s <session> -e <script>`: Ok, or the message a `RexError` carries.
fn rex_do(ctx: &Ctx, session: &Text, script: &str) -> Result<Result<(), String>, Failure> {
    let binary = ctx.rex_bin.to_string_lossy().into_owned();
    let argv: Vec<OsString> = vec![
        "do".into(),
        "-s".into(),
        arg_of(session)?,
        "-e".into(),
        script.into(),
    ];
    let timed = process::run(
        Command::new(&ctx.rex_bin).args(&argv),
        Duration::from_secs(CALL_TIMEOUT_SEC),
    );
    Ok(match timed {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "`{binary}` not found — install Rex or pass --rex with its path"
        )),
        // team.py lets any other OSError escape the cosmetic label; the label's contract is to never fail the command.
        Err(err) => Err(format!(
            "`{binary}` could not be started ({}) — check that it is Rex and executable, or pass --rex with its path",
            os_error_class(&err)
        )),
        Ok(Timed::TimedOut) => Err(format!(
            "`rex do` did not answer within {CALL_TIMEOUT_SEC}s — check the server with `rex whoami`"
        )),
        Ok(Timed::Done { status, .. }) if !status.success() => Err(format!(
            "`rex do` exited {} — check the server with `rex whoami` and the session with `rex ls`",
            process::returncode(&status)
        )),
        Ok(Timed::Done { .. }) => Ok(()),
    })
}

/// `team.py` `Team._label`: names the worker's tab and answers the result's `tab_label` fields.
pub fn label(
    ctx: &Ctx,
    record: &Object,
    role: &str,
    suffix: Option<&str>,
) -> Result<Vec<(&'static str, Value)>, Failure> {
    let worker = crate::records::worker(record, role)?;
    let agent = worker
        .get("agent")
        .map_or_else(|| Text::from("None"), pytext::str_value);
    let mut text = format!("{role} · {}", agent.to_lossy());
    if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
        text.push_str(" · ");
        text.push_str(suffix);
    }
    let window = worker.get("window").cloned().unwrap_or(Value::Null);
    let script = format!(
        "return {{rex.session.set_window_label{{window_id = {}, label = {}}}}}",
        lua_json(&window),
        lua_json(&Value::str(text.as_str()))
    );
    let session = match record.get("session") {
        Some(Value::Str(session)) => session,
        _ => return Err(Failure::internal("TypeError")),
    };
    Ok(match rex_do(ctx, session, &script)? {
        Ok(()) => vec![("tab_label", Value::str(text))],
        Err(message) => vec![
            ("tab_label", Value::Null),
            ("tab_label_error", Value::str(message)),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_json_picks_a_bracket_level_the_text_does_not_close() {
        // rex.py lua_json for each value, Python 3.13.
        assert_eq!(
            lua_json(&Value::str("window:a")),
            "rex.json.decode([[\"window:a\"]])"
        );
        assert_eq!(
            lua_json(&Value::str("a]]b]=]c")),
            "rex.json.decode([==[\"a]]b]=]c\"]==])"
        );
        assert_eq!(
            lua_json(&Value::str("dev · claude")),
            "rex.json.decode([[\"dev \\u00b7 claude\"]])"
        );
    }
}
