//! The hour on the player's own clock: the walk begins at the time of
//! day it is where they sit. The standard library knows only the time
//! since 1970 at Greenwich, so the zone is read here the way the C
//! library reads it on Unix: `TZ` if it is set (the name of a zone under
//! `/usr/share/zoneinfo`, a file, or a rule like `CET-1CEST,M3.5.0,M10.5.0/3`),
//! otherwise the file `/etc/localtime`; a zone file's table of changes
//! first, and after its last change the rule in its last line. Where
//! there is neither (no Unix), the clock is Greenwich's. A browser tells
//! its own.

use web_time::{SystemTime, UNIX_EPOCH};

const DAY: i64 = 86_400;

/// The hour of the day it is now on the player's clock, 0..24.
pub fn local_hour() -> f32 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    hour_of(now, east(now))
}

#[cfg(target_family = "wasm")]
fn east(_: i64) -> i32 {
    window::web::east()
}

/// How far east of Greenwich the player's clock is at `now`, seconds.
#[cfg(not(target_family = "wasm"))]
fn east(now: i64) -> i32 {
    let zone = std::env::var("TZ").ok().filter(|tz| !tz.is_empty());
    match zone {
        Some(tz) => named(&tz).map_or(0, |z| z.east(now)),
        None => std::fs::read("/etc/localtime")
            .ok()
            .and_then(|bytes| Zone::read(&bytes))
            .map_or(0, |z| z.east(now)),
    }
}

/// The hour of the day `east` seconds east of Greenwich, `utc` seconds after 1970 began there.
fn hour_of(utc: i64, east: i32) -> f32 {
    (utc + i64::from(east)).rem_euclid(DAY) as f32 / 3600.0
}

/// The zone `TZ` names.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
fn named(tz: &str) -> Option<Zone> {
    let name = tz.strip_prefix(':').unwrap_or(tz);
    let file = if name.starts_with('/') {
        std::path::PathBuf::from(name)
    } else {
        std::path::Path::new("/usr/share/zoneinfo").join(name)
    };
    std::fs::read(file)
        .ok()
        .and_then(|bytes| Zone::read(&bytes))
        .or_else(|| {
            Some(Zone {
                changes: Vec::new(),
                first: 0,
                rule: Some(Rule::parse(name)?),
            })
        })
}

/// A zone: when its clocks changed and to how far east of Greenwich
/// (seconds), what they showed before the first change, and the rule
/// after the last.
struct Zone {
    changes: Vec<(i64, i32)>,
    first: i32,
    rule: Option<Rule>,
}

/// Reads whole numbers off the front of a zone file's bytes.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_be_bytes(self.take(8)?.try_into().ok()?))
    }
}

impl Zone {
    /// A zone file (TZif, RFC 8536): its second, 64-bit table and last line where it has them.
    fn read(bytes: &[u8]) -> Option<Zone> {
        let mut b = Bytes(bytes);
        let (version, counts) = header(&mut b)?;
        if version == 0 {
            return table(&mut b, counts, false);
        }
        // The first table is skipped: times of 4 bytes.
        let [isut, isstd, leap, time, kinds, chars] = counts;
        b.take(time * 5 + kinds * 6 + chars + leap * 8 + isstd + isut)?;
        let (_, counts) = header(&mut b)?;
        let mut zone = table(&mut b, counts, true)?;
        let line = b.0.strip_prefix(b"\n")?;
        let line = line.split(|c| *c == b'\n').next()?;
        zone.rule = std::str::from_utf8(line).ok().and_then(Rule::parse);
        Some(zone)
    }

    /// How far east of Greenwich this zone's clocks are at `utc`, seconds.
    fn east(&self, utc: i64) -> i32 {
        let after_all = self.changes.last().is_none_or(|(at, _)| utc >= *at);
        match &self.rule {
            Some(rule) if after_all => rule.east(utc),
            _ => self
                .changes
                .iter()
                .rev()
                .find(|(at, _)| *at <= utc)
                .map_or(self.first, |(_, east)| *east),
        }
    }
}

