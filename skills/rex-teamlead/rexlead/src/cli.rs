//! The `team` command line, parsed with the semantics of Python 3.13's
//! argparse as `rexlead/team.py` `parser()` configures it: long options
//! abbreviate to any unambiguous prefix, `--opt=value` and `-h` work, and
//! every refusal is a usage message.
//!
//! The tables mirror `parser()` in declaration order, which fixes the order
//! of choices, abbreviation matches and missing-argument lists in messages.
//!
//! Numbers convert as Python 3.13's `int` and `float` convert text: Unicode
//! 15.1 decimal digits and whitespace, PEP 515 underscores, and at most 4,300
//! integer digits. An integer beyond `i64` keeps only its sign ([`Int`]).
//! Known divergences from Python, in message text only: `repr` escapes only
//! control and well-known invisible characters, and non-UTF-8 arguments
//! display lossily.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

/// How an option takes its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Int(i64),
    Float(f64),
    Flag,
    Append,
}

/// An integer option's value. Python accepts any integer of at most 4,300
/// digits; one beyond `i64` keeps only its sign, which every range rejects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Int {
    Exact(i64),
    Beyond { negative: bool },
}

impl Int {
    /// The value, or `i64::MAX`/`i64::MIN` for one beyond `i64`: every bound
    /// a command checks rejects or caps it as Python's unbounded `int` does.
    pub fn saturating(self) -> i64 {
        match self {
            Int::Exact(n) => n,
            Int::Beyond { negative: false } => i64::MAX,
            Int::Beyond { negative: true } => i64::MIN,
        }
    }
}

/// One option of a parser, as `add_argument` declares it.
#[derive(Debug)]
pub struct Opt {
    pub flag: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub help: Option<&'static str>,
}

/// One subcommand and its options.
#[derive(Debug)]
pub struct Command {
    pub name: &'static str,
    pub options: &'static [Opt],
}

const fn req(flag: &'static str) -> Opt {
    Opt {
        flag,
        kind: Kind::Text,
        required: true,
        help: None,
    }
}

const fn text(flag: &'static str, help: Option<&'static str>) -> Opt {
    Opt {
        flag,
        kind: Kind::Text,
        required: false,
        help,
    }
}

const fn int(flag: &'static str, default: i64, help: Option<&'static str>) -> Opt {
    Opt {
        flag,
        kind: Kind::Int(default),
        required: false,
        help,
    }
}

const fn flag(flag: &'static str, help: Option<&'static str>) -> Opt {
    Opt {
        flag,
        kind: Kind::Flag,
        required: false,
        help,
    }
}

/// `team.py` READY_TIMEOUT_SEC, DEFAULT_WAIT_TIMEOUT_SEC, DEFAULT_CHECK_TIMEOUT_SEC, ASK_TIMEOUT_SEC.
const READY_TIMEOUT_SEC: i64 = 90;
const DEFAULT_WAIT_TIMEOUT_SEC: i64 = 300;
const DEFAULT_CHECK_TIMEOUT_SEC: i64 = 1800;
const ASK_TIMEOUT_SEC: f64 = 120.0;
/// `board.py` DEFAULT_WIDTH.
const DEFAULT_BOARD_WIDTH: i64 = 80;

/// The top-level options besides `-h/--help`.
pub const TOP: &[Opt] = &[text("--rex", None)];

