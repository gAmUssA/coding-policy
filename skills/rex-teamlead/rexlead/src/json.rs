//! JSON as Python's `json` module reads and writes it: the task records and
//! every command's output stay byte-compatible with `rexlead/team.py`.
//!
//! Reading follows `json.loads` with the C scanner of Python 3.13: object
//! keys keep their first position and take their last value, integers keep
//! every digit, `NaN`/`Infinity`/`-Infinity` are accepted, a `\uXXXX` lone
//! surrogate survives as a string code unit, and a failure carries Python's
//! message and character position. [`Options::strict`] is `board.py`'s
//! reading, which the task-record readers also use: a duplicate key or a
//! non-standard number is refused.
//!
//! Writing follows `json.dumps` with its defaults (`", "` and `": "`) and
//! with `indent=2` (`","` and `": "`): ASCII only, and floats as Python's
//! `repr` writes them.

use crate::pytext;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher};

/// Python 3.13's C recursion budget as `json.loads` meets it at the depth
/// `team.py` calls it: the deepest nesting that still parses.
pub const MAX_DEPTH: usize = 9998;
/// The stack a thread handling values up to [`MAX_DEPTH`] needs: writing,
/// cloning and dropping a value recurse once per level.
pub const STACK_BYTES: usize = 256 << 20;
/// `sys.get_int_max_str_digits()`: a longer integer literal is a ValueError.
pub const MAX_INT_DIGITS: usize = 4300;

/// A JSON value as Python holds it after `json.loads`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(Int),
    Float(f64),
    Str(Text),
    Array(Vec<Value>),
    Object(Object),
}

/// A JSON integer of any size, in canonical decimal form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Int {
    negative: bool,
    digits: String,
}

impl Int {
    pub fn from_i64(n: i64) -> Int {
        Int {
            negative: n < 0,
            digits: n.unsigned_abs().to_string(),
        }
    }

    /// The value when it fits an `i64`.
    pub fn as_i64(&self) -> Option<i64> {
        let magnitude: i128 = self.digits.parse().ok()?;
        i64::try_from(if self.negative { -magnitude } else { magnitude }).ok()
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// Orders two integers by value.
    pub fn cmp_value(&self, other: &Int) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let magnitude = || {
            self.digits
                .len()
                .cmp(&other.digits.len())
                .then_with(|| self.digits.cmp(&other.digits))
        };
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => magnitude(),
            (true, true) => magnitude().reverse(),
        }
    }

    /// `self > n`, for any size.
    pub fn gt(&self, n: i64) -> bool {
        self.cmp_value(&Int::from_i64(n)) == std::cmp::Ordering::Greater
    }

    /// `lo <= self <= hi`.
    pub fn within(&self, lo: i64, hi: i64) -> bool {
        self.as_i64().is_some_and(|v| (lo..=hi).contains(&v))
    }

    fn parse(literal: &str) -> Int {
        let (negative, digits) = match literal.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, literal),
        };
        Int {
            negative: negative && digits != "0",
            digits: digits.to_string(),
        }
    }
}

impl std::fmt::Display for Int {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        f.write_str(&self.digits)
    }
}

/// A Python `str`: Unicode text, or UTF-16 code units when it holds a lone
/// surrogate, which Python keeps and Rust's `String` cannot.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Text {
    Utf8(String),
    /// Always holds at least one lone surrogate.
    Wide(Vec<u16>),
}

impl Text {
    /// The text when it holds no lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Text::Utf8(s) => Some(s),
            Text::Wide(_) => None,
        }
    }

    /// Text from UTF-16 code units, kept as units only for a lone surrogate.
    pub fn from_units(units: Vec<u16>) -> Text {
        match String::from_utf16(&units) {
            Ok(s) => Text::Utf8(s),
            Err(_) => Text::Wide(units),
        }
    }

    /// Python's code points: a lone surrogate is one of its own.
    pub fn code_points(&self) -> Vec<u32> {
        match self {
            Text::Utf8(s) => s.chars().map(u32::from).collect(),
            Text::Wide(units) => char::decode_utf16(units.iter().copied())
                .map(|r| r.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from))
                .collect(),
        }
    }

    /// Python `len(text)`.
    pub fn len(&self) -> usize {
        match self {
            Text::Utf8(s) => s.chars().count(),
            Text::Wide(_) => self.code_points().len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Text::Utf8(s) => s.is_empty(),
            Text::Wide(_) => false,
        }
    }

    /// The text with each lone surrogate as U+FFFD, for display only.
    pub fn to_lossy(&self) -> String {
        match self {
            Text::Utf8(s) => s.clone(),
            Text::Wide(units) => String::from_utf16_lossy(units),
        }
    }

    /// Bytes decoded as Python decodes a file name: UTF-8 with
    /// `surrogateescape`, an undecodable byte `b` becoming U+DC00+`b`.
    pub fn from_os_bytes(bytes: &[u8]) -> Text {
        match std::str::from_utf8(bytes) {
            Ok(s) => Text::Utf8(s.to_string()),
            Err(_) => {
                let mut units = Vec::with_capacity(bytes.len());
                let mut rest = bytes;
                while !rest.is_empty() {
                    match std::str::from_utf8(rest) {
                        Ok(s) => {
                            units.extend(s.encode_utf16());
                            break;
                        }
                        Err(err) => {
                            let (good, bad) = rest.split_at(err.valid_up_to());
                            let good = std::str::from_utf8(good).unwrap_or_default();
                            units.extend(good.encode_utf16());
                            let skip = err.error_len().unwrap_or(bad.len());
                            units.extend(bad[..skip].iter().map(|&b| 0xDC00 | u16::from(b)));
                            rest = &bad[skip..];
                        }
                    }
                }
                Text::from_units(units)
            }
        }
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text::Utf8(s.to_string())
    }
}