/// A zone file's header: its version (0 for the first), and its six counts.
fn header(b: &mut Bytes) -> Option<(u8, [usize; 6])> {
    if b.take(4)? != b"TZif" {
        return None;
    }
    let version = b.u8()?.saturating_sub(b'0').min(9);
    b.take(15)?;
    let mut counts = [0; 6];
    for n in &mut counts {
        *n = usize::try_from(b.i32()?).ok()?;
    }
    Some((version, counts))
}

/// A zone file's table: the changes, with times of 8 bytes when `wide`.
fn table(b: &mut Bytes, counts: [usize; 6], wide: bool) -> Option<Zone> {
    let [isut, isstd, leap, time, kinds, chars] = counts;
    // What the counts say follows, which a file cut short or made wrong
    // does not hold: nothing is read (or made room for) past its end.
    let wide_by =
        |n: usize, narrow: usize, wide_n: usize| n.checked_mul(if wide { wide_n } else { narrow });
    let needs = [
        wide_by(time, 5, 9),
        kinds.checked_mul(6),
        wide_by(leap, 8, 12),
        Some(chars),
        Some(isstd),
        Some(isut),
    ]
    .into_iter()
    .try_fold(0usize, |sum, n| sum.checked_add(n?));
    if needs.is_none_or(|n| n > b.0.len()) {
        eprintln!(
            "cathedra: the zone file says it holds more than its {} bytes: not read",
            b.0.len()
        );
        return None;
    }
    let mut at = Vec::with_capacity(time);
    for _ in 0..time {
        at.push(if wide { b.i64()? } else { i64::from(b.i32()?) });
    }
    let which = b.take(time)?;
    let mut east = Vec::with_capacity(kinds);
    for _ in 0..kinds {
        east.push(b.i32()?);
        b.take(2)?;
    }
    b.take(chars + leap * if wide { 12 } else { 8 } + isstd + isut)?;
    let changes = at
        .into_iter()
        .zip(which)
        .map(|(at, kind)| Some((at, *east.get(usize::from(*kind))?)))
        .collect::<Option<Vec<_>>>()?;
    Some(Zone {
        changes,
        first: east.first().copied().unwrap_or(0),
        rule: None,
    })
}

/// A day of the year a rule names.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Day {
    /// `Mm.w.d`: weekday `d` (0 Sunday) of week `w` (5: the last) of month `m`.
    Month(i64, i64, i64),
    /// `Jn`: day 1..365, the 29th of February never counted.
    Julian(i64),
    /// `n`: day 0..365, the 29th of February counted.
    Nth(i64),
}

/// A day of the year and the second of that day.
type Moment = (Day, i64);

/// A zone's rule (POSIX `TZ`): how far east its clocks are, and in
/// summer, with the day and the second of the day each begins on the
/// clock in use until then.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    east: i32,
    summer: Option<(i32, Moment, Moment)>,
}

/// Days from the first of January 1970 to a date (months 1..12).
fn days_to(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The year the day `days` after the first of January 1970 is in.
fn year_of(days: i64) -> i64 {
    let mut year = 1970 + days.div_euclid(366);
    while days_to(year + 1, 1, 1) <= days {
        year += 1;
    }
    year
}

fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

impl Day {
    /// Days from the first of January 1970 to this day of `year`.
    fn of(self, year: i64) -> i64 {
        match self {
            Day::Nth(n) => days_to(year, 1, 1) + n,
            Day::Julian(n) => days_to(year, 1, 1) + n - 1 + i64::from(leap(year) && n >= 60),
            Day::Month(month, week, weekday) => {
                let first = days_to(year, month, 1);
                // (The first of January 1970 was a Thursday.)
                let on = (first + 4).rem_euclid(7);
                let day = first + (weekday - on).rem_euclid(7) + (week - 1) * 7;
                let next = if month == 12 {
                    days_to(year + 1, 1, 1)
                } else {
                    days_to(year, month + 1, 1)
                };
                if day >= next { day - 7 } else { day }
            }
        }
    }
}

/// Reads a rule's text from its front.
struct Text<'a>(&'a str);