/// Every subcommand, in `parser()` order.
pub const COMMANDS: &[Command] = &[
    Command {
        name: "up",
        options: &[
            req("--task"),
            req("--repo"),
            text(
                "--title",
                Some("round title for the worker tabs, 1 to 80 characters"),
            ),
        ],
    },
    Command {
        name: "spawn",
        options: &[
            req("--task"),
            req("--role"),
            req("--agent"),
            text("--model", None),
            text("--effort", None),
            text(
                "--ref",
                Some("commit the worktree starts from (default: the task base)"),
            ),
            flag(
                "--read-only",
                Some("detached worktree, no branch (reviewers)"),
            ),
            int("--timeout", READY_TIMEOUT_SEC, None),
            flag(
                "--safe",
                Some(
                    "pass the ask-first flags of claude, grok or codex; other kinds are a usage error (default: allow-all)",
                ),
            ),
        ],
    },
    Command {
        name: "assign",
        options: &[
            req("--task"),
            req("--role"),
            req("--brief"),
            text(
                "--progress",
                Some("evidence of progress for the second repair"),
            ),
            flag(
                "--fix",
                Some("mark a repair, including on the first writer dispatch"),
            ),
        ],
    },
    Command {
        name: "wait",
        options: &[
            req("--task"),
            req("--role"),
            int("--timeout", DEFAULT_WAIT_TIMEOUT_SEC, None),
        ],
    },
    Command {
        name: "candidate",
        options: &[req("--task"), req("--role"), req("--sha")],
    },
    Command {
        name: "check",
        options: &[
            req("--task"),
            req("--role"),
            req("--candidate"),
            Opt {
                flag: "--run",
                kind: Kind::Append,
                required: true,
                help: Some("a check command, run with `bash -c`; repeat for more"),
            },
            flag(
                "--fail-fast",
                Some("stop after the first non-passing command"),
            ),
            int(
                "--timeout",
                DEFAULT_CHECK_TIMEOUT_SEC,
                Some("seconds per command"),
            ),
        ],
    },
    Command {
        name: "verdict",
        options: &[req("--task"), req("--role"), req("--candidate")],
    },
    Command {
        name: "diagnose",
        options: &[
            req("--task"),
            Opt {
                flag: "--role",
                kind: Kind::Text,
                required: true,
                help: Some("the judge"),
            },
            Opt {
                flag: "--assessment",
                kind: Kind::Text,
                required: true,
                help: Some("the investigator role the judge ruled on"),
            },
            req("--candidate"),
        ],
    },
    Command {
        name: "attention",
        options: &[
            req("--task"),
            flag("--all", Some("include resolved obligations")),
        ],
    },
    Command {
        name: "resolve",
        options: &[req("--task"), req("--id"), req("--resolution")],
    },
    Command {
        name: "stow",
        options: &[req("--task"), req("--note")],
    },
    Command {
        name: "resume",
        options: &[req("--task"), text("--id", None)],
    },
    Command {
        name: "standup",
        options: &[
            req("--task"),
            flag("--ask", None),
            Opt {
                flag: "--timeout",
                kind: Kind::Float(ASK_TIMEOUT_SEC),
                required: false,
                help: None,
            },
        ],
    },
    Command {
        name: "retro",
        options: &[req("--task"), req("--note")],
    },
    Command {
        name: "retros",
        options: &[req("--task"), text("--id", None)],
    },
    Command {
        name: "ledger",
        options: &[req("--task")],
    },
    Command {
        name: "evidence",
        options: &[
            req("--task"),
            req("--candidate"),
            req("--kind"),
            req("--result"),
            text("--pr", None),
        ],
    },
    Command {
        name: "package",
        options: &[req("--task"), req("--candidate")],
    },
    Command {
        name: "authority",
        options: &[req("--task")],
    },
    Command {
        name: "suggest",
        options: &[
            req("--task"),
            req("--role"),
            Opt {
                flag: "--avoid",
                kind: Kind::Append,
                required: false,
                help: None,
            },
            flag("--writer", None),
        ],
    },
    Command {
        name: "status",
        options: &[req("--task")],
    },
    Command {
        name: "down",
        options: &[req("--task"), text("--role", None)],
    },
    Command {
        name: "board",
        options: &[
            text(
                "--project",
                Some("a path inside the project's checkout; default every project"),
            ),
            int(
                "--width",
                DEFAULT_BOARD_WIDTH,
                Some("terminal cells the markdown may use"),
            ),
        ],
    },
];

/// An option's value after parsing; an absent option holds its default.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Absent,
    Text(OsString),
    Int(Int),
    Float(f64),
    Flag(bool),
    List(Vec<OsString>),
}

/// A command line that parsed.
#[derive(Debug)]
pub struct Invocation {
    pub rex: OsString,
    pub command: &'static Command,
    values: Vec<Value>,
}

impl Invocation {
    /// The value of the command's option `flag`, or `None` when it has no such option.
    pub fn value(&self, flag: &str) -> Option<&Value> {
        let index = self.command.options.iter().position(|o| o.flag == flag)?;
        self.values.get(index)
    }