impl From<String> for Text {
    fn from(s: String) -> Text {
        Text::Utf8(s)
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == Some(other)
    }
}

/// A JSON object: insertion-ordered, each key once. Past a few keys a hash
/// index keeps lookups constant-time, as Python's dict does, so a large
/// object parses in linear time.
#[derive(Clone, Debug, Default)]
pub struct Object {
    entries: Vec<(Text, Value)>,
    index: HashMap<u64, Vec<usize>>,
}

/// The size from which an object keeps its hash index.
const INDEXED: usize = 16;

fn hash_units(units: impl Iterator<Item = u16>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for unit in units {
        hasher.write_u16(unit);
    }
    hasher.finish()
}

fn text_hash(text: &Text) -> u64 {
    match text {
        Text::Utf8(s) => hash_units(s.encode_utf16()),
        Text::Wide(units) => hash_units(units.iter().copied()),
    }
}

impl PartialEq for Object {
    fn eq(&self, other: &Object) -> bool {
        self.entries == other.entries
    }
}

impl Object {
    pub fn new() -> Object {
        Object::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        if self.entries.len() < INDEXED {
            return self.entries.iter().position(|(k, _)| k == key);
        }
        let slots = self.index.get(&hash_units(key.encode_utf16()))?;
        slots.iter().copied().find(|&i| self.entries[i].0 == *key)
    }

    fn position_text(&self, key: &Text) -> Option<usize> {
        if self.entries.len() < INDEXED {
            return self.entries.iter().position(|(k, _)| k == key);
        }
        let slots = self.index.get(&text_hash(key))?;
        slots.iter().copied().find(|&i| self.entries[i].0 == *key)
    }

    fn reindex(&mut self) {
        self.index.clear();
        if self.entries.len() >= INDEXED {
            for (i, (k, _)) in self.entries.iter().enumerate() {
                self.index.entry(text_hash(k)).or_default().push(i);
            }
        }
    }

