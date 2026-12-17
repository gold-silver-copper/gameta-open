//! Just enough XML for the feeds that speak it (KML from NHC, HMS, the
//! VAAC and JTWC; RSS from the Smithsonian and JTWC): elements found by
//! tag name, their text with CDATA and entities undone, and KML
//! placemarks as points, lines and polygons.

use crate::geo::LatLon;

/// Where the next `<tag` (followed by `>`, `/` or white space) starts at
/// or after `from`, and where its opening tag ends (after `>`).
fn open(s: &str, from: usize, tag: &str) -> Option<(usize, usize)> {
    let pat = format!("<{tag}");
    let mut at = from;
    loop {
        let i = at + s.get(at..)?.find(&pat)?;
        let after = i + pat.len();
        match s.as_bytes().get(after) {
            Some(b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') => {
                let end = after + s.get(after..)?.find('>')? + 1;
                return Some((i, end));
            }
            _ => at = after,
        }
    }
}

/// Every `<tag>` element: (start of its opening tag, its inner text, the
/// end of its closing tag). Elements of the same tag must not nest.
pub fn elements<'a>(s: &'a str, tag: &str) -> Vec<(usize, &'a str, usize)> {
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut at = 0;
    while let Some((i, body)) = open(s, at, tag) {
        // `<tag/>` is empty.
        if s.get(..body).is_some_and(|h| h.ends_with("/>")) {
            out.push((i, "", body));
            at = body;
            continue;
        }
        let Some(end) = s.get(body..).and_then(|r| r.find(&close)) else {
            break;
        };
        let inner = s.get(body..body + end).unwrap_or("");
        out.push((i, inner, body + end + close.len()));
        at = body + end + close.len();
    }
    out
}

/// The first `<tag>`'s text.
pub fn text(s: &str, tag: &str) -> Option<String> {
    elements(s, tag).first().map(|(_, t, _)| clean(t))
}

/// An attribute of the first `<tag ...>`.
pub fn attr(s: &str, tag: &str, name: &str) -> Option<String> {
    let (i, end) = open(s, 0, tag)?;
    let head = s.get(i..end)?;
    let pat = format!("{name}=");
    let at = head.find(&pat)? + pat.len();
    let q = head.get(at..at + 1)?;
    let rest = head.get(at + 1..)?;
    Some(unescape(rest.get(..rest.find(q)?)?))
}

/// Text without its CDATA wrapper, entities decoded, trimmed.
pub fn clean(t: &str) -> String {
    let t = t.trim();
    let t = t
        .strip_prefix("<![CDATA[")
        .and_then(|r| r.strip_suffix("]]>"))
        .map_or_else(|| unescape(t), str::to_string);
    t.trim().to_string()
}

/// `&amp;` and friends, and numeric references.
pub fn unescape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let Some(semi) = tail.find(';').filter(|&n| n <= 10) else {
            out.push('&');
            rest = tail.get(1..).unwrap_or("");
            continue;
        };
        let name = tail.get(1..semi).unwrap_or("");
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n if n.starts_with("#x") => u32::from_str_radix(n.get(2..).unwrap_or(""), 16)
                .ok()
                .and_then(char::from_u32),
            n if n.starts_with('#') => n
                .get(1..)
                .and_then(|d| d.parse().ok())
                .and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = tail.get(semi + 1..).unwrap_or("");
            }
            None => {
                out.push('&');
                rest = tail.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    out
}

/// HTML reduced to plain text: tags dropped (`<br>` and `<p>` become line
/// breaks), entities decoded, runs of blanks squeezed.
pub fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let end = tail.find('>').map_or(tail.len(), |e| e + 1);
        let tag = tail.get(..end).unwrap_or("").to_ascii_lowercase();
        if tag.starts_with("<br")
            || tag.starts_with("<p")
            || tag.starts_with("</p")
            || tag.starts_with("<li")
        {
            out.push('\n');
        }
        rest = tail.get(end..).unwrap_or("");
    }
    out.push_str(rest);
    let text = unescape(&out);
    text.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------- KML

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Point(LatLon),
    Line(Vec<LatLon>),
    /// The outer ring.
    Polygon(Vec<LatLon>),
}