    /// The text of option `flag`, when given.
    pub fn text(&self, flag: &str) -> Option<&OsStr> {
        match self.value(flag)? {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// What a command line asks for.
#[derive(Debug)]
pub enum Parsed {
    Run(Invocation),
    /// `-h/--help`: the text for stdout.
    Help(String),
    /// A refused command line: the usage message.
    Usage(String),
}

/// Parses `argv` (without the program name); `rex_default` is `--rex`'s
/// default, `$REX_TEAM_REX_BIN` or `rex`.
pub fn parse(argv: &[OsString], rex_default: OsString) -> Parsed {
    match parse_top(argv, rex_default) {
        Ok(invocation) => Parsed::Run(invocation),
        Err(Stop::Help(text)) => Parsed::Help(text),
        Err(Stop::Usage(message)) => Parsed::Usage(message),
    }
}

enum Stop {
    Help(String),
    Usage(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Help,
    Opt(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Sep {
    None,
    Empty,
    Eq,
}

#[derive(Clone)]
struct Match {
    target: Target,
    string: &'static str,
    sep: Sep,
    explicit: Option<Vec<u8>>,
}

/// One argument's class: a positional (`A`), the first `--`, or an option
/// with its candidate matches (none for an unknown option).
enum Class {
    Positional,
    Dash,
    Optional(Vec<Match>),
}

/// One argparse parser: its program name, description and options.
struct Table {
    prog: String,
    description: Option<&'static str>,
    options: &'static [Opt],
    strings: Vec<(&'static str, Target)>,
}

impl Table {
    fn new(prog: String, description: Option<&'static str>, options: &'static [Opt]) -> Table {
        let mut strings = vec![("-h", Target::Help), ("--help", Target::Help)];
        strings.extend(
            options
                .iter()
                .enumerate()
                .map(|(i, o)| (o.flag, Target::Opt(i))),
        );
        Table {
            prog,
            description,
            options,
            strings,
        }
    }

    fn exact(&self, arg: &[u8]) -> Option<(&'static str, Target)> {
        self.strings
            .iter()
            .copied()
            .find(|(s, _)| s.as_bytes() == arg)
    }

    fn name(&self, target: Target) -> String {
        match target {
            Target::Help => "-h/--help".to_string(),
            Target::Opt(i) => self.options[i].flag.to_string(),
        }
    }

    fn takes_value(&self, target: Target) -> bool {
        match target {
            Target::Help => false,
            Target::Opt(i) => !matches!(self.options[i].kind, Kind::Flag),
        }
    }

    fn classify_all(&self, args: &[OsString]) -> Vec<Class> {
        let mut classes = Vec::with_capacity(args.len());
        let mut after_dash = false;
        for arg in args {
            let bytes = arg.as_bytes();
            if after_dash {
                classes.push(Class::Positional);
            } else if bytes == b"--" {
                after_dash = true;
                classes.push(Class::Dash);
            } else {
                classes.push(match self.classify(bytes) {
                    Some(matches) => Class::Optional(matches),
                    None => Class::Positional,
                });
            }
        }
        classes
    }

    /// argparse `_parse_optional`: `None` for a positional, else the matches.
    fn classify(&self, arg: &[u8]) -> Option<Vec<Match>> {
        if arg.first() != Some(&b'-') {
            return None;
        }
        if let Some((string, target)) = self.exact(arg) {
            return Some(vec![Match {
                target,
                string,
                sep: Sep::None,
                explicit: None,
            }]);
        }
        if arg.len() == 1 {
            return None;
        }
        let (prefix, explicit) = partition(arg);
        if let Some(explicit) = explicit
            && let Some((string, target)) = self.exact(prefix)
        {
            return Some(vec![Match {
                target,
                string,
                sep: Sep::Eq,
                explicit: Some(explicit.to_vec()),
            }]);
        }
        let tuples = self.prefix_matches(arg);
        if !tuples.is_empty() {
            return Some(tuples);
        }
        if negative_number(arg) || arg.contains(&b' ') {
            return None;
        }
        Some(Vec::new())
    }

    /// argparse `_get_option_tuples` with `allow_abbrev`.
    fn prefix_matches(&self, arg: &[u8]) -> Vec<Match> {
        let (prefix, explicit) = partition(arg);
        let sep = if explicit.is_some() {
            Sep::Eq
        } else {
            Sep::None
        };
        let explicit = explicit.map(<[u8]>::to_vec);
        let mut result = Vec::new();
        for &(string, target) in &self.strings {
            let s = string.as_bytes();
            if arg[1] != b'-' && arg[1].is_ascii() && s == &arg[..2] {
                result.push(Match {
                    target,
                    string,
                    sep: Sep::Empty,
                    explicit: Some(arg[2..].to_vec()),
                });
            } else if s.starts_with(prefix) {
                result.push(Match {
                    target,
                    string,
                    sep,
                    explicit: explicit.clone(),
                });
            }
        }
        result
    }

    /// argparse `consume_optional` at `i`; returns the index after it.
    fn consume(
        &self,
        args: &[OsString],
        classes: &[Class],
        i: usize,
        state: &mut State,
    ) -> Result<usize, Stop> {
        let Class::Optional(matches) = &classes[i] else {
            unreachable!("consume is called only at an option");
        };
        if matches.len() > 1 {
            let names: Vec<&str> = matches.iter().map(|m| m.string).collect();
            return Err(Stop::Usage(format!(
                "ambiguous option: {} could match {}",
                lossy(&args[i]),
                names.join(", ")
            )));
        }
        let Some(first) = matches.first() else {
            state.extras.push(args[i].clone());
            return Ok(i + 1);
        };
        let mut current = first.clone();
        let mut queued: Vec<(Target, Option<OsString>)> = Vec::new();
        let stop;
        loop {
            let Some(explicit) = current.explicit.clone() else {
                if !self.takes_value(current.target) {
                    queued.push((current.target, None));
                    stop = i + 1;
                } else if matches!(classes.get(i + 1), Some(Class::Positional)) {
                    queued.push((current.target, Some(args[i + 1].clone())));
                    stop = i + 2;
                } else {
                    return Err(self.argument_error(current.target, "expected one argument"));
                }
                break;
            };
            if self.takes_value(current.target) {
                queued.push((current.target, Some(OsString::from_vec(explicit))));
                stop = i + 1;
                break;
            }
            let single_dash = current.string.as_bytes()[1] != b'-';
            if !single_dash || explicit.is_empty() || current.sep == Sep::Eq || explicit[0] == b'-'
            {
                let shown = repr(&String::from_utf8_lossy(&explicit));
                return Err(self.argument_error(
                    current.target,
                    &format!("ignored explicit argument {shown}"),
                ));
            }
            queued.push((current.target, None));
            // `-xyz` is `-x -y -z` when `-x` takes no value.
            let next = [b'-', explicit[0]];
            let Some((string, target)) = self.exact(&next) else {
                let mut rest = vec![b'-'];
                rest.extend_from_slice(&explicit);
                state.extras.push(OsString::from_vec(rest));
                stop = i + 1;
                break;
            };
            let tail = &explicit[1..];
            current = match tail.first() {
                None => Match {
                    target,
                    string,
                    sep: Sep::None,
                    explicit: None,
                },
                Some(b'=') => Match {
                    target,
                    string,
                    sep: Sep::Eq,
                    explicit: Some(tail[1..].to_vec()),
                },
                Some(_) => Match {
                    target,
                    string,
                    sep: Sep::Empty,
                    explicit: Some(tail.to_vec()),
                },
            };
        }
        for (target, value) in queued {
            self.take(target, value, state)?;
        }
        Ok(stop)
    }

    fn take(&self, target: Target, value: Option<OsString>, state: &mut State) -> Result<(), Stop> {
        let Target::Opt(index) = target else {
            return Err(Stop::Help(self.help()));
        };
        state.seen[index] = true;
        let option = &self.options[index];
        let converted = match (option.kind, value) {
            (Kind::Flag, _) => Value::Flag(true),
            (Kind::Text, Some(v)) => Value::Text(v),
            (Kind::Int(_), Some(v)) => {
                Value::Int(python_int(&v).ok_or_else(|| self.invalid(target, "int", &v))?)
            }
            (Kind::Float(_), Some(v)) => {
                Value::Float(python_float(&v).ok_or_else(|| self.invalid(target, "float", &v))?)
            }
            (Kind::Append, Some(v)) => {
                let mut list = match std::mem::replace(&mut state.values[index], Value::Absent) {
                    Value::List(list) => list,
                    _ => Vec::new(),
                };
                list.push(v);
                Value::List(list)
            }
            (_, None) => unreachable!("a value option is always queued with its value"),
        };
        state.values[index] = converted;
        Ok(())
    }

    fn invalid(&self, target: Target, kind: &str, value: &OsStr) -> Stop {
        let shown = repr(&value.to_string_lossy());
        self.argument_error(target, &format!("invalid {kind} value: {shown}"))
    }

    fn argument_error(&self, target: Target, message: &str) -> Stop {
        Stop::Usage(format!("argument {}: {}", self.name(target), message))
    }

    fn fresh_state(&self) -> State {
        let values = self
            .options
            .iter()
            .map(|o| match o.kind {
                Kind::Text => Value::Absent,
                Kind::Int(d) => Value::Int(Int::Exact(d)),
                Kind::Float(d) => Value::Float(d),
                Kind::Flag => Value::Flag(false),
                Kind::Append if o.required => Value::Absent,
                Kind::Append => Value::List(Vec::new()),
            })
            .collect();
        State {
            values,
            seen: vec![false; self.options.len()],
            extras: Vec::new(),
        }
    }

    fn missing(&self, state: &State) -> Result<(), Stop> {
        let missing: Vec<&str> = self
            .options
            .iter()
            .zip(&state.seen)
            .filter(|(o, seen)| o.required && !**seen)
            .map(|(o, _)| o.flag)
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(Stop::Usage(format!(
                "the following arguments are required: {}",
                missing.join(", ")
            )))
        }
    }

    fn usage(&self, tail: &str) -> String {
        let mut parts = vec!["[-h]".to_string()];
        for o in self.options {
            let shown = match o.kind {
                Kind::Flag => o.flag.to_string(),
                _ => format!("{} {}", o.flag, metavar(o.flag)),
            };
            parts.push(if o.required {
                shown
            } else {
                format!("[{shown}]")
            });
        }
        format!("usage: {} {}{}\n", self.prog, parts.join(" "), tail)
    }

    fn help(&self) -> String {
        let commands = if self.prog == "team" {
            choices_brace()
        } else {
            String::new()
        };
        let tail = if commands.is_empty() {
            String::new()
        } else {
            format!(" {commands} ...")
        };
        let mut out = self.usage(&tail);
        if let Some(description) = self.description {
            out.push_str(&format!("\n{description}\n"));
        }
        if !commands.is_empty() {
            out.push_str(&format!("\npositional arguments:\n  {commands}\n"));
        }
        out.push_str("\noptions:\n  -h, --help  show this help message and exit\n");
        for o in self.options {
            let shown = match o.kind {
                Kind::Flag => o.flag.to_string(),
                _ => format!("{} {}", o.flag, metavar(o.flag)),
            };
            match o.help {
                Some(help) => out.push_str(&format!("  {shown}  {help}\n")),
                None => out.push_str(&format!("  {shown}\n")),
            }
        }
        out
    }
}

struct State {
    values: Vec<Value>,
    seen: Vec<bool>,
    extras: Vec<OsString>,
}

fn parse_top(argv: &[OsString], rex_default: OsString) -> Result<Invocation, Stop> {
    let top = Table::new("team".to_string(), Some("Rex-native team rounds"), TOP);
    let classes = top.classify_all(argv);
    let mut state = top.fresh_state();
    let mut sub: Option<(&'static Command, Vec<Value>, Vec<OsString>)> = None;
    let mut i = 0;
    while i < argv.len() {
        match &classes[i] {
            Class::Optional(_) => i = top.consume(argv, &classes, i, &mut state)?,
            Class::Dash if i + 1 == argv.len() => {
                state.extras.push(argv[i].clone());
                i += 1;
            }
            Class::Dash | Class::Positional => {
                // The subcommand takes its name and every argument after it.
                let at = if matches!(classes[i], Class::Dash) {
                    i + 1
                } else {
                    i
                };
                let name = &argv[at];
                let Some(command) = COMMANDS
                    .iter()
                    .find(|c| c.name.as_bytes() == name.as_bytes())
                else {
                    let choices: Vec<String> =
                        COMMANDS.iter().map(|c| format!("'{}'", c.name)).collect();
                    return Err(Stop::Usage(format!(
                        "argument command: invalid choice: {} (choose from {})",
                        repr(&name.to_string_lossy()),
                        choices.join(", ")
                    )));
                };
                let (values, extras) = parse_sub(command, &argv[at + 1..])?;
                sub = Some((command, values, extras));
                i = argv.len();
            }
        }
    }
    let Some((command, values, sub_extras)) = sub else {
        return Err(Stop::Usage(
            "the following arguments are required: command".to_string(),
        ));
    };
    let mut extras = state.extras;
    extras.extend(sub_extras);
    if !extras.is_empty() {
        let shown: Vec<String> = extras.iter().map(|e| lossy(e)).collect();
        return Err(Stop::Usage(format!(
            "unrecognized arguments: {}",
            shown.join(" ")
        )));
    }
    let rex = match state.values.swap_remove(0) {
        Value::Text(rex) => rex,
        _ => rex_default,
    };
    Ok(Invocation {
        rex,
        command,
        values,
    })
}

fn parse_sub(
    command: &'static Command,
    args: &[OsString],
) -> Result<(Vec<Value>, Vec<OsString>), Stop> {
    let table = Table::new(format!("team {}", command.name), None, command.options);
    let classes = table.classify_all(args);
    let mut state = table.fresh_state();
    let mut i = 0;
    while i < args.len() {
        if matches!(classes[i], Class::Optional(_)) {
            i = table.consume(args, &classes, i, &mut state)?;
        } else {
            state.extras.push(args[i].clone());
            i += 1;
        }
    }
    table.missing(&state)?;
    Ok((state.values, state.extras))
}

fn choices_brace() -> String {
    let names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
    format!("{{{}}}", names.join(","))
}

/// argparse's default metavar: the destination, upper-cased.
fn metavar(flag: &str) -> String {
    flag.trim_start_matches('-')
        .replace('-', "_")
        .to_uppercase()
}

/// Python `str.partition('=')`: the text before the first `=`, and the text after it when present.
fn partition(arg: &[u8]) -> (&[u8], Option<&[u8]>) {
    match arg.iter().position(|&b| b == b'=') {
        Some(at) => (&arg[..at], Some(&arg[at + 1..])),
        None => (arg, None),
    }
}

/// argparse `^-\d+$|^-\d*\.\d+$`, where `\d` is any Unicode decimal digit;
/// Python's `$` also matches before a final newline.
fn negative_number(arg: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(arg) else {
        return false;
    };
    let body = text.strip_suffix('\n').unwrap_or(text);
    let Some(rest) = body.strip_prefix('-') else {
        return false;
    };
    let digits = |s: &str| s.chars().all(decimal_digit);
    match rest.split_once('.') {
        None => !rest.is_empty() && digits(rest),
        Some((whole, fraction)) => digits(whole) && !fraction.is_empty() && digits(fraction),
    }
}

/// A Unicode 15.1 decimal digit (Nd), Python's `\d` in a text pattern.
fn decimal_digit(c: char) -> bool {
    let code = u32::from(c);
    DIGIT_ZEROS.iter().any(|&z| (z..z + 10).contains(&code))
}

fn lossy(arg: &OsStr) -> String {
    arg.to_string_lossy().into_owned()
}

/// The zero of every run of ten Unicode 15.1 decimal digits (Nd), as
/// Python 3.13's `unicodedata.decimal` reports them.
const DIGIT_ZEROS: [u32; 68] = [
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0, 0x11650,
    0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50, 0x11D50, 0x11DA0, 0x11F50, 0x16A60, 0x16AC0,
    0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E950,
    0x1FBF0,
];

/// Non-ASCII characters Python 3.13's `str.isspace` accepts.
const WIDE_SPACES: [u32; 19] = [
    0x85, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008,
    0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000,
];

/// Python's default `sys.get_int_max_str_digits()`.
const INT_MAX_STR_DIGITS: usize = 4300;

/// CPython `_PyUnicode_TransformDecimalAndSpaceToASCII`: ASCII stays, other
/// whitespace becomes a space, other decimal digits their ASCII digit, and
/// any other character refuses the number.
fn to_ascii_number(text: &OsStr) -> Option<String> {
    let mut out = String::new();
    for c in text.to_str()?.chars() {
        let code = u32::from(c);
        if code < 0x7F {
            out.push(c);
        } else if WIDE_SPACES.contains(&code) {
            out.push(' ');
        } else {
            let zero = DIGIT_ZEROS
                .iter()
                .copied()
                .find(|&z| (z..z + 10).contains(&code))?;
            out.push(char::from(b'0' + u8::try_from(code - zero).ok()?));
        }
    }
    Some(out)
}

/// The text without the leading and trailing ASCII whitespace C's `isspace` names.
fn trim_c_space(text: &str) -> &str {
    text.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'))
}

/// Underscores sit only between two ASCII digits (PEP 515); the text without them.
fn without_digit_underscores(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'_' {
            let before = i > 0 && bytes[i - 1].is_ascii_digit();
            let after = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !(before && after) {
                return None;
            }
        }
    }
    Some(text.replace('_', ""))
}

/// Python 3.13 `int(text)`; see [`Int`] for values beyond `i64`.
pub fn python_int(text: &OsStr) -> Option<Int> {
    let ascii = to_ascii_number(text)?;
    let text = trim_c_space(&ascii);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if !digits.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let digits = without_digit_underscores(digits)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() > INT_MAX_STR_DIGITS {
        return None;
    }
    let mut value: i64 = 0;
    for b in digits.bytes() {
        let digit = i64::from(b - b'0');
        let next = value.checked_mul(10).and_then(|v| {
            if negative {
                v.checked_sub(digit)
            } else {
                v.checked_add(digit)
            }
        });
        value = match next {
            Some(v) => v,
            None => return Some(Int::Beyond { negative }),
        };
    }
    Some(Int::Exact(value))
}

/// Python 3.13 `float(text)`: the same digits and whitespace as [`python_int`],
/// PEP 515 underscores, and `inf`, `infinity` and `nan` in any case.
pub fn python_float(text: &OsStr) -> Option<f64> {
    let ascii = to_ascii_number(text)?;
    let text = trim_c_space(&ascii);
    if text.is_empty() {
        return None;
    }
    without_digit_underscores(text)?.parse::<f64>().ok()
}

/// Python `repr(text)` for a string; see the module notes for its limits.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if c == quote => {
                out.push('\\');
                out.push(c);
            }
            _ if invisible(c) => {
                let code = u32::from(c);
                if code < 0x100 {
                    out.push_str(&format!("\\x{code:02x}"));
                } else if code < 0x10000 {
                    out.push_str(&format!("\\u{code:04x}"));
                } else {
                    out.push_str(&format!("\\U{code:08x}"));
                }
            }
            _ => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Characters Python's `str.isprintable` rejects, restricted to control,
/// separator and common format characters.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{a0}' | '\u{ad}' | '\u{1680}' | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}'
            | '\u{205f}'..='\u{2064}' | '\u{3000}' | '\u{feff}')
}

/// `team.py` NAME: `[a-z][a-z0-9-]{0,30}`, the whole text.
pub fn valid_name(value: &OsStr) -> bool {
    let bytes = value.as_bytes();
    (1..=31).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether `up` may create a new task named `value`: a NAME outside the lead-marker lock namespace.
pub fn valid_new_task(value: &OsStr) -> bool {
    valid_name(value)
        && !value
            .as_bytes()
            .starts_with(crate::schema::LEAD_LOCK_PREFIX.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn usage(list: &[&str]) -> String {
        match parse(&args(list), OsString::from("rex")) {
            Parsed::Usage(message) => message,
            other => panic!("{list:?} parsed as {other:?}"),
        }
    }

    fn run(list: &[&str]) -> Invocation {
        match parse(&args(list), OsString::from("rex")) {
            Parsed::Run(invocation) => invocation,
            other => panic!("{list:?} parsed as {other:?}"),
        }
    }

    #[test]
    fn long_options_abbreviate_to_an_unambiguous_prefix() {
        let inv = run(&[
            "spawn",
            "--ta",
            "t1",
            "--rol=dev",
            "--ag",
            "claude",
            "--read",
            "--tim",
            "5",
        ]);
        assert_eq!(inv.text("--task"), Some(OsStr::new("t1")));
        assert_eq!(inv.text("--role"), Some(OsStr::new("dev")));
        assert_eq!(inv.value("--read-only"), Some(&Value::Flag(true)));
        assert_eq!(inv.value("--timeout"), Some(&Value::Int(Int::Exact(5))));
        assert_eq!(
            usage(&["spawn", "--task", "t1", "--r", "x"]),
            "ambiguous option: --r could match --role, --ref, --read-only"
        );
    }

    #[test]
    fn defaults_hold_when_an_option_is_absent() {
        let inv = run(&[
            "spawn", "--task", "t1", "--role", "dev", "--agent", "claude",
        ]);
        assert_eq!(inv.value("--timeout"), Some(&Value::Int(Int::Exact(90))));
        assert_eq!(inv.value("--safe"), Some(&Value::Flag(false)));
        assert_eq!(inv.value("--model"), Some(&Value::Absent));
        assert_eq!(
            run(&["wait", "--task", "t", "--role", "r"]).value("--timeout"),
            Some(&Value::Int(Int::Exact(300)))
        );
        assert_eq!(
            run(&["standup", "--task", "t"]).value("--timeout"),
            Some(&Value::Float(120.0))
        );
        assert_eq!(
            run(&["board"]).value("--width"),
            Some(&Value::Int(Int::Exact(80)))
        );
        assert_eq!(
            run(&["suggest", "--task", "t", "--role", "r"]).value("--avoid"),
            Some(&Value::List(vec![]))
        );
    }

    #[test]
    fn repeated_options_keep_the_last_and_append_options_keep_all() {
        let inv = run(&[
            "check",
            "--task",
            "a",
            "--task",
            "b",
            "--role",
            "r",
            "--candidate",
            "c",
            "--run",
            "x",
            "--run",
            "y",
        ]);
        assert_eq!(inv.text("--task"), Some(OsStr::new("b")));
        assert_eq!(inv.value("--run"), Some(&Value::List(args(&["x", "y"]))));
    }

    #[test]
    fn rex_is_a_top_level_option_with_an_environment_default() {
        assert_eq!(
            run(&["--rex", "/x/rex", "status", "--task", "t"]).rex,
            OsString::from("/x/rex")
        );
        assert_eq!(
            run(&["--re=/y", "status", "--task", "t"]).rex,
            OsString::from("/y")
        );
        assert_eq!(run(&["status", "--task", "t"]).rex, OsString::from("rex"));
        assert_eq!(
            usage(&["status", "--task", "t", "--rex", "x"]),
            "unrecognized arguments: --rex x"
        );
    }

    #[test]
    fn values_that_look_like_options_need_the_equals_form() {
        assert_eq!(
            usage(&["stow", "--task", "t", "--note", "-x"]),
            "argument --note: expected one argument"
        );
        assert_eq!(
            run(&["stow", "--task", "t", "--note=-x"]).text("--note"),
            Some(OsStr::new("-x"))
        );
        assert_eq!(
            run(&["stow", "--task", "t", "--note", "-x y"]).text("--note"),
            Some(OsStr::new("-x y"))
        );
        assert_eq!(
            run(&["wait", "--task", "t", "--role", "r", "--timeout", "-5"]).value("--timeout"),
            Some(&Value::Int(Int::Exact(-5)))
        );
        assert_eq!(
            usage(&["status", "--task"]),
            "argument --task: expected one argument"
        );
        assert_eq!(
            usage(&["status", "--task", "--", "t"]),
            "argument --task: expected one argument"
        );
    }

    #[test]
    fn a_double_dash_makes_the_rest_positional() {
        assert_eq!(run(&["--", "status", "--task", "t"]).command.name, "status");
        assert_eq!(
            usage(&["status", "--task", "t", "--", "x"]),
            "unrecognized arguments: -- x"
        );
        assert_eq!(
            usage(&["--"]),
            "the following arguments are required: command"
        );
    }

    #[test]
    fn flags_refuse_an_explicit_value() {
        assert_eq!(
            usage(&["assign", "--task", "t", "--fix=1"]),
            "argument --fix: ignored explicit argument '1'"
        );
        assert_eq!(
            usage(&["status", "-h=x"]),
            "argument -h/--help: ignored explicit argument 'x'"
        );
        assert_eq!(
            usage(&["status", "-h-x"]),
            "argument -h/--help: ignored explicit argument '-x'"
        );
    }

    #[test]
    fn help_answers_before_later_arguments_and_after_earlier_errors() {
        assert!(
            matches!(parse(&args(&["spawn", "--help", "--bogus"]), OsString::new()), Parsed::Help(t) if t.starts_with("usage: team spawn [-h] --task TASK"))
        );
        assert!(
            matches!(parse(&args(&["-h"]), OsString::new()), Parsed::Help(t) if t.starts_with("usage: team [-h] [--rex REX] {up,spawn,"))
        );
        assert!(matches!(
            parse(&args(&["status", "--he"]), OsString::new()),
            Parsed::Help(_)
        ));
        assert!(matches!(
            parse(&args(&["status", "-hx"]), OsString::new()),
            Parsed::Help(_)
        ));
        assert_eq!(
            usage(&["wait", "--timeout", "x", "--help"]),
            "argument --timeout: invalid int value: 'x'"
        );
    }

    #[test]
    fn numbers_parse_as_python_int_and_float_do() {
        for (text, value) in [
            (" 7 ", 7),
            ("+7", 7),
            ("-0", 0),
            ("1_000", 1000),
            ("007", 7),
            ("\u{663}", 3),
            ("\u{661}_\u{660}", 10),
            ("\u{a0}-\u{ff13}\u{3000}", -3),
            ("\u{b}7", 7),
        ] {
            assert_eq!(
                python_int(OsStr::new(text)),
                Some(Int::Exact(value)),
                "{text}"
            );
        }
        assert_eq!(
            python_int(OsStr::new("99999999999999999999")),
            Some(Int::Beyond { negative: false })
        );
        assert_eq!(
            python_int(OsStr::new("-99999999999999999999")),
            Some(Int::Beyond { negative: true })
        );
        assert_eq!(
            python_int(OsStr::new(&"0".repeat(4300))),
            Some(Int::Exact(0))
        );
        assert_eq!(python_int(OsStr::new(&"0".repeat(4301))), None);
        for text in [
            "", "1.0", "1__0", "_1", "1_", "0x1", "1e3", "\u{1c}1", "\u{7f}1", "+ 1", "1 _0",
            "\u{2003}",
        ] {
            assert_eq!(python_int(OsStr::new(text)), None, "{text}");
        }
        for (text, value) in [
            (" 2.5", 2.5),
            ("1_0.5", 10.5),
            ("1e3", 1000.0),
            ("-INF", f64::NEG_INFINITY),
            (".5", 0.5),
            ("\u{661}.\u{665}", 1.5),
            ("\u{663}e\u{663}", 3000.0),
            ("1_0e1_0", 1e11),
            ("1e500", f64::INFINITY),
            ("\u{2003}1", 1.0),
        ] {
            assert_eq!(python_float(OsStr::new(text)), Some(value), "{text}");
        }
        assert!(python_float(OsStr::new("nan")).is_some_and(f64::is_nan));
        for text in ["", "1_.0", "x", "1e", "0x10", "1e_1", "inf_", "\u{1c}1.5"] {
            assert_eq!(python_float(OsStr::new(text)), None, "{text}");
        }
        assert_eq!(
            usage(&["standup", "--task", "t", "--timeout", "soon"]),
            "argument --timeout: invalid float value: 'soon'"
        );
    }

    #[test]
    fn unknown_commands_and_arguments_are_named() {
        assert_eq!(
            usage(&["bogus"]),
            "argument command: invalid choice: 'bogus' (choose from 'up', 'spawn', 'assign', 'wait', 'candidate', 'check', 'verdict', 'diagnose', 'attention', 'resolve', 'stow', 'resume', 'standup', 'retro', 'retros', 'ledger', 'evidence', 'package', 'authority', 'suggest', 'status', 'down', 'board')"
        );
        assert_eq!(usage(&[]), "the following arguments are required: command");
        assert_eq!(
            usage(&["--bogus", "status", "--task", "t", "x"]),
            "unrecognized arguments: --bogus x"
        );
        assert_eq!(
            usage(&["status"]),
            "the following arguments are required: --task"
        );
    }

    #[test]
    fn repr_quotes_as_python_does() {
        assert_eq!(repr("it's"), "\"it's\"");
        assert_eq!(repr("a'\"b"), "'a\\'\"b'");
        assert_eq!(repr("t\u{1}\u{a0}\u{2028}é"), "'t\\x01\\xa0\\u2028é'");
    }

    #[test]
    fn names_are_lowercase_and_at_most_31_characters() {
        for good in ["t1", "a", "rust-core", "a234567890123456789012345678901"] {
            assert!(valid_name(OsStr::new(good)), "{good}");
        }
        for bad in [
            "",
            "Up",
            "../x",
            "a/b",
            "1a",
            "-a",
            "a2345678901234567890123456789012",
            "t1\n",
        ] {
            assert!(!valid_name(OsStr::new(bad)), "{bad}");
        }
    }
}
