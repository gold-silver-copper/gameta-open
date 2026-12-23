//! The page's text as the screen reads it: what each character is (a word,
//! a bracket, a string's letter, a remark), how deep in brackets it stands,
//! and where an expression that opens at a character ends. The language's
//! own reader is the song's; this one only lays its text out.

/// What a character of the page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Space,
    Word,
    Open,
    Close,
    /// A string's quote mark, opening or closing it.
    Quote,
    /// A letter inside a string.
    Letter,
    /// A remark, from `;` to the line's end.
    Remark,
}

/// A place on the page: a line and a column, from 0, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

/// Every character's class and depth (the brackets open around it; an
/// opening or closing bracket counts as outside itself), line by line.
#[derive(Clone, Debug, Default)]
pub struct Read {
    pub class: Vec<Vec<Class>>,
    pub depth: Vec<Vec<u16>>,
}

impl Read {
    pub fn of(lines: &[Vec<char>]) -> Read {
        let mut read = Read::default();
        let (mut depth, mut in_text) = (0u16, false);
        for line in lines {
            let (mut class, mut deep) = (Vec::with_capacity(line.len()), Vec::new());
            let mut remark = false;
            let mut escaped = false;
            for &c in line {
                let (k, d) = if remark {
                    (Class::Remark, depth)
                } else if in_text {
                    let closes = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    in_text = !closes;
                    (if closes { Class::Quote } else { Class::Letter }, depth)
                } else {
                    match c {
                        '"' => {
                            in_text = true;
                            (Class::Quote, depth)
                        }
                        ';' => {
                            remark = true;
                            (Class::Remark, depth)
                        }
                        '(' => {
                            depth = depth.saturating_add(1);
                            (Class::Open, depth - 1)
                        }
                        ')' => {
                            depth = depth.saturating_sub(1);
                            (Class::Close, depth)
                        }
                        c if c.is_whitespace() => (Class::Space, depth),
                        _ => (Class::Word, depth),
                    }
                };
                class.push(k);
                deep.push(d);
            }
            read.class.push(class);
            read.depth.push(deep);
        }
        read
    }

    pub fn class(&self, p: Pos) -> Option<Class> {
        let line = self.class.get(p.line as usize)?;
        line.get(p.col as usize).copied()
    }

    fn depth(&self, p: Pos) -> u16 {
        let line = self.depth.get(p.line as usize);
        line.and_then(|l| l.get(p.col as usize))
            .copied()
            .unwrap_or(0)
    }

    /// The places after `p`, in reading order.
    fn after(&self, p: Pos) -> impl Iterator<Item = (Pos, Class, u16)> + '_ {
        let rest = self.class.iter().enumerate().skip(p.line as usize);
        rest.flat_map(move |(l, line)| {
            let from = if l == p.line as usize {
                p.col as usize + 1
            } else {
                0
            };
            let deep = self.depth.get(l);
            (line.iter().enumerate().skip(from)).map(move |(c, k)| {
                let d = deep.and_then(|d| d.get(c)).copied().unwrap_or(0);
                let at = Pos {
                    line: l as u32,
                    col: c as u32,
                };
                (at, *k, d)
            })
        })
    }

    /// The last character of the expression that opens at `p`: its closing
    /// bracket or quote, or a word's last letter. None if nothing opens
    /// there.
    pub fn end(&self, p: Pos) -> Option<Pos> {
        match self.class(p)? {
            Class::Open => {
                let depth = self.depth(p);
                let mut after = self.after(p);
                after
                    .find(|(_, k, d)| *k == Class::Close && *d == depth)
                    .map(|(at, ..)| at)
            }
            Class::Quote => self
                .after(p)
                .find(|(_, k, _)| *k == Class::Quote)
                .map(|(at, ..)| at),
            Class::Word => {
                let mut last = p;
                for (at, k, _) in self.after(p) {
                    if at.line != p.line {
                        break;
                    }
                    match k {
                        Class::Word => last = at,
                        // (A quoted form, `'m`: its form is the word's.)
                        Class::Open | Class::Quote if at.col == last.col + 1 && last == p => {
                            return self.end(at);
                        }
                        _ => break,
                    }
                }
                Some(last)
            }
            _ => None,
        }
    }

    /// The strings: their opening and closing quotes, a string on one
    /// line or several.
    pub fn strings(&self) -> Vec<(Pos, Pos)> {
        let mut out = Vec::new();
        let mut open = None;
        for (l, line) in self.class.iter().enumerate() {
            for (c, k) in line.iter().enumerate() {
                if *k != Class::Quote {
                    continue;
                }
                let at = Pos {
                    line: l as u32,
                    col: c as u32,
                };
                match open.take() {
                    None => open = Some(at),
                    Some(o) => out.push((o, at)),
                }
            }
        }
        out
    }
}