impl Text<'_> {
    fn eat(&mut self, c: char) -> bool {
        let rest = self.0.strip_prefix(c);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    /// A zone's name: letters, or anything between `<` and `>`.
    fn name(&mut self) -> Option<()> {
        let end = if self.eat('<') {
            self.0.find('>')? + 1
        } else {
            self.0
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(self.0.len())
        };
        self.0 = self.0.get(end..)?;
        (end >= 3).then_some(())
    }

    fn number(&mut self) -> Option<i64> {
        let end = self
            .0
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(self.0.len());
        let (digits, rest) = self.0.split_at_checked(end)?;
        self.0 = rest;
        digits.parse().ok()
    }

    /// `[+-]h[:m[:s]]`, in seconds.
    fn time(&mut self) -> Option<i64> {
        let sign = if self.eat('-') {
            -1
        } else {
            self.eat('+');
            1
        };
        let mut seconds = self.number()? * 3600;
        for unit in [60, 1] {
            if self.eat(':') {
                seconds += self.number()? * unit;
            }
        }
        Some(sign * seconds)
    }

    /// `,day[/time]`: the day and the second of it (two in the morning unless said).
    fn change(&mut self) -> Option<(Day, i64)> {
        if !self.eat(',') {
            return None;
        }
        let day = if self.eat('M') {
            let month = self.number()?;
            let week = self.eat('.').then(|| self.number())??;
            let weekday = self.eat('.').then(|| self.number())??;
            let fits =
                (1..=12).contains(&month) && (1..=5).contains(&week) && (0..=6).contains(&weekday);
            fits.then_some(Day::Month(month, week, weekday))?
        } else if self.eat('J') {
            Day::Julian(self.number().filter(|n| (1..=365).contains(n))?)
        } else {
            Day::Nth(self.number().filter(|n| (0..=365).contains(n))?)
        };
        let time = if self.eat('/') { self.time()? } else { 7200 };
        Some((day, time))
    }
}

impl Rule {
    /// `std offset [dst [offset] [,start[/time],end[/time]]]`; an offset
    /// is hours *west* of Greenwich.
    fn parse(text: &str) -> Option<Rule> {
        let mut t = Text(text);
        t.name()?;
        let east = i32::try_from(-t.time()?).ok()?;
        if t.0.is_empty() {
            return Some(Rule { east, summer: None });
        }
        t.name()?;
        let summer = match t.0.chars().next() {
            Some(',') | None => east + 3600,
            Some(_) => i32::try_from(-t.time()?).ok()?,
        };
        // (Without days said: the United States' since 2007.)
        let (begins, ends) = if t.0.is_empty() {
            ((Day::Month(3, 2, 0), 7200), (Day::Month(11, 1, 0), 7200))
        } else {
            (t.change()?, t.change()?)
        };
        t.0.is_empty().then_some(Rule {
            east,
            summer: Some((summer, begins, ends)),
        })
    }

    fn east(&self, utc: i64) -> i32 {
        let Some((summer, begins, ends)) = self.summer else {
            return self.east;
        };
        let year = year_of((utc + i64::from(self.east)).div_euclid(DAY));
        // Each change is said on the clock in use until it.
        let begins = begins.0.of(year) * DAY + begins.1 - i64::from(self.east);
        let ends = ends.0.of(year) * DAY + ends.1 - i64::from(summer);
        let in_summer = if begins <= ends {
            (begins..ends).contains(&utc)
        } else {
            !(ends..begins).contains(&utc)
        };
        if in_summer { summer } else { self.east }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds from 1970 to a date and time at Greenwich.
    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        days_to(year, month, day) * DAY + hour * 3600 + minute * 60
    }