/// One KML placemark.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Placemark {
    pub name: Option<String>,
    /// Its description, as written (often HTML).
    pub description: Option<String>,
    /// Its style, without the `#`.
    pub style: Option<String>,
    /// The name of the folder it is in.
    pub folder: Option<String>,
    /// The description of the folder it is in (the VAAC's "Valid at").
    pub folder_description: Option<String>,
    pub shapes: Vec<Shape>,
}

/// KML `lon,lat[,alt]` tuples.
pub fn coordinates(t: &str) -> Vec<LatLon> {
    t.split_whitespace()
        .filter_map(|c| {
            let mut it = c.split(',');
            let lon: f64 = it.next()?.parse().ok()?;
            let lat: f64 = it.next()?.parse().ok()?;
            (lat.is_finite() && lon.is_finite()).then_some(LatLon::new(lat, lon))
        })
        .collect()
}

/// Every placemark in a KML document.
pub fn placemarks(kml: &str) -> Vec<Placemark> {
    let folders: Vec<(usize, &str, usize)> = elements(kml, "Folder");
    elements(kml, "Placemark")
        .into_iter()
        .map(|(at, p, _)| {
            let folder = folders.iter().rev().find(|(a, _, b)| *a < at && at < *b);
            // The folder's own name is the first before any placemark.
            let head = |tag: &str| {
                folder.and_then(|(_, f, _)| {
                    let before = f
                        .find("<Placemark")
                        .map_or(*f, |i| f.get(..i).unwrap_or(""));
                    text(before, tag)
                })
            };
            let mut shapes = Vec::new();
            for (_, pt, _) in elements(p, "Point") {
                if let Some(c) =
                    text(pt, "coordinates").and_then(|c| coordinates(&c).first().copied())
                {
                    shapes.push(Shape::Point(c));
                }
            }
            for (_, l, _) in elements(p, "LineString") {
                if let Some(c) = text(l, "coordinates") {
                    shapes.push(Shape::Line(coordinates(&c)));
                }
            }
            for (_, poly, _) in elements(p, "Polygon") {
                let outer = text(poly, "outerBoundaryIs").unwrap_or_else(|| poly.to_string());
                if let Some(c) = text(&outer, "coordinates") {
                    shapes.push(Shape::Polygon(coordinates(&c)));
                }
            }
            Placemark {
                name: text(p, "name"),
                description: text(p, "description"),
                style: text(p, "styleUrl").map(|s| s.trim_start_matches('#').to_string()),
                folder: head("name"),
                folder_description: head("description"),
                shapes,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_entities() {
        let s = "<a x='1'><b>one &amp; two</b><c><![CDATA[<i>three</i>]]></c><d/></a>";
        assert_eq!(text(s, "b").as_deref(), Some("one & two"));
        assert_eq!(text(s, "c").as_deref(), Some("<i>three</i>"));
        assert_eq!(text(s, "d").as_deref(), Some(""));
        assert_eq!(attr(s, "a", "x").as_deref(), Some("1"));
        assert_eq!(unescape("&#233;t&#xE9; &bogus"), "été &bogus");
        assert_eq!(
            plain("<p>Hot <b>ash</b><br>to FL200&nbsp;</p>"),
            "Hot ash\nto FL200"
        );
    }

    #[test]
    fn placemarks_carry_their_folders() {
        let kml = include_str!("../samples/vaac_ash.kml");
        let p = placemarks(kml);
        assert_eq!(p.len(), 3);
        assert_eq!(
            p.first().and_then(|p| p.folder.as_deref()),
            Some("Observed Ash")
        );
        assert!(
            p.iter()
                .all(|p| matches!(p.shapes.first(), Some(Shape::Polygon(r)) if r.len() > 3))
        );
        assert!(p.iter().all(|p| p.name.as_deref() == Some("VA to FL200")));
    }
}
