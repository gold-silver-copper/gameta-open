//! The FAA aircraft registry (public domain) for US aircraft: owner, maker
//! and model, year built, seats, engines. The FAA's own download refuses
//! automated clients, so it is read from Simon Willison's daily mirror of
//! it on GitHub, a row at a time: the files are sorted, so a binary search
//! with range requests finds one aircraft in about fifteen small reads
//! instead of downloading 200 MB.
//!
//! A US aircraft's N-number follows from its ICAO address ([`n_number`]).
//! Street addresses are left out.

use crate::net::Fail;

pub const MIRROR: &str =
    "https://raw.githubusercontent.com/simonw/scrape-faa-releasable-aircraft/main";
/// A registration is looked up again after a month; a miss after a week.
pub const LIFE: f64 = 30.0 * 86_400.0;
pub const MISS_LIFE: f64 = 7.0 * 86_400.0;

const LETTERS: &[u8; 24] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const SUFFIX: u32 = 1 + 24 * 25;
const BUCKET4: u32 = 1 + 24 + 10;
const BUCKET3: u32 = 10 * BUCKET4 + SUFFIX;
const BUCKET2: u32 = 10 * BUCKET3 + SUFFIX;
const BUCKET1: u32 = 10 * BUCKET2 + SUFFIX;

fn letter(i: u32) -> Option<char> {
    LETTERS.get(i as usize).map(|&c| char::from(c))
}

fn suffix(offset: u32) -> Option<String> {
    if offset == 0 {
        return Some(String::new());
    }
    let first = letter((offset - 1) / 25)?;
    let rest = (offset - 1) % 25;
    Some(match rest {
        0 => first.to_string(),
        r => format!("{first}{}", letter(r - 1)?),
    })
}

/// The N-number of a US ICAO address (A00001 to ADF7C7): 0xA00001 is N1,
/// 0xA004B3 is N100.
pub fn n_number(hex: u32) -> Option<String> {
    let mut rest = hex.checked_sub(0xA0_0001)?;
    if rest >= 915_399 {
        return None;
    }
    let mut out = format!("N{}", rest / BUCKET1 + 1);
    rest %= BUCKET1;
    for bucket in [BUCKET2, BUCKET3] {
        if rest < SUFFIX {
            return Some(out + &suffix(rest)?);
        }
        rest -= SUFFIX;
        out += &(rest / bucket).to_string();
        rest %= bucket;
    }
    if rest < SUFFIX {
        return Some(out + &suffix(rest)?);
    }
    rest -= SUFFIX;
    out += &(rest / BUCKET4).to_string();
    rest %= BUCKET4;
    match rest {
        0 => Some(out),
        r if r <= 24 => Some(format!("{out}{}", letter(r - 1)?)),
        r => Some(format!("{out}{}", r - 25)),
    }
}

/// The mirror's file that holds `n` ("N160AN" is in MASTER-1.txt).
pub fn master_file(n: &str) -> Option<String> {
    let d = n.trim().trim_start_matches(['N', 'n']).chars().next()?;
    d.is_ascii_digit()
        .then(|| format!("{MIRROR}/MASTER-{d}.txt"))
}

pub fn models_file() -> String {
    format!("{MIRROR}/ACFTREF.txt")
}

pub fn engines_file() -> String {
    format!("{MIRROR}/ENGINE.txt")
}

/// The first comma-separated field of a line, as the file writes it
/// (fixed width, space-padded).
fn key(line: &str) -> &str {
    line.split(',').next().unwrap_or("")
}

/// Reads bytes `a..b` of a file: none when `a` is past its end.
pub type Read<'a> = dyn FnMut(u64, u64) -> Result<Option<Vec<u8>>, Fail> + 'a;

/// The line whose first field is `target` (padded as the file pads it) in
/// a file sorted by that field, read through `read`.
pub fn find_sorted(read: &mut Read<'_>, target: &str) -> Result<Option<String>, Fail> {
    const PROBE: u64 = 2048;
    const WINDOW: u64 = 8192;
    let (mut lo, mut hi) = (0u64, 1u64 << 27);
    while hi - lo > WINDOW {
        let mid = lo + (hi - lo) / 2;
        let Some(chunk) = read(mid, mid + PROBE)? else {
            hi = mid;
            continue;
        };
        let text = String::from_utf8_lossy(&chunk);
        let Some(nl) = text.find('\n') else {
            hi = mid;
            continue;
        };
        let after = text.get(nl + 1..).unwrap_or("");
        let Some(end) = after.find('\n') else {
            hi = mid;
            continue;
        };
        let line = after.get(..end).unwrap_or("").trim_end_matches('\r');
        let start = mid + nl as u64 + 1;
        match key(line).cmp(target) {
            std::cmp::Ordering::Equal => return Ok(Some(line.to_string())),
            std::cmp::Ordering::Less => lo = start,
            std::cmp::Ordering::Greater => hi = start,
        }
    }
    let Some(chunk) = read(lo, hi + PROBE)? else {
        return Ok(None);
    };
    Ok(String::from_utf8_lossy(&chunk)
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .find(|l| key(l) == target)
        .map(str::to_string))
}