    fn push(&mut self, key: Text, value: Value) -> usize {
        let at = self.entries.len();
        let hash = (at + 1 >= INDEXED).then(|| text_hash(&key));
        self.entries.push((key, value));
        if at + 1 == INDEXED {
            self.reindex();
        } else if let Some(hash) = hash {
            self.index.entry(hash).or_default().push(at);
        }
        at
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.position(key).map(|i| &self.entries[i].1)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.position(key).map(|i| &mut self.entries[i].1)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    /// Whether `key`, a key that may hold a lone surrogate, is present.
    pub fn contains_text(&self, key: &Text) -> bool {
        self.position_text(key).is_some()
    }

    /// Python `d[key] = value`: an existing key keeps its position.
    pub fn insert(&mut self, key: impl Into<Text>, value: Value) {
        let key = key.into();
        match self.position_text(&key) {
            Some(i) => self.entries[i].1 = value,
            None => {
                self.push(key, value);
            }
        }
    }

    /// Python `d.setdefault(key, value)`.
    pub fn setdefault(&mut self, key: &str, value: Value) -> &mut Value {
        let index = match self.position(key) {
            Some(index) => index,
            None => self.push(Text::from(key), value),
        };
        &mut self.entries[index].1
    }

    /// Python `del d[key]`; the other keys keep their order.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self.position(key)?;
        let (_, value) = self.entries.remove(index);
        self.reindex();
        Some(value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Text, &Value)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Text, &mut Value)> {
        self.entries.iter_mut().map(|(k, v)| (&*k, v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &Text> {
        self.entries.iter().map(|(k, _)| k)
    }

    /// Python `set(d) == set(keys)`.
    pub fn has_exactly(&self, keys: &[&str]) -> bool {
        self.entries.len() == keys.len() && keys.iter().all(|k| self.contains_key(k))
    }

    /// Builds an object from pairs, in order; a repeated key keeps its first position.
    pub fn from_pairs<K: Into<Text>>(pairs: impl IntoIterator<Item = (K, Value)>) -> Object {
        let mut object = Object::new();
        for (k, v) in pairs {
            object.insert(k, v);
        }
        object
    }
}

impl Value {
    pub fn str(text: impl Into<Text>) -> Value {
        Value::Str(text.into())
    }

    pub fn int(n: i64) -> Value {
        Value::Int(Int::from_i64(n))
    }

    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// The string, including one holding a lone surrogate.
    pub fn as_text(&self) -> Option<&Text> {
        match self {
            Value::Str(t) => Some(t),
            _ => None,
        }
    }

    /// The string when it holds no lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        self.as_text().and_then(Text::as_str)
    }

    /// Python `type(v) is int`: a boolean is not one.
    pub fn as_int(&self) -> Option<&Int> {
        match self {
            Value::Int(i) => Some(i),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Python truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(i) => i.digits != "0",
            Value::Float(f) => *f != 0.0,
            Value::Str(t) => !t.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }

    /// The depth of the deepest nesting: a scalar is 0.
    pub fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut stack: Vec<(&Value, usize)> = vec![(self, 0)];
        while let Some((value, depth)) = stack.pop() {
            deepest = deepest.max(depth);
            match value {
                Value::Array(items) => stack.extend(items.iter().map(|v| (v, depth + 1))),
                Value::Object(o) => stack.extend(o.iter().map(|(_, v)| (v, depth + 1))),
                _ => {}
            }
            if matches!(value, Value::Array(_) | Value::Object(_)) {
                deepest = deepest.max(depth + 1);
            }
        }
        deepest
    }
}

/// How strictly to read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// `board.py` `parse_json(strict_keys=True)`: duplicate keys and
    /// `NaN`/`Infinity` are refused.
    pub strict: bool,
}

/// Why a text is not JSON, as Python reports it.
#[derive(Clone, Debug, PartialEq)]
pub enum ParseError {
    /// `json.JSONDecodeError`: Python's message and character position.
    Decode {
        msg: &'static str,
        pos: usize,
        line: usize,
        column: usize,
    },
    /// A ValueError: an integer literal past `sys.get_int_max_str_digits()`.
    IntTooLong { digits: usize },
    /// A RecursionError: nesting past [`MAX_DEPTH`].
    Depth { object: bool },
    /// A ValueError from `board.py`'s `_no_duplicates`; the key's `repr`.
    Duplicate(String),
    /// A ValueError from `board.py`'s `_no_constant`.
    Constant(&'static str),
}

impl ParseError {
    /// Python's exception class name.
    pub fn class(&self) -> &'static str {
        match self {
            ParseError::Decode { .. } => "JSONDecodeError",
            ParseError::Depth { .. } => "RecursionError",
            _ => "ValueError",
        }
    }

    /// Python's `str(exc)`.
    pub fn message(&self) -> String {
        match self {
            ParseError::Decode {
                msg,
                pos,
                line,
                column,
            } => format!("{msg}: line {line} column {column} (char {pos})"),
            ParseError::IntTooLong { digits } => format!(
                "Exceeds the limit ({MAX_INT_DIGITS} digits) for integer string conversion: value has {digits} digits; use sys.set_int_max_str_digits() to increase the limit"
            ),
            ParseError::Depth { object } => format!(
                "maximum recursion depth exceeded while decoding a JSON {} from a unicode string",
                if *object { "object" } else { "array" }
            ),
            ParseError::Duplicate(key) => format!("duplicate key {key}"),
            ParseError::Constant(name) => format!("non-standard number {name}"),
        }
    }

    /// Whether Python raises a ValueError subclass (JSONDecodeError
    /// included), the class `except ValueError` catches.
    pub fn is_value_error(&self) -> bool {
        !matches!(self, ParseError::Depth { .. })
    }
}

/// Python `json.loads(text)` (`Options::default()`) or `board.py`'s strict reading.
pub fn loads(text: &str, options: Options) -> Result<Value, ParseError> {
    Parser {
        text,
        bytes: text.as_bytes(),
        options,
    }
    .document()
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    options: Options,
}

enum Frame {
    Array(Vec<Value>),
    /// The pairs so far and the key whose value is being read.
    Object(Vec<(Text, Value)>, Text),
}

impl Parser<'_> {
    fn error(&self, msg: &'static str, byte: usize) -> ParseError {
        let prefix = &self.text[..byte.min(self.text.len())];
        let pos = prefix.chars().count();
        let line = prefix.matches('\n').count() + 1;
        let column = match prefix.rfind('\n') {
            Some(newline) => pos - prefix[..newline].chars().count(),
            None => pos + 1,
        };
        ParseError::Decode {
            msg,
            pos,
            line,
            column,
        }
    }

