//! Small readers the aviation sources share: the elements of flat XML,
//! GeoJSON shapes, numbers that come as text or numbers, and the files of
//! a zip (an `.xlsx` is one) with its first sheet's rows.

use crate::geo::LatLon;
use serde_json::Value;

// ---------------------------------------------------------------- XML

fn next_element<'a>(mut rest: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    while let Some(i) = rest.find(open) {
        let after = rest.get(i + open.len()..).unwrap_or("");
        // `<nameX` is another element.
        match after.chars().next() {
            Some('>' | ' ' | '/' | '\n' | '\r' | '\t') => {}
            _ => {
                rest = after;
                continue;
            }
        }
        let gt = after.find('>')?;
        if after.get(..gt).is_some_and(|h| h.ends_with('/')) {
            return Some(("", after.get(gt + 1..).unwrap_or("")));
        }
        let body = after.get(gt + 1..).unwrap_or("");
        let end = body.find(close)?;
        return Some((
            body.get(..end).unwrap_or(""),
            body.get(end + close.len()..).unwrap_or(""),
        ));
    }
    None
}

/// The contents of every `<name>` element in `s` (attributes allowed),
/// in order. Elements of the same name must not nest (true of the FAA's
/// files); a self-closed `<name/>` is empty.
pub fn elements<'a>(s: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = s;
    while let Some((body, next)) = next_element(rest, &open, &close) {
        out.push(body);
        rest = next;
    }
    out
}

/// The text of the first `<name>` in `s`, unescaped and trimmed; none
/// when missing or empty.
pub fn text(s: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let (body, _) = next_element(s, &open, &close)?;
    let t = unescape(body.trim());
    (!t.is_empty()).then_some(t)
}

/// XML's five entities and numeric references.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let after = rest.get(i..).unwrap_or("");
        let Some(semi) = after.find(';').filter(|&j| j <= 10) else {
            out.push('&');
            rest = after.get(1..).unwrap_or("");
            continue;
        };
        let ent = after.get(1..semi).unwrap_or("");
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = after.get(semi + 1..).unwrap_or("");
            }
            None => {
                out.push('&');
                rest = after.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    out
}

/// The value of attribute `name` in an element's opening tag text.
pub fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let rest = tag.get(i..)?;
    rest.get(..rest.find('"')?)
}

// ---------------------------------------------------------------- JSON

/// A number that may come as a JSON number or as text ("32.8480").
pub fn num(v: Option<&Value>) -> Option<f64> {
    let x = match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    };
    x.filter(|x: &f64| x.is_finite())
}