    /// Rules give the hour the clocks of their zone show: winter and
    /// summer either side of each change, north and south of the line,
    /// with whole and half hours, names in brackets and days by number.
    #[test]
    fn a_rule_gives_the_hour_on_the_zones_clocks() -> Result<(), String> {
        // The hour and the minute on the clock.
        let hour = |rule: &str, at: i64| -> Result<(i64, i64), String> {
            let rule = Rule::parse(rule).ok_or(format!("{rule} is not read"))?;
            let seconds = (at + i64::from(rule.east(at))).rem_euclid(DAY);
            Ok((seconds / 3600, seconds % 3600 / 60))
        };
        let berlin = "CET-1CEST,M3.5.0,M10.5.0/3";
        // 2026: summer time from 29 March 01:00 to 25 October 01:00 at Greenwich.
        assert_eq!(hour(berlin, utc(2026, 1, 15, 12, 0))?, (13, 0));
        assert_eq!(hour(berlin, utc(2026, 3, 29, 0, 59))?, (1, 59));
        assert_eq!(hour(berlin, utc(2026, 3, 29, 1, 0))?, (3, 0));
        assert_eq!(hour(berlin, utc(2026, 7, 1, 20, 30))?, (22, 30));
        assert_eq!(hour(berlin, utc(2026, 10, 25, 0, 59))?, (2, 59));
        assert_eq!(hour(berlin, utc(2026, 10, 25, 1, 0))?, (2, 0));
        assert_eq!(hour(berlin, utc(2026, 11, 10, 21, 0))?, (22, 0));
        // New York: from the second Sunday of March to the first of November (2026: 8 March, 1 November).
        for new_york in ["EST5EDT,M3.2.0,M11.1.0", "EST5EDT"] {
            assert_eq!(hour(new_york, utc(2026, 3, 8, 6, 59))?, (1, 59));
            assert_eq!(hour(new_york, utc(2026, 3, 8, 7, 0))?, (3, 0));
            assert_eq!(hour(new_york, utc(2026, 11, 1, 5, 59))?, (1, 59));
            assert_eq!(hour(new_york, utc(2026, 11, 1, 6, 0))?, (1, 0));
            assert_eq!(hour(new_york, utc(2028, 2, 29, 12, 0))?, (7, 0));
        }
        // Sydney: summer over the new year (2026: until 5 April, from 4 October).
        let sydney = "AEST-10AEDT,M10.1.0,M4.1.0/3";
        assert_eq!(hour(sydney, utc(2026, 1, 1, 0, 0))?, (11, 0));
        assert_eq!(hour(sydney, utc(2026, 4, 4, 15, 59))?, (2, 59));
        assert_eq!(hour(sydney, utc(2026, 4, 4, 16, 0))?, (2, 0));
        assert_eq!(hour(sydney, utc(2026, 7, 1, 0, 0))?, (10, 0));
        assert_eq!(hour(sydney, utc(2026, 10, 3, 16, 0))?, (3, 0));
        assert_eq!(hour(sydney, utc(2026, 12, 31, 23, 0))?, (10, 0));
        // No summer time; half hours; names in brackets.
        assert_eq!(hour("JST-9", utc(2026, 6, 1, 0, 0))?, (9, 0));
        assert_eq!(hour("IST-5:30", utc(2026, 6, 1, 0, 0))?, (5, 30));
        assert_eq!(hour("<-03>3", utc(2026, 6, 1, 0, 0))?, (21, 0));
        assert_eq!(hour("<+0330>-3:30", utc(2026, 6, 1, 0, 0))?, (3, 30));
        assert_eq!(hour("UTC0", utc(2026, 6, 1, 7, 15))?, (7, 15));
        assert_eq!(hour_of(utc(2026, 6, 1, 7, 15), 5 * 3600 + 1800), 12.75);
        assert_eq!(hour_of(utc(2026, 6, 1, 1, 0), -7200), 23.0);
        // Days by number: summer from day 60 (1 March, leap year or not) to day 300 by `J`.
        let numbered = "AAA-1BBB,J60/0,J300/0";
        assert_eq!(hour(numbered, utc(2028, 2, 29, 12, 0))?, (13, 0));
        assert_eq!(hour(numbered, utc(2028, 3, 1, 12, 0))?, (14, 0));
        assert_eq!(hour(numbered, utc(2026, 3, 1, 12, 0))?, (14, 0));
        for bad in [
            "",
            "X",
            "CET",
            "CET-1CEST,M13.1.0,M10.5.0",
            "CET-1CEST,M3.5.0",
            "UTC0 ",
        ] {
            assert!(Rule::parse(bad).is_none(), "{bad:?} was read");
        }
        Ok(())
    }