    fn skip_ws(&self, mut at: usize) -> usize {
        while at < self.bytes.len() && matches!(self.bytes[at], b' ' | b'\t' | b'\n' | b'\r') {
            at += 1;
        }
        at
    }

    fn document(&self) -> Result<Value, ParseError> {
        if self.text.starts_with('\u{feff}') {
            return Err(self.error("Unexpected UTF-8 BOM (decode using utf-8-sig)", 0));
        }
        let start = self.skip_ws(0);
        let (value, end) = self.value(start)?;
        let end = self.skip_ws(end);
        if end != self.bytes.len() {
            return Err(self.error("Extra data", end));
        }
        Ok(value)
    }

    /// One value starting at `at`, iteratively: nesting never grows the stack.
    fn value(&self, mut at: usize) -> Result<(Value, usize), ParseError> {
        let mut stack: Vec<Frame> = Vec::new();
        loop {
            // Read one value, or open a container.
            let mut done = match self.bytes.get(at) {
                Some(b'{') => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(ParseError::Depth { object: true });
                    }
                    let mut next = at + 1;
                    if self.bytes.get(next) != Some(&b'"') {
                        next = self.skip_ws(next);
                        match self.bytes.get(next) {
                            Some(b'}') => Some((Value::Object(Object::new()), next + 1)),
                            Some(b'"') => None,
                            _ => {
                                return Err(self.error(
                                    "Expecting property name enclosed in double quotes",
                                    next,
                                ));
                            }
                        }
                    } else {
                        None
                    }
                    .map_or_else(
                        || -> Result<_, ParseError> {
                            let (key, after) = self.key_and_colon(next)?;
                            stack.push(Frame::Object(Vec::new(), key));
                            at = after;
                            Ok(None)
                        },
                        |v| Ok(Some(v)),
                    )?
                }
                Some(b'[') => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(ParseError::Depth { object: false });
                    }
                    let next = self.skip_ws(at + 1);
                    if self.bytes.get(next) == Some(&b']') {
                        Some((Value::Array(Vec::new()), next + 1))
                    } else {
                        stack.push(Frame::Array(Vec::new()));
                        at = next;
                        None
                    }
                }
                _ => Some(self.scalar(at)?),
            };
            // Close every container the value completes.
            while let Some((value, end)) = done.take() {
                let Some(frame) = stack.pop() else {
                    return Ok((value, end));
                };
                match frame {
                    Frame::Array(mut items) => {
                        items.push(value);
                        let next = self.skip_ws(end);
                        match self.bytes.get(next) {
                            Some(b']') => done = Some((Value::Array(items), next + 1)),
                            Some(b',') => {
                                let after = self.skip_ws(next + 1);
                                if self.bytes.get(after) == Some(&b']') {
                                    return Err(self.error(
                                        "Illegal trailing comma before end of array",
                                        next,
                                    ));
                                }
                                stack.push(Frame::Array(items));
                                at = after;
                            }
                            _ => return Err(self.error("Expecting ',' delimiter", next)),
                        }
                    }
                    Frame::Object(mut pairs, key) => {
                        pairs.push((key, value));
                        let next = self.skip_ws(end);
                        match self.bytes.get(next) {
                            Some(b'}') => done = Some((self.close_object(pairs)?, next + 1)),
                            Some(b',') => {
                                let after = self.skip_ws(next + 1);
                                match self.bytes.get(after) {
                                    Some(b'"') => {
                                        let (key, after) = self.key_and_colon(after)?;
                                        stack.push(Frame::Object(pairs, key));
                                        at = after;
                                    }
                                    Some(b'}') => {
                                        return Err(self.error(
                                            "Illegal trailing comma before end of object",
                                            next,
                                        ));
                                    }
                                    _ => {
                                        return Err(self.error(
                                            "Expecting property name enclosed in double quotes",
                                            after,
                                        ));
                                    }
                                }
                            }
                            _ => return Err(self.error("Expecting ',' delimiter", next)),
                        }
                    }
                }
            }
        }
    }

    /// The key whose opening quote is at `at`, then its colon: the value's start.
    fn key_and_colon(&self, at: usize) -> Result<(Text, usize), ParseError> {
        let (key, mut end) = self.string(at + 1)?;
        if self.bytes.get(end) != Some(&b':') {
            end = self.skip_ws(end);
            if self.bytes.get(end) != Some(&b':') {
                return Err(self.error("Expecting ':' delimiter", end));
            }
        }
        Ok((key, self.skip_ws(end + 1)))
    }

    fn close_object(&self, pairs: Vec<(Text, Value)>) -> Result<Value, ParseError> {
        let mut object = Object::new();
        for (key, value) in pairs {
            if self.options.strict && object.contains_text(&key) {
                return Err(ParseError::Duplicate(pytext::repr_text(&key)));
            }
            object.insert(key, value);
        }
        Ok(Value::Object(object))
    }

    fn scalar(&self, at: usize) -> Result<(Value, usize), ParseError> {
        let rest = &self.bytes[at.min(self.bytes.len())..];
        let literal = |word: &[u8]| rest.starts_with(word);
        match rest.first() {
            Some(b'"') => {
                let (text, end) = self.string(at + 1)?;
                return Ok((Value::Str(text), end));
            }
            Some(b'n') if literal(b"null") => return Ok((Value::Null, at + 4)),
            Some(b't') if literal(b"true") => return Ok((Value::Bool(true), at + 4)),
            Some(b'f') if literal(b"false") => return Ok((Value::Bool(false), at + 5)),
            _ => {}
        }
        if let Some(found) = self.number(at)? {
            return Ok(found);
        }
        let constant = match rest.first() {
            Some(b'N') if literal(b"NaN") => Some(("NaN", f64::NAN, 3)),
            Some(b'I') if literal(b"Infinity") => Some(("Infinity", f64::INFINITY, 8)),
            Some(b'-') if literal(b"-Infinity") => Some(("-Infinity", f64::NEG_INFINITY, 9)),
            _ => None,
        };
        match constant {
            Some((name, _, _)) if self.options.strict => Err(ParseError::Constant(name)),
            Some((_, value, len)) => Ok((Value::Float(value), at + len)),
            None => Err(self.error("Expecting value", at)),
        }
    }

    /// `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?` at `at`, or None.
    fn number(&self, at: usize) -> Result<Option<(Value, usize)>, ParseError> {
        let b = self.bytes;
        let digits = |mut i: usize| {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            i
        };
        let mut i = at;
        if b.get(i) == Some(&b'-') {
            i += 1;
        }
        match b.get(i) {
            Some(b'0') => i += 1,
            Some(b'1'..=b'9') => i = digits(i + 1),
            _ => return Ok(None),
        }
        let int_end = i;
        let mut float = false;
        if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i = digits(i + 1);
            float = true;
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(b.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if b.get(j).is_some_and(u8::is_ascii_digit) {
                i = digits(j);
                float = true;
            }
        }
        let literal = &self.text[at..i];
        if float {
            let value: f64 = literal.parse().unwrap_or(f64::NAN);
            return Ok(Some((Value::Float(value), i)));
        }
        let count = int_end - at - usize::from(literal.starts_with('-'));
        if count > MAX_INT_DIGITS {
            return Err(ParseError::IntTooLong { digits: count });
        }
        Ok(Some((Value::Int(Int::parse(literal)), i)))
    }

    /// The string whose content starts at `at` (after its quote), and the index after its closing quote.
    fn string(&self, at: usize) -> Result<(Text, usize), ParseError> {
        let begin = at - 1;
        let b = self.bytes;
        let mut out = String::new();
        let mut wide: Option<Vec<u16>> = None;
        let push_str = |out: &mut String, wide: &mut Option<Vec<u16>>, s: &str| match wide {
            Some(units) => units.extend(s.encode_utf16()),
            None => out.push_str(s),
        };
        let mut i = at;
        loop {
            let start = i;
            while i < b.len() && b[i] != b'"' && b[i] != b'\\' && b[i] >= 0x20 {
                i += 1;
            }
            push_str(&mut out, &mut wide, &self.text[start..i]);
            match b.get(i) {
                None => return Err(self.error("Unterminated string starting at", begin)),
                Some(b'"') => break,
                Some(b'\\') => {}
                Some(_) => return Err(self.error("Invalid control character at", i)),
            }
            let escape = i;
            i += 1;
            let unit = match b.get(i) {
                None => return Err(self.error("Unterminated string starting at", begin)),
                Some(b'"') => Some('"'),
                Some(b'\\') => Some('\\'),
                Some(b'/') => Some('/'),
                Some(b'b') => Some('\u{8}'),
                Some(b'f') => Some('\u{c}'),
                Some(b'n') => Some('\n'),
                Some(b'r') => Some('\r'),
                Some(b't') => Some('\t'),
                Some(b'u') => None,
                Some(_) => return Err(self.error("Invalid \\escape", escape)),
            };
            if let Some(c) = unit {
                let mut buf = [0u8; 4];
                push_str(&mut out, &mut wide, c.encode_utf8(&mut buf));
                i += 1;
                continue;
            }
            let first = self.hex4(i)?;
            i += 5;
            let mut code = u32::from(first);
            if (0xD800..=0xDBFF).contains(&first)
                && b.get(i) == Some(&b'\\')
                && b.get(i + 1) == Some(&b'u')
            {
                let second = self.hex4(i + 1)?;
                if (0xDC00..=0xDFFF).contains(&second) {
                    code = 0x10000 + (((code - 0xD800) << 10) | (u32::from(second) - 0xDC00));
                    i += 6;
                }
            }
            match char::from_u32(code) {
                Some(c) => {
                    let mut buf = [0u8; 4];
                    push_str(&mut out, &mut wide, c.encode_utf8(&mut buf));
                }
                None => {
                    // A lone surrogate: from here on the string is code units.
                    let units = wide.get_or_insert_with(|| out.encode_utf16().collect());
                    units.push(first);
                }
            }
        }
        let text = match wide {
            Some(units) => Text::from_units(units),
            None => Text::Utf8(out),
        };
        Ok((text, i + 1))
    }

    /// The four hex digits after the `u` at `at`.
    fn hex4(&self, at: usize) -> Result<u16, ParseError> {
        let digits = self
            .bytes
            .get(at + 1..at + 5)
            .filter(|d| d.iter().all(u8::is_ascii_hexdigit));
        match digits.and_then(|d| u16::from_str_radix(std::str::from_utf8(d).ok()?, 16).ok()) {
            Some(unit) => Ok(unit),
            None => Err(self.error("Invalid \\uXXXX escape", at)),
        }
    }
}