/// Non-empty trimmed text.
pub fn string(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn point(p: &Value) -> Option<LatLon> {
    let a = p.as_array()?;
    let lon = a.first()?.as_f64()?;
    let lat = a.get(1)?.as_f64()?;
    Some(LatLon::new(lat, lon))
}

fn ring(r: &Value) -> Option<Vec<LatLon>> {
    let v: Vec<LatLon> = r.as_array()?.iter().filter_map(point).collect();
    (v.len() >= 3).then_some(v)
}

/// A GeoJSON geometry's polygons: each its outer ring then its holes.
pub fn polygons(g: &Value) -> Vec<Vec<Vec<LatLon>>> {
    let c = g.get("coordinates");
    let poly = |p: &Value| -> Option<Vec<Vec<LatLon>>> {
        let rings: Vec<Vec<LatLon>> = p.as_array()?.iter().filter_map(ring).collect();
        (!rings.is_empty()).then_some(rings)
    };
    match g.get("type").and_then(Value::as_str) {
        Some("Polygon") => c.and_then(poly).into_iter().collect(),
        Some("MultiPolygon") => c
            .and_then(Value::as_array)
            .map(|ps| ps.iter().filter_map(poly).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A GeoJSON geometry's lines.
pub fn lines(g: &Value) -> Vec<Vec<LatLon>> {
    let c = g.get("coordinates");
    let line = |l: &Value| -> Option<Vec<LatLon>> {
        let v: Vec<LatLon> = l.as_array()?.iter().filter_map(point).collect();
        (v.len() >= 2).then_some(v)
    };
    match g.get("type").and_then(Value::as_str) {
        Some("LineString") => c.and_then(line).into_iter().collect(),
        Some("MultiLineString") => c
            .and_then(Value::as_array)
            .map(|ls| ls.iter().filter_map(line).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A GeoJSON point geometry.
pub fn geo_point(g: &Value) -> Option<LatLon> {
    (g.get("type")?.as_str()? == "Point")
        .then(|| point(g.get("coordinates")?))
        .flatten()
}

/// A GeoJSON feature collection's features.
pub fn features(bytes: &[u8], what: &str) -> Result<Vec<Value>, String> {
    let mut v: Value = serde_json::from_slice(bytes).map_err(|e| format!("{what}: {e}"))?;
    if let Some(e) = v.get("error") {
        return Err(format!("{what}: {e}"));
    }
    match v.get_mut("features").map(Value::take) {
        Some(Value::Array(a)) => Ok(a),
        _ => Err(format!("{what}: no features")),
    }
}

/// Whether an ArcGIS answer says there are more features than it sent.
pub fn more(bytes: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    let flag = |x: Option<&Value>| x.and_then(Value::as_bool).unwrap_or(false);
    flag(v.get("exceededTransferLimit")) || flag(v.pointer("/properties/exceededTransferLimit"))
}

// ---------------------------------------------------------------- zip

/// The files of a zip archive: (name, contents), stored or deflated.
pub fn unzip(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u16_at = |i: usize| -> Option<usize> {
        b.get(i..i + 2)
            .and_then(|s| <[u8; 2]>::try_from(s).ok())
            .map(|s| usize::from(u16::from_le_bytes(s)))
    };
    let u32_at = |i: usize| -> Option<usize> {
        b.get(i..i + 4)
            .and_then(|s| <[u8; 4]>::try_from(s).ok())
            .and_then(|s| usize::try_from(u32::from_le_bytes(s)).ok())
    };
    // The end-of-central-directory record, searched from the end.
    let eocd = (0..b.len().saturating_sub(21))
        .rev()
        .take(70_000)
        .find(|&i| b.get(i..i + 4) == Some(&[0x50, 0x4b, 5, 6]))
        .ok_or("zip: no directory")?;
    let count = u16_at(eocd + 10).ok_or("zip: short")?;
    let mut at = u32_at(eocd + 16).ok_or("zip: short")?;
    let mut out = Vec::new();
    for _ in 0..count {
        if b.get(at..at + 4) != Some(&[0x50, 0x4b, 1, 2]) {
            return Err("zip: bad directory".into());
        }
        let method = u16_at(at + 10).ok_or("zip: short")?;
        let size = u32_at(at + 20).ok_or("zip: short")?;
        let name_len = u16_at(at + 28).ok_or("zip: short")?;
        let extra = u16_at(at + 30).ok_or("zip: short")?;
        let comment = u16_at(at + 32).ok_or("zip: short")?;
        let local = u32_at(at + 42).ok_or("zip: short")?;
        let name = b
            .get(at + 46..at + 46 + name_len)
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .ok_or("zip: short")?;
        at += 46 + name_len + extra + comment;
        let lname = u16_at(local + 26).ok_or("zip: short")?;
        let lextra = u16_at(local + 28).ok_or("zip: short")?;
        let start = local + 30 + lname + lextra;
        let data = b.get(start..start + size).ok_or("zip: short")?;
        let body = match method {
            0 => data.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, 256 << 20)
                .map_err(|e| format!("zip: {name}: {e:?}"))?,
            m => return Err(format!("zip: {name}: method {m}")),
        };
        out.push((name, body));
    }
    Ok(out)
}

/// The first sheet of an `.xlsx`: its rows, each a list of cell texts
/// (numbers as written), gaps filled with empty cells.
pub fn xlsx_rows(b: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let files = unzip(b)?;
    let file = |n: &str| {
        files
            .iter()
            .find(|(f, _)| f == n)
            .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
    };
    let shared: Vec<String> = file("xl/sharedStrings.xml")
        .map(|s| {
            elements(&s, "si")
                .iter()
                .map(|si| {
                    elements(si, "t")
                        .iter()
                        .map(|t| unescape(t))
                        .collect::<String>()
                })
                .collect()
        })
        .unwrap_or_default();
    let sheet = file("xl/worksheets/sheet1.xml").ok_or("xlsx: no sheet1")?;
    let mut rows = Vec::new();
    for row in raw_elements(&sheet, "row") {
        let mut cells: Vec<String> = Vec::new();
        for (tag, body) in raw_elements(row.1, "c") {
            let col = attribute(tag, "r").map_or(cells.len(), column);
            let v = text(body, "v").unwrap_or_default();
            let v = match attribute(tag, "t") {
                Some("s") => v
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| shared.get(i).cloned())
                    .unwrap_or_default(),
                Some("inlineStr") => elements(body, "t").iter().map(|t| unescape(t)).collect(),
                _ => v,
            };
            while cells.len() < col {
                cells.push(String::new());
            }
            cells.push(v.trim().to_string());
        }
        rows.push(cells);
    }
    Ok(rows)
}

/// The column of a cell reference ("AB12" is 27).
fn column(r: &str) -> usize {
    r.chars()
        .take_while(char::is_ascii_alphabetic)
        .fold(0, |n, c| {
            n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)
        })
        .saturating_sub(1)
}

/// Every `<name ...>body</name>` as (opening tag, body); a self-closed
/// one has an empty body.
fn raw_elements<'a>(s: &'a str, name: &str) -> Vec<(&'a str, &'a str)> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find(&open) {
        let after = rest.get(i + open.len()..).unwrap_or("");
        if !matches!(after.chars().next(), Some('>' | ' ' | '/')) {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else { break };
        let tag = after.get(..gt).unwrap_or("");
        if tag.ends_with('/') {
            out.push((tag, ""));
            rest = after.get(gt + 1..).unwrap_or("");
            continue;
        }
        let body = after.get(gt + 1..).unwrap_or("");
        let Some(end) = body.find(&close) else { break };
        out.push((tag, body.get(..end).unwrap_or("")));
        rest = body.get(end + close.len()..).unwrap_or("");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_elements_and_entities() {
        let s = "<a><b>one &amp; two</b><bc>no</bc><b x=\"1\">&#65;&lt;</b><b/></a>";
        assert_eq!(elements(s, "b"), ["one &amp; two", "&#65;&lt;", ""]);
        assert_eq!(text(s, "b").as_deref(), Some("one & two"));
        assert_eq!(unescape("&#65;&lt;&bogus; & x"), "A<&bogus; & x");
        assert_eq!(column("AB12"), 27);
        assert_eq!(column("A1"), 0);
    }

    #[test]
    fn the_characteristics_sheet_reads() {
        let rows = xlsx_rows(include_bytes!("../../samples/air/faa_acd.xlsx")).unwrap();
        assert_eq!(
            rows.first().and_then(|r| r.first()).map(String::as_str),
            Some("ICAO_Code")
        );
        assert_eq!(rows.len(), 5);
    }
}