    /// A zone file as `zic` writes it, with the given changes (and the first table left empty).
    fn file(version: u8, changes: &[(i64, u8)], east: &[i32], rule: &str) -> Vec<u8> {
        let header = |time: usize, kinds: usize| {
            let mut h = b"TZif".to_vec();
            h.push(version);
            h.extend([0; 15]);
            for n in [0, 0, 0, time, kinds, 4] {
                h.extend((n as i32).to_be_bytes());
            }
            h
        };
        let kinds = |out: &mut Vec<u8>| {
            for e in east {
                out.extend(e.to_be_bytes());
                out.extend([0, 0]);
            }
            out.extend(b"LMT\0");
        };
        let mut out = Vec::new();
        if version == b'2' {
            // A first table of one kind and no changes, to be skipped.
            out.extend(header(0, east.len()));
            kinds(&mut out);
        }
        out.extend(header(changes.len(), east.len()));
        for (at, _) in changes {
            if version == b'2' {
                out.extend(at.to_be_bytes());
            } else {
                out.extend((*at as i32).to_be_bytes());
            }
        }
        out.extend(changes.iter().map(|(_, kind)| *kind));
        kinds(&mut out);
        if version == b'2' {
            out.extend(format!("\n{rule}\n").bytes());
        }
        out
    }

    /// A zone file's changes are kept to, and after its last one its
    /// last line's rule; a file cut short or not a zone file is not read.
    #[test]
    fn a_zone_file_gives_its_changes_and_then_its_rule() -> Result<(), String> {
        let changes = [
            (utc(1980, 4, 6, 1, 0), 2),
            (utc(1980, 9, 28, 1, 0), 1),
            (utc(1996, 10, 27, 1, 0), 1),
        ];
        let east = [3208, 3600, 7200];
        for version in [0, b'2'] {
            let bytes = file(version, &changes, &east, "CET-1CEST,M3.5.0,M10.5.0/3");
            let zone = Zone::read(&bytes).ok_or("the file is not read")?;
            assert_eq!(zone.east(utc(1900, 1, 1, 0, 0)), 3208);
            assert_eq!(zone.east(utc(1980, 4, 6, 0, 59)), 3208);
            assert_eq!(zone.east(utc(1980, 4, 6, 1, 0)), 7200);
            assert_eq!(zone.east(utc(1980, 12, 1, 0, 0)), 3600);
            // After the last change: the rule, where the file has one.
            let summer = zone.east(utc(2026, 7, 1, 0, 0));
            assert_eq!(summer, if version == 0 { 3600 } else { 7200 });
            assert_eq!(zone.east(utc(2026, 11, 10, 0, 0)), 3600);
            for cut in [0, 3, 20, 44, bytes.len() / 2] {
                assert!(Zone::read(bytes.get(..cut).unwrap_or_default()).is_none());
            }
        }
        assert!(
            Zone::read(b"not a zone file at all, though long enough to hold a header").is_none()
        );
        // A file whose header counts more than it holds (two thousand
        // million changes) is refused before room is made for them: its
        // table is not read. (A header is 44 bytes, its count of changes
        // 32 in; the second header follows the first table: no changes,
        // the kinds of 6 bytes, 4 of names.)
        for version in [0, b'2'] {
            let mut huge = file(version, &changes, &east, "UTC0");
            let second = if version == 0 {
                0
            } else {
                44 + 6 * east.len() + 4
            };
            huge.get_mut(second + 32..second + 36)
                .ok_or("too short")?
                .copy_from_slice(&i32::MAX.to_be_bytes());
            let mut b = Bytes(huge.get(second..).unwrap_or_default());
            let (_, counts) = header(&mut b).ok_or("no header")?;
            assert_eq!(counts[3], i32::MAX as usize);
            assert!(table(&mut b, counts, version != 0).is_none());
            assert!(Zone::read(&huge).is_none());
        }
        // A file with no changes at all: its only kind, or its rule.
        let fixed = Zone::read(&file(0, &[], &[-18_000], "")).ok_or("not read")?;
        assert_eq!(fixed.east(0), -18_000);
        Ok(())
    }
}