/// `text` as a JSON string literal: quote, backslash and control characters
/// escaped, and every character outside printable ASCII as `\uXXXX` (UTF-16).
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    write_units(&mut out, text.encode_utf16());
    out
}

/// A [`Text`] as a JSON string literal, a lone surrogate as its `\uXXXX`.
pub fn text_literal(text: &Text) -> String {
    let mut out = String::new();
    match text {
        Text::Utf8(s) => write_units(&mut out, s.encode_utf16()),
        Text::Wide(units) => write_units(&mut out, units.iter().copied()),
    }
    out
}

fn write_units(out: &mut String, units: impl Iterator<Item = u16>) {
    out.push('"');
    for unit in units {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x20..=0x7E => out.push(char::from(unit as u8)),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    out.push('"');
}

/// Python `json.dumps(value)`: `", "` and `": "`, ASCII only.
pub fn dumps(value: &Value) -> String {
    let mut out = String::new();
    write(&mut out, value, None, 0);
    out
}

/// Python `json.dumps(value, indent=2)`.
pub fn dumps_indent(value: &Value) -> String {
    let mut out = String::new();
    write(&mut out, value, Some(2), 0);
    out
}

fn write(out: &mut String, value: &Value, indent: Option<usize>, level: usize) {
    let newline = |out: &mut String, level: usize| {
        if let Some(width) = indent {
            out.push('\n');
            out.push_str(&" ".repeat(width * level));
        }
    };
    let separator = if indent.is_some() { "," } else { ", " };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => out.push_str(&json_float(*f)),
        Value::Str(t) => out.push_str(&text_literal(t)),
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => {
            out.push('[');
            for (n, item) in items.iter().enumerate() {
                if n > 0 {
                    out.push_str(separator);
                }
                newline(out, level + 1);
                write(out, item, indent, level + 1);
            }
            newline(out, level);
            out.push(']');
        }
        Value::Object(o) if o.is_empty() => out.push_str("{}"),
        Value::Object(o) => {
            out.push('{');
            for (n, (key, item)) in o.iter().enumerate() {
                if n > 0 {
                    out.push_str(separator);
                }
                newline(out, level + 1);
                out.push_str(&text_literal(key));
                out.push_str(": ");
                write(out, item, indent, level + 1);
            }
            newline(out, level);
            out.push('}');
        }
    }
}