/// Range reads of `url` over HTTP, with `headers`.
pub fn http_reader<'a>(
    url: &'a str,
    headers: &'a [(&'a str, &'a str)],
) -> impl FnMut(u64, u64) -> Result<Option<Vec<u8>>, Fail> + 'a {
    move |a, b| {
        let range = format!("bytes={a}-{}", b.saturating_sub(1));
        let mut h = headers.to_vec();
        h.push(("Range", range.as_str()));
        // A compressed answer to a range doesn't decompress on its own.
        h.push(("Accept-Encoding", "identity"));
        match crate::net::get(url, &h) {
            Ok(v) if v.len() as u64 > b - a + 4096 => {
                Err(Fail::Parse(format!("{url}: range ignored")))
            }
            Ok(v) => Ok(Some(v)),
            Err(Fail::Http(416, _)) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// A registration from the FAA registry.
#[derive(Clone, Debug, PartialEq)]
pub struct Registration {
    pub n_number: String,
    pub serial: Option<String>,
    pub year_built: Option<u32>,
    /// The registered owner (a person or company), and its kind.
    pub owner: Option<String>,
    pub owner_kind: Option<&'static str>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub maker: Option<String>,
    pub model: Option<String>,
    /// "fixed wing, multi-engine", "rotorcraft"...
    pub aircraft_kind: Option<&'static str>,
    pub engines: Option<u32>,
    pub seats: Option<u32>,
    /// "CLASS 1" (up to 12,499 lb) ... "CLASS 4" (UAV).
    pub weight_class: Option<String>,
    /// Cruising speed, mph (0 when the FAA has none).
    pub cruise_mph: Option<f64>,
    pub engine_maker: Option<String>,
    pub engine_model: Option<String>,
    /// "turbo-fan", "reciprocating"...
    pub engine_kind: Option<&'static str>,
    pub horsepower: Option<f64>,
    pub thrust_lb: Option<f64>,
    /// Dates as the FAA writes them ("20050506").
    pub certificate_issued: Option<String>,
    pub airworthy_since: Option<String>,
    pub expires: Option<String>,
}

fn fields(line: &str) -> Vec<String> {
    line.split(',').map(|f| f.trim().to_string()).collect()
}

fn get(f: &[String], i: usize) -> Option<String> {
    f.get(i).filter(|s| !s.is_empty()).cloned()
}

fn owner_kind(c: &str) -> Option<&'static str> {
    Some(match c {
        "1" => "an individual",
        "2" => "a partnership",
        "3" => "a corporation",
        "4" => "co-owners",
        "5" => "a government",
        "7" => "an LLC",
        "8" => "a non-US-citizen corporation",
        "9" => "non-US-citizen co-owners",
        _ => return None,
    })
}

fn aircraft_kind(c: &str) -> Option<&'static str> {
    Some(match c {
        "1" => "glider",
        "2" => "balloon",
        "3" => "airship",
        "4" => "fixed wing, single engine",
        "5" => "fixed wing, multi-engine",
        "6" => "rotorcraft",
        "7" => "weight-shift control",
        "8" => "powered parachute",
        "9" => "gyroplane",
        "H" => "hybrid lift",
        "O" => "other",
        _ => return None,
    })
}

fn engine_kind(c: &str) -> Option<&'static str> {
    Some(match c {
        "0" => "none",
        "1" => "reciprocating",
        "2" => "turbo-prop",
        "3" => "turbo-shaft",
        "4" => "turbo-jet",
        "5" => "turbo-fan",
        "6" => "ramjet",
        "7" => "2-cycle",
        "8" => "4-cycle",
        "10" => "electric",
        "11" => "rotary",
        _ => return None,
    })
}

/// A registration from its rows: the registry's (MASTER), its model's
/// (ACFTREF) and its engine's (ENGINE), the last two if found.
pub fn parse(master: &str, model: Option<&str>, engine: Option<&str>) -> Option<Registration> {
    let m = fields(master);
    let n = get(&m, 0)?;
    let a = model.map(fields).unwrap_or_default();
    let e = engine.map(fields).unwrap_or_default();
    let num = |f: &[String], i: usize| get(f, i).and_then(|s| s.parse::<f64>().ok());
    Some(Registration {
        n_number: format!("N{n}"),
        serial: get(&m, 1),
        year_built: get(&m, 4).and_then(|y| y.parse().ok()),
        owner: get(&m, 6),
        owner_kind: get(&m, 5).as_deref().and_then(owner_kind),
        city: get(&m, 9),
        state: get(&m, 10),
        country: get(&m, 14),
        maker: get(&a, 1),
        model: get(&a, 2),
        aircraft_kind: get(&m, 18)
            .or_else(|| get(&a, 3))
            .as_deref()
            .and_then(aircraft_kind),
        engines: get(&a, 7).and_then(|s| s.parse().ok()),
        seats: get(&a, 8).and_then(|s| s.parse().ok()),
        weight_class: get(&a, 9),
        cruise_mph: num(&a, 10),
        engine_maker: get(&e, 1),
        engine_model: get(&e, 2),
        engine_kind: get(&m, 19)
            .or_else(|| get(&a, 4))
            .as_deref()
            .and_then(engine_kind),
        horsepower: num(&e, 4).filter(|h| *h > 0.0),
        thrust_lb: num(&e, 5).filter(|t| *t > 0.0),
        certificate_issued: get(&m, 16),
        airworthy_since: get(&m, 23),
        expires: get(&m, 29),
    })
}

