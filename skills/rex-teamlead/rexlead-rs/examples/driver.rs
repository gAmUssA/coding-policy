//! Test driver for the cross-language suite (tests/compat.rs): never built
//! by `cargo build`, never shipped as a binary.
//!
//! Usage:
//!   driver cli <iso-now> <team args...>   the CLI with a fixed clock and counting nonces
//!   driver stop                            the Stop gate on stdin
//!   driver hold <home> <lock> <ready-file> take the lock, create <ready-file>, hold until stdin closes
//!   driver try <home> <lock>               print `busy` or `taken` for a lock tried without waiting
//!   driver note <home> <task> <n> <tag>    n times: under the task lock, load, append a ledger
//!                                          `package` fact with candidate <tag>-<i>, save
//!   driver load <home> <task>              load (migrating an older record) and print nothing
//!   driver record <home> <task> <iso-now> <event> <field>=<value>...
//!                                          one ledger fact under the lock, as `team.py` `_record`
//!   driver attend <home> <task> <iso-now> <kind> <role> <detail>
//!                                          one obligation under the lock, as `team.py` `_attend`
//! Exit 0 on success; 1 with the failure on stderr.

use rexlead::context::Env;
use rexlead::isotime::Stamp;
use rexlead::json::Value;
use rexlead::store::{LockError, Store};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(rexlead::json::STACK_BYTES)
        .spawn(move || drive(&args));
    match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(Ok(code))) => code,
        Ok(Ok(Err(message))) => {
            eprintln!("driver: {message}");
            ExitCode::FAILURE
        }
        _ => {
            eprintln!("driver: the driver thread failed");
            ExitCode::FAILURE
        }
    }
}

fn text(args: &[OsString], i: usize) -> Result<String, String> {
    args.get(i)
        .and_then(|a| a.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("argument {i} is missing or not UTF-8"))
}

fn drive(args: &[OsString]) -> Result<ExitCode, String> {
    match text(args, 0)?.as_str() {
        "cli" => {
            let now = Stamp::parse(&text(args, 1)?).ok_or("the clock is not an ISO timestamp")?;
            let mut counter = 0xA11CE_u64;
            let outcome = rexlead::run_with(
                &args[2..],
                &Env::from_process(),
                Box::new(move || now),
                Box::new(move || {
                    counter += 1;
                    format!("{counter:016x}")
                }),
            );
            std::io::stdout()
                .write_all(outcome.stdout.as_bytes())
                .map_err(|e| e.to_string())?;
            std::io::stderr()
                .write_all(outcome.stderr.as_bytes())
                .map_err(|e| e.to_string())?;
            Ok(ExitCode::from(outcome.code))
        }
        "stop" => {
            let mut stdin = Vec::new();
            std::io::stdin()
                .read_to_end(&mut stdin)
                .map_err(|e| e.to_string())?;
            let verdict = rexlead::hook::run(&stdin, &Env::from_process());
            std::io::stdout()
                .write_all(verdict.stdout.as_bytes())
                .map_err(|e| e.to_string())?;
            std::io::stderr()
                .write_all(verdict.stderr.as_bytes())
                .map_err(|e| e.to_string())?;
            Ok(ExitCode::SUCCESS)
        }
        "hold" => {
            let store = Store::new(&args[1]);
            let _lock = store
                .lock(&text(args, 2)?, true)
                .map_err(|e| format!("{e:?}"))?;
            std::fs::write(&args[3], b"held").map_err(|e| e.to_string())?;
            let mut sink = Vec::new();
            std::io::stdin()
                .read_to_end(&mut sink)
                .map_err(|e| e.to_string())?;
            Ok(ExitCode::SUCCESS)
        }
        "try" => {
            let store = Store::new(&args[1]);
            match store.lock(&text(args, 2)?, false) {
                Ok(_held) => println!("taken"),
                Err(LockError::Busy(_)) => println!("busy"),
                Err(LockError::Io(err)) => return Err(err.to_string()),
            }
            Ok(ExitCode::SUCCESS)
        }
        "note" => {
            let store = Store::new(&args[1]);
            let task = text(args, 2)?;
            let n: usize = text(args, 3)?.parse().map_err(|_| "n is not a number")?;
            let tag = text(args, 4)?;
            for i in 0..n {
                let fields = [
                    ("candidate", Value::str(format!("{tag}-{i}"))),
                    ("package", Value::str("/p.diff")),
                ];
                rexlead::records::record_saved(&store, &task, "package", &fields, Stamp::now())
                    .map_err(|f| f.envelope())?;
            }
            Ok(ExitCode::SUCCESS)
        }
        "load" => {
            let store = Store::new(&args[1]);
            store
                .load(&text(args, 2)?, true)
                .map_err(|e| format!("{e:?}"))?;
            Ok(ExitCode::SUCCESS)
        }
        "record" => {
            let store = Store::new(&args[1]);
            let now = Stamp::parse(&text(args, 3)?).ok_or("the clock is not an ISO timestamp")?;
            let event = text(args, 4)?;
            let mut fields = Vec::new();
            for i in 5..args.len() {
                let pair = text(args, i)?;
                let (name, value) = pair.split_once('=').ok_or("a field is not name=value")?;
                let value = match value {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    other => Value::str(other),
                };
                fields.push((name.to_string(), value));
            }
            let fields: Vec<(&str, Value)> = fields
                .iter()
                .map(|(n, v)| (n.as_str(), v.clone()))
                .collect();
            rexlead::records::record_saved(&store, &text(args, 2)?, &event, &fields, now)
                .map_err(|f| f.envelope())?;
            Ok(ExitCode::SUCCESS)
        }
        "attend" => {
            let store = Store::new(&args[1]);
            let now = Stamp::parse(&text(args, 3)?).ok_or("the clock is not an ISO timestamp")?;
            rexlead::records::attend_saved(
                &store,
                &text(args, 2)?,
                &text(args, 4)?,
                &text(args, 5)?,
                &text(args, 6)?,
                now,
            )
            .map_err(|f| f.envelope())?;
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("unknown driver command {other}")),
    }
}