/// A float as `json.dumps` writes it: `repr`, with `NaN` and `Infinity` spelled for JSON.
fn json_float(f: f64) -> String {
    if f.is_nan() {
        "NaN".to_string()
    } else if f.is_infinite() {
        if f > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else {
        pytext::float_repr(f)
    }
}

/// The failure envelope `{"error": {"code": …, "message": …}}` and its newline.
pub fn envelope(code: &str, message: &str) -> String {
    format!(
        "{{\"error\": {{\"code\": {}, \"message\": {}}}}}\n",
        string(code),
        string(message)
    )
}

/// Builds an object value from `(key, value)` pairs, in order.
#[macro_export]
macro_rules! object {
    ($($key:expr => $value:expr),* $(,)?) => {
        $crate::json::Value::Object($crate::json::Object::from_pairs([
            $(($key, $crate::json::Value::from($value))),*
        ]))
    };
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::str(s)
    }
}

impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::str(s)
    }
}

impl From<Text> for Value {
    fn from(t: Text) -> Value {
        Value::Str(t)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::int(n)
    }
}

impl From<usize> for Value {
    fn from(n: usize) -> Value {
        Value::int(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Value {
        v.map_or(Value::Null, Into::into)
    }
}

impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::Array(v)
    }
}

impl From<Object> for Value {
    fn from(o: Object) -> Value {
        Value::Object(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(text: &str) -> Value {
        loads(text, Options::default()).expect("parses")
    }

    fn fail(text: &str) -> String {
        loads(text, Options::default())
            .expect_err("refused")
            .message()
    }

    #[test]
    fn escapes_as_python_json_dumps_does() {
        // python3 -c 'import json; print(json.dumps("a\x7fé😀\"\\\n\x01\x08\x0c\r\t"))'
        assert_eq!(
            string("a\u{7f}é😀\"\\\n\u{1}\u{8}\u{c}\r\t"),
            r#""a\u007f\u00e9\ud83d\ude00\"\\\n\u0001\b\f\r\t""#
        );
    }

    #[test]
    fn envelope_matches_python_bytes() {
        // python3 -c 'import json; print(json.dumps({"error": {"code": "usage_error", "message": "x"}}))'
        assert_eq!(
            envelope("usage_error", "x"),
            "{\"error\": {\"code\": \"usage_error\", \"message\": \"x\"}}\n"
        );
    }

    #[test]
    fn a_duplicate_key_keeps_its_first_position_and_last_value() {
        // json.loads('{"a":1,"b":2,"a":3}') == {'a': 3, 'b': 2}
        assert_eq!(
            dumps(&load(r#"{"a":1,"b":2,"a":3}"#)),
            r#"{"a": 3, "b": 2}"#
        );
        let strict = loads(r#"{"a":1,"a":2}"#, Options { strict: true });
        assert_eq!(strict.expect_err("refused").message(), "duplicate key 'a'");
    }

    #[test]
    fn numbers_keep_python_types_and_layout() {
        // json.dumps(json.loads('[1e400, -0, 1E5, 1.5e-7, 1e16, 1e15, 0.0001, 0.00001, -0.0, 123456789012345678901234567890]'))
        assert_eq!(
            dumps(&load(
                "[1e400, -0, 1E5, 1.5e-7, 1e16, 1e15, 0.0001, 0.00001, -0.0, 123456789012345678901234567890]"
            )),
            "[Infinity, 0, 100000.0, 1.5e-07, 1e+16, 1000000000000000.0, 0.0001, 1e-05, -0.0, 123456789012345678901234567890]"
        );
        assert_eq!(load("12").as_int().and_then(Int::as_i64), Some(12));
        assert!(load("12.0").as_int().is_none());
        assert!(load("true").as_int().is_none());
        assert_eq!(dumps(&load("[NaN, -Infinity]")), "[NaN, -Infinity]");
        let strict = loads("[NaN]", Options { strict: true });
        assert_eq!(
            strict.expect_err("refused").message(),
            "non-standard number NaN"
        );
    }

    #[test]
    fn a_lone_surrogate_round_trips() {
        // json.dumps(json.loads('"\\ud800x"')) == '"\\ud800x"'
        let value = load(r#""\ud800x""#);
        assert_eq!(value.as_str(), None);
        assert_eq!(value.as_text().map(Text::len), Some(2));
        assert_eq!(dumps(&value), r#""\ud800x""#);
        assert_eq!(dumps(&load(r#""\ud83d\ude00""#)), r#""\ud83d\ude00""#);
    }

    #[test]
    fn decode_errors_carry_pythons_message_and_position() {
        // Each expectation is str(exc) from Python 3.13's json.loads.
        let cases: &[(&str, &str)] = &[
            ("", "Expecting value: line 1 column 1 (char 0)"),
            (" ", "Expecting value: line 1 column 2 (char 1)"),
            (
                "[1,]",
                "Illegal trailing comma before end of array: line 1 column 3 (char 2)",
            ),
            (
                "{\"a\":1,}",
                "Illegal trailing comma before end of object: line 1 column 7 (char 6)",
            ),
            (
                "{\"a\" 1}",
                "Expecting ':' delimiter: line 1 column 6 (char 5)",
            ),
            (
                "{1:2}",
                "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)",
            ),
            ("[1 2]", "Expecting ',' delimiter: line 1 column 4 (char 3)"),
            (
                "\"abc",
                "Unterminated string starting at: line 1 column 1 (char 0)",
            ),
            (
                "\"a\nb\"",
                "Invalid control character at: line 1 column 3 (char 2)",
            ),
            ("\"\\x\"", "Invalid \\escape: line 1 column 2 (char 1)"),
            (
                "\"\\u12\"",
                "Invalid \\uXXXX escape: line 1 column 3 (char 2)",
            ),
            ("tru", "Expecting value: line 1 column 1 (char 0)"),
            ("[1]x", "Extra data: line 1 column 4 (char 3)"),
            (
                "\u{feff}{}",
                "Unexpected UTF-8 BOM (decode using utf-8-sig): line 1 column 1 (char 0)",
            ),
            ("-", "Expecting value: line 1 column 1 (char 0)"),
            ("01", "Extra data: line 1 column 2 (char 1)"),
            ("{\"a\":}", "Expecting value: line 1 column 6 (char 5)"),
            ("[", "Expecting value: line 1 column 2 (char 1)"),
            (
                "{",
                "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)",
            ),
            (
                "{\"a\"",
                "Expecting ':' delimiter: line 1 column 5 (char 4)",
            ),
            (
                "\"\\ud800\\u12\"",
                "Invalid \\uXXXX escape: line 1 column 9 (char 8)",
            ),
            ("1e", "Extra data: line 1 column 2 (char 1)"),
            (
                "{\"a\":1 \"b\":2}",
                "Expecting ',' delimiter: line 1 column 8 (char 7)",
            ),
            ("[,1]", "Expecting value: line 1 column 2 (char 1)"),
            ("NaNx", "Extra data: line 1 column 4 (char 3)"),
            (
                "\"\u{0}\"",
                "Invalid control character at: line 1 column 2 (char 1)",
            ),
            (
                "\"\\",
                "Unterminated string starting at: line 1 column 1 (char 0)",
            ),
            ("[1,", "Expecting value: line 1 column 4 (char 3)"),
            (
                "{\"a\":1,",
                "Expecting property name enclosed in double quotes: line 1 column 8 (char 7)",
            ),
            ("\"\\é\"", "Invalid \\escape: line 1 column 2 (char 1)"),
        ];
        for (text, message) in cases {
            assert_eq!(&fail(text), message, "{text:?}");
        }
        assert_eq!(
            fail(&"1".repeat(4301)),
            "Exceeds the limit (4300 digits) for integer string conversion: value has 4301 digits; use sys.set_int_max_str_digits() to increase the limit"
        );
    }

    #[test]
    fn nesting_stops_where_python_does() {
        // Dropping and writing a deep value recurse: the binaries run on a STACK_BYTES thread, as this test does.
        let checked = std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(|| {
                let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
                let value = loads(&deep(MAX_DEPTH), Options::default()).expect("parses");
                assert_eq!(dumps(&value), deep(MAX_DEPTH).replace("][", "], ["));
                assert_eq!(
                    fail(&deep(MAX_DEPTH + 1)),
                    "maximum recursion depth exceeded while decoding a JSON array from a unicode string"
                );
            })
            .expect("spawn")
            .join();
        assert!(checked.is_ok());
    }

    #[test]
    fn a_large_object_keeps_first_positions_and_finds_every_key() {
        let pairs: Vec<String> = (0..5000).map(|i| format!("\"k{i}\": {i}")).collect();
        let text = format!("{{{}, \"k7\": -1, \"k4999\": -2}}", pairs.join(", "));
        let value = load(&text);
        let object = value.as_object().expect("object");
        assert_eq!(object.len(), 5000);
        assert_eq!(object.get("k7"), Some(&Value::int(-1)));
        assert_eq!(object.get("k4999"), Some(&Value::int(-2)));
        assert_eq!(object.keys().nth(7).and_then(Text::as_str), Some("k7"));
        let strict = loads(&text, Options { strict: true });
        assert_eq!(strict.expect_err("refused").message(), "duplicate key 'k7'");
        let mut object = object.clone();
        assert_eq!(object.remove("k0"), Some(Value::int(0)));
        assert_eq!(object.get("k4998"), Some(&Value::int(4998)));
        assert_eq!(object.keys().next().and_then(Text::as_str), Some("k1"));
    }

    #[test]
    fn indent_layout_matches_python() {
        // json.dumps({"a": [], "b": {}, "c": [1, {"d": None}]}, indent=2)
        let value = load(r#"{"a": [], "b": {}, "c": [1, {"d": null}]}"#);
        assert_eq!(
            dumps_indent(&value),
            "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    {\n      \"d\": null\n    }\n  ]\n}"
        );
    }

    #[test]
    fn file_names_decode_with_surrogateescape() {
        // os.fsdecode(b"a\xffb") == 'a\udcffb'
        let text = Text::from_os_bytes(b"a\xffb");
        assert_eq!(text.code_points(), vec![0x61, 0xDCFF, 0x62]);
        assert_eq!(text_literal(&text), r#""a\udcffb""#);
    }
}