/// The model code (ACFTREF) and engine code (ENGINE) of a MASTER row.
pub fn codes(master: &str) -> (Option<String>, Option<String>) {
    let m = fields(master);
    (get(&m, 2), get(&m, 3))
}

/// The ENGINE row of `code` in the whole ENGINE file.
pub fn engine_row(file: &str, code: &str) -> Option<String> {
    file.lines()
        .map(|l| l.trim_end_matches('\r'))
        .find(|l| key(l).trim() == code)
        .map(str::to_string)
}

impl Registration {
    /// "A 1966 Beech A23A, registered to ... of Ketchum, OK".
    pub fn plain(&self) -> String {
        let year = self.year_built.map(|y| format!("{y} ")).unwrap_or_default();
        let what = match (&self.maker, &self.model) {
            (Some(a), Some(b)) => format!("{} {b}", crate::air::airspace::title(a)),
            (Some(a), None) => crate::air::airspace::title(a),
            _ => "aircraft".into(),
        };
        let who = self
            .owner
            .as_ref()
            .map(|o| format!(", registered to {o}"))
            .unwrap_or_default();
        let place = match (&self.city, &self.state) {
            (Some(c), Some(s)) => format!(" of {}, {s}", crate::air::airspace::title(c)),
            _ => String::new(),
        };
        format!("{}: a {year}{what}{who}{place}", self.n_number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n_numbers_follow_from_the_address() {
        assert_eq!(n_number(0xA00001).as_deref(), Some("N1"));
        assert_eq!(n_number(0xA00002).as_deref(), Some("N1A"));
        assert_eq!(n_number(0xA00003).as_deref(), Some("N1AA"));
        assert_eq!(n_number(0xA004B3).as_deref(), Some("N100"));
        assert_eq!(n_number(0xADF7C7).as_deref(), Some("N99999"));
        assert_eq!(n_number(0x400000), None);
        assert_eq!(
            master_file("N160AN").as_deref(),
            Some(&*format!("{MIRROR}/MASTER-1.txt"))
        );
    }

    /// Every row of the recorded file maps its Mode S hex to its N-number.
    #[test]
    fn the_recorded_rows_agree_with_the_formula() {
        let t = String::from_utf8_lossy(include_bytes!("../../samples/air/faa_master.txt"));
        for l in t.lines().skip(1) {
            let f = fields(l);
            let hex = get(&f, 33)
                .and_then(|h| u32::from_str_radix(&h, 16).ok())
                .unwrap();
            assert_eq!(n_number(hex), get(&f, 0).map(|n| format!("N{n}")), "{l}");
        }
    }

    #[test]
    fn rows_are_found_by_binary_search() {
        let file = include_bytes!("../../samples/air/faa_master.txt");
        let mut reads = 0;
        let mut read = |a: u64, b: u64| -> Result<Option<Vec<u8>>, Fail> {
            reads += 1;
            let len = file.len() as u64;
            if a >= len {
                return Ok(None);
            }
            Ok(file
                .get(a as usize..b.min(len) as usize)
                .map(<[u8]>::to_vec))
        };
        let row = find_sorted(&mut read, "1000J").unwrap().unwrap();
        assert!(row.starts_with("1000J,"));
        assert_eq!(find_sorted(&mut read, "1000K").unwrap(), None);
        assert!(find_sorted(&mut read, "10000").unwrap().is_some());
        assert!(
            find_sorted(&mut read, "1000T").unwrap().is_some(),
            "the last line"
        );
        assert!(reads < 80, "{reads} reads");
        let models = String::from_utf8_lossy(include_bytes!("../../samples/air/faa_acftref.txt"));
        let engines = String::from_utf8_lossy(include_bytes!("../../samples/air/faa_engine.txt"));
        let (mcode, ecode) = codes(&row);
        assert_eq!(
            (mcode.as_deref(), ecode.as_deref()),
            (Some("1151208"), Some("17033"))
        );
        let model = models.lines().find(|l| l.starts_with("1151208,"));
        let engine = engine_row(&engines, "17033");
        let r = parse(&row, model, engine.as_deref()).unwrap();
        assert_eq!(r.n_number, "N1000J");
        assert_eq!(
            (r.maker.as_deref(), r.model.as_deref(), r.seats),
            (Some("BEECH"), Some("A23A"), Some(4))
        );
        assert_eq!(
            (r.engine_kind, r.horsepower),
            (Some("reciprocating"), Some(165.0))
        );
        assert_eq!(r.year_built, Some(1966));
        assert!(
            r.plain()
                .starts_with("N1000J: a 1966 Beech A23A, registered to")
        );
    }
}
