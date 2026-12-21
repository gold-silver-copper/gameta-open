//! Just enough of SQLite's file format to read one table of a GeoPackage
//! (the CLIWOC logbooks): the schema on page 1, a table's b-tree of pages,
//! and its records. Rows whose payload spills onto overflow pages are
//! refused (the logbook rows are a few dozen bytes).

/// A column's value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Real(r) => Some(*r as i64),
            _ => None,
        }
    }
    pub fn real(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Real(r) => Some(*r),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
}

/// A database file in memory.
pub struct Db<'a> {
    bytes: &'a [u8],
    page: usize,
    usable: usize,
}

fn be(b: &[u8], at: usize, n: usize) -> Option<u64> {
    let s = b.get(at..at + n)?;
    Some(s.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
}

/// A varint at `at`: its value and length.
fn varint(b: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for i in 0..9 {
        let x = *b.get(at + i)?;
        if i == 8 {
            return Some(((v << 8) | u64::from(x), 9));
        }
        v = (v << 7) | u64::from(x & 0x7f);
        if x & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

/// The values of a record (a row's payload).
fn record(p: &[u8]) -> Result<Vec<Value>, String> {
    let bad = || "sqlite: record cut short".to_string();
    let (hlen, n) = varint(p, 0).ok_or_else(bad)?;
    let mut types = Vec::new();
    let mut at = n;
    while at < hlen as usize {
        let (t, n) = varint(p, at).ok_or_else(bad)?;
        types.push(t);
        at += n;
    }
    let mut body = hlen as usize;
    let mut out = Vec::with_capacity(types.len());
    for t in types {
        let int = |len: usize| -> Result<i64, String> {
            let raw = be(p, body, len).ok_or_else(bad)?;
            let shift = 64 - 8 * len as u32;
            Ok(((raw << shift) as i64) >> shift)
        };
        let (v, len) = match t {
            0 => (Value::Null, 0),
            1..=4 => (Value::Int(int(t as usize)?), t as usize),
            5 => (Value::Int(int(6)?), 6),
            6 => (Value::Int(int(8)?), 8),
            7 => (
                Value::Real(f64::from_bits(be(p, body, 8).ok_or_else(bad)?)),
                8,
            ),
            8 => (Value::Int(0), 0),
            9 => (Value::Int(1), 0),
            t if t >= 12 => {
                let len = ((t - 12) / 2) as usize;
                let s = p.get(body..body + len).ok_or_else(bad)?;
                if t % 2 == 0 {
                    (Value::Blob(s.to_vec()), len)
                } else {
                    (Value::Text(String::from_utf8_lossy(s).into_owned()), len)
                }
            }
            t => return Err(format!("sqlite: unknown serial type {t}")),
        };
        out.push(v);
        body += len;
    }
    Ok(out)
}

impl<'a> Db<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Db<'a>, String> {
        if bytes.get(0..16) != Some(b"SQLite format 3\0".as_slice()) {
            return Err("sqlite: not an SQLite database".into());
        }
        let page = match be(bytes, 16, 2).ok_or("sqlite: no header")? {
            1 => 65536,
            p => p as usize,
        };
        let reserved = *bytes.get(20).ok_or("sqlite: no header")? as usize;
        if page < 512 {
            return Err(format!("sqlite: page size {page}"));
        }
        Ok(Db {
            bytes,
            page,
            usable: page - reserved,
        })
    }

    /// Calls `row` with each row of the table whose b-tree starts at page
    /// `root`, in rowid order.
    fn walk(
        &self,
        root: u64,
        row: &mut dyn FnMut(Vec<Value>) -> Result<(), String>,
        depth: u32,
    ) -> Result<(), String> {
        if depth > 32 {
            return Err("sqlite: b-tree too deep".into());
        }
        let start = (root as usize).checked_sub(1).ok_or("sqlite: page 0")? * self.page;
        let pg = self
            .bytes
            .get(start..start + self.page)
            .ok_or_else(|| format!("sqlite: page {root} past the end"))?;
        // Page 1 has the file header before its own.
        let h = if root == 1 { 100 } else { 0 };
        let kind = *pg.get(h).ok_or("sqlite: empty page")?;
        let cells = be(pg, h + 3, 2).ok_or("sqlite: page header")? as usize;
        let interior = kind == 0x05;
        let ptrs = h + if interior { 12 } else { 8 };
        for i in 0..cells {
            let at = be(pg, ptrs + 2 * i, 2).ok_or("sqlite: cell pointer")? as usize;
            match kind {
                0x05 => {
                    let child = be(pg, at, 4).ok_or("sqlite: cell")?;
                    self.walk(child, row, depth + 1)?;
                }
                0x0d => {
                    let (len, a) = varint(pg, at).ok_or("sqlite: cell")?;
                    let (_rowid, b) = varint(pg, at + a).ok_or("sqlite: cell")?;
                    if len as usize > self.usable - 35 {
                        return Err("sqlite: overflowing rows are not supported".into());
                    }
                    let p = pg
                        .get(at + a + b..at + a + b + len as usize)
                        .ok_or("sqlite: payload cut short")?;
                    row(record(p)?)?;
                }
                k => return Err(format!("sqlite: page kind {k:#x} in a table")),
            }
        }
        if interior {
            let right = be(pg, h + 8, 4).ok_or("sqlite: page header")?;
            self.walk(right, row, depth + 1)?;
        }
        Ok(())
    }

    /// Calls `row` with each row of table `name` (an INTEGER PRIMARY KEY
    /// column reads as Null: it is the rowid).
    pub fn rows(
        &self,
        name: &str,
        row: &mut dyn FnMut(Vec<Value>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut root = None;
        self.walk(
            1,
            &mut |r| {
                if let (Some(Value::Text(kind)), Some(Value::Text(n)), Some(Value::Int(page))) =
                    (r.first(), r.get(1), r.get(3))
                    && kind == "table"
                    && n == name
                {
                    root = Some(*page as u64);
                }
                Ok(())
            },
            0,
        )?;
        let root = root.ok_or_else(|| format!("sqlite: no table {name}"))?;
        self.walk(root, row, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_and_records_decode() {
        assert_eq!(varint(&[0x7f], 0), Some((127, 1)));
        assert_eq!(varint(&[0x81, 0x00], 0), Some((128, 2)));
        // Header of 4 bytes: int8, float, text of 2; then -3, 1.5, "hi".
        let mut p = vec![4u8, 1, 7, 17, 0xfd];
        p.extend(1.5f64.to_bits().to_be_bytes());
        p.extend(b"hi");
        assert_eq!(
            record(&p),
            Ok(vec![
                Value::Int(-3),
                Value::Real(1.5),
                Value::Text("hi".into())
            ])
        );
    }
}
