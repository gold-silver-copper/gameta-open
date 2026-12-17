//! A JSON reader, enough of one to read `cargo metadata`: std alone, so the
//! rules need nothing built before they run.

/// A JSON value, enough of it to read `cargo metadata`.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// A number: read past, its value not kept (the rules use none).
    Num,
    Str(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

impl Json {
    /// A map's value under `key` (the first, if it is there twice).
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// A string's text.
    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// A list's items; none for anything else.
    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(l) => l,
            _ => &[],
        }
    }
}

/// How deep lists and maps may nest. Text nested deeper is refused (what
/// cargo writes goes about a dozen deep), so no text can exhaust the stack.
const DEPTH: usize = 128;

/// Parses one JSON value from the front of `s`, returning it and the rest;
/// `None` for text that is no JSON value.
pub fn parse(s: &str) -> Option<(Json, &str)> {
    value(s, DEPTH)
}

/// [`parse`], with how many lists and maps deep the value may still go.
fn value(s: &str, depth: usize) -> Option<(Json, &str)> {
    let s = s.trim_start();
    let c = s.chars().next()?;
    match c {
        'n' => Some((Json::Null, s.strip_prefix("null")?)),
        't' => Some((Json::Bool(true), s.strip_prefix("true")?)),
        'f' => Some((Json::Bool(false), s.strip_prefix("false")?)),
        '"' => {
            let (text, rest) = string(s)?;
            Some((Json::Str(text), rest))
        }
        '[' => {
            let depth = depth.checked_sub(1)?;
            let mut rest = s.get(1..)?.trim_start();
            let mut items = Vec::new();
            if let Some(r) = rest.strip_prefix(']') {
                return Some((Json::List(items), r));
            }
            loop {
                let (v, r) = value(rest, depth)?;
                items.push(v);
                let r = r.trim_start();
                if let Some(r) = r.strip_prefix(',') {
                    rest = r;
                } else {
                    return Some((Json::List(items), r.strip_prefix(']')?));
                }
            }
        }
        '{' => {
            let depth = depth.checked_sub(1)?;
            let mut rest = s.get(1..)?.trim_start();
            let mut fields = Vec::new();
            if let Some(r) = rest.strip_prefix('}') {
                return Some((Json::Map(fields), r));
            }
            loop {
                let (k, r) = string(rest.trim_start())?;
                let (v, r) = value(r.trim_start().strip_prefix(':')?, depth)?;
                fields.push((k, v));
                let r = r.trim_start();
                if let Some(r) = r.strip_prefix(',') {
                    rest = r;
                } else {
                    return Some((Json::Map(fields), r.strip_prefix('}')?));
                }
            }
        }
        // A number: a sign or a digit, then digits, a point, an exponent.
        '-' | '0'..='9' => {
            let end = s
                .find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c)))
                .unwrap_or(s.len());
            let (number, rest) = (s.get(..end)?, s.get(end..)?);
            number
                .contains(|c: char| c.is_ascii_digit())
                .then_some((Json::Num, rest))
        }
        _ => None,
    }
}

/// A JSON string at the front of `s` (which starts with `"`), unescaped;
/// `None` when it does not end, or holds an escape that stands for nothing.
fn string(s: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut chars = s.strip_prefix('"')?.char_indices();
    // The four hex digits of a `\u` escape.
    let hex = |chars: &mut std::str::CharIndices| {
        let digits: String = chars.take(4).map(|x| x.1).collect();
        let whole = digits.len() == 4 && digits.chars().all(|c| c.is_ascii_hexdigit());
        u32::from_str_radix(&digits, 16).ok().filter(|_| whole)
    };
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, s.get(i + 2..)?)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let unit = hex(&mut chars)?;
                    // A character past U+FFFF is written as two escapes.
                    let code = if (0xD800..0xDC00).contains(&unit) {
                        if (chars.next()?.1, chars.next()?.1) != ('\\', 'u') {
                            return None;
                        }
                        let low = hex(&mut chars).filter(|low| (0xDC00..0xE000).contains(low))?;
                        0x1_0000 + (unit - 0xD800) * 0x400 + (low - 0xDC00)
                    } else {
                        unit
                    };
                    out.push(char::from_u32(code)?);
                }
                other @ ('"' | '\\' | '/') => out.push(other),
                _ => return None,
            },
            c => out.push(c),
        }
    }
    None
}
