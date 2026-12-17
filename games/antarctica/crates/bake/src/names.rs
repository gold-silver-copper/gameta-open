//! Place names from the SCAR Composite Gazetteer of Antarctica.

use std::collections::HashMap;

/// The gazetteer's CSV as `names.tsv`: one line per place (`scar_common_id`),
/// deleted names left out. Of the names countries gave a place, the one kept
/// is an English-language gazetteer's (the United States', the United
/// Kingdom's, New Zealand's, Australia's, in that order), else one in plain
/// letters (the game's font draws ASCII), else one with a feature type, else
/// the first.
pub fn tsv(csv: &str) -> Result<(String, usize), String> {
    let mut rows = records(csv).into_iter();
    let header = rows.next().ok_or("the gazetteer is empty")?;
    let col = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("the gazetteer has no column {name} (it has {header:?})"))
    };
    let [name, country, lat, lon, alt, kind, id, deleted] = [
        "place_name_mapping",
        "country_name",
        "latitude",
        "longitude",
        "altitude",
        "feature_type_name",
        "scar_common_id",
        "is_deleted",
    ]
    .map(col);
    let (name, country, lat, lon, alt, kind, id, deleted) =
        (name?, country?, lat?, lon?, alt?, kind?, id?, deleted?);
    let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    // Every row of each place, in the order places first appear.
    let mut order: Vec<String> = Vec::new();
    let mut of: HashMap<String, Vec<(usize, Vec<String>)>> = HashMap::new();
    for (k, r) in rows.enumerate() {
        if cell(&r, deleted).starts_with(['Y', 'y']) {
            continue;
        }
        let key = cell(&r, id).to_string();
        if !of.contains_key(&key) {
            order.push(key.clone());
        }
        of.entry(key).or_default().push((k, r));
    }
    const ENGLISH: [&str; 4] = [
        "United States of America",
        "United Kingdom",
        "New Zealand",
        "Australia",
    ];
    let mut out = String::from("name\tlat\tlon\taltitude\tfeature_type_name\n");
    let mut places = 0;
    for key in order {
        let Some(rows) = of.get(&key) else { continue };
        let rank = |r: &Vec<String>| {
            let f = |c: usize| cell(r, c);
            let english = ENGLISH
                .iter()
                .position(|c| *c == f(country))
                .unwrap_or(ENGLISH.len());
            (english, !f(name).is_ascii(), f(kind).trim().is_empty())
        };
        let Some((k, r)) = rows.iter().min_by_key(|(k, r)| (rank(r), *k)) else {
            continue;
        };
        let number = |row: &Vec<String>, at: usize, c: usize| -> Result<String, String> {
            let s = cell(row, c).trim();
            if s.is_empty() {
                return Ok(String::new());
            }
            s.parse::<f64>()
                .map(|_| s.to_string())
                .map_err(|e| format!("gazetteer row {}: {s:?}: {e}", at + 2))
        };
        // The name and position from the entry chosen above, unless it gives
        // the position only in whole degrees (Dome Argus's US entry, 73 km
        // off its top): then the entry that gives it most finely. Digits are
        // not precision (77 deg 31 min is 77.5166667 or 77.51666667), so a
        // position is only judged whole degrees or not.
        let fraction = |row: &Vec<String>, c: usize| {
            let frac = cell(row, c)
                .trim()
                .split_once('.')
                .map_or("", |(_, frac)| frac);
            frac.trim_end_matches('0').len()
        };
        let whole = |row: &Vec<String>| fraction(row, lat) + fraction(row, lon) == 0;
        let decimals = |row: &Vec<String>| {
            let given = [lat, lon].iter().all(|&c| !cell(row, c).trim().is_empty());
            given.then(|| fraction(row, lat) + fraction(row, lon))
        };
        let chosen = decimals(r).filter(|_| !whole(r)).map(|_| (*k, r));
        let Some((pk, pr)) = chosen.or_else(|| {
            rows.iter()
                .filter_map(|(k, r)| decimals(r).map(|d| (d, k, r)))
                .max_by_key(|(d, k, _)| (*d, std::cmp::Reverse(**k)))
                .map(|(_, k, r)| (*k, r))
        }) else {
            return Err(format!("gazetteer row {}: no latitude or longitude", k + 2));
        };
        let (la, lo) = (number(pr, pk, lat)?, number(pr, pk, lon)?);
        let height = match number(pr, pk, alt)? {
            h if h.is_empty() => number(r, *k, alt)?,
            h => h,
        };
        out.push_str(&format!(
            "{}\t{la}\t{lo}\t{height}\t{}\n",
            clean(cell(r, name)),
            clean(cell(r, kind))
        ));
        places += 1;
    }
    Ok((out, places))
}

/// Field `c` of a record; empty where the record has none.
fn cell(row: &[String], c: usize) -> &str {
    row.get(c).map_or("", String::as_str)
}

/// CSV records: commas between fields, double quotes around fields that
/// hold commas, quotes (doubled) or line breaks.
fn records(csv: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let (mut row, mut field) = (Vec::new(), String::new());
    let (mut quoted, mut chars) = (false, csv.chars().peekable());
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                out.push(std::mem::take(&mut row));
            }
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        out.push(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_the_names_countries_give_a_place_the_english_one_is_kept() -> Result<(), String> {
        let csv = "place_name_mapping,country_name,latitude,longitude,altitude,feature_type_name,scar_common_id,is_deleted\n\
                   \"Sur, Polo\",Chile,-90,0,,Pole,1,N\n\
                   Antártica,Argentina,-90,0,,,1,N\n\
                   South Pole,United States of America,-90,0,2835,Pole,1,N\n\
                   \"Paraíso, Bahía\",Argentina,-64.85,-62.9,,Bay,2,N\n\
                   Paradise Harbour,Bulgaria,-64.85,-62.9,,Bay,2,N\n";
        let (tsv, n) = tsv(csv)?;
        assert_eq!(n, 2);
        let names: Vec<&str> = tsv
            .lines()
            .skip(1)
            .filter_map(|l| l.split('\t').next())
            .collect();
        // The English-language gazetteers first; else a name in plain letters.
        assert_eq!(names, ["South Pole", "Paradise Harbour"]);
        Ok(())
    }

    #[test]
    fn a_position_in_minutes_is_kept_though_another_has_more_digits() -> Result<(), String> {
        // 77 deg 31 min written to 7 decimals by one country and to 8 (a
        // repeating 6) by another, which puts the cape 11 km away: the chosen
        // entry's own position stays, as it is not given in whole degrees.
        let csv = "place_name_mapping,country_name,latitude,longitude,altitude,feature_type_name,scar_common_id,is_deleted\n\
                   Cabo Crozier,Chile,-77.51666667,169.26666667,,Cape,7,N\n\
                   Cape Crozier,United States of America,-77.5166667,169.4,,Cape,7,N\n";
        let (tsv, _) = tsv(csv)?;
        let row: Vec<&str> = tsv.lines().nth(1).ok_or("no row")?.split('\t').collect();
        assert_eq!(row, ["Cape Crozier", "-77.5166667", "169.4", "", "Cape"]);
        Ok(())
    }

    #[test]
    fn the_position_kept_is_the_most_precise_any_country_gave() -> Result<(), String> {
        // The US entry for Dome Argus gives whole degrees (81 S 77 E, 73 km
        // off); Australia's gives the dome's top to a hundredth.
        let csv = "place_name_mapping,country_name,latitude,longitude,altitude,feature_type_name,scar_common_id,is_deleted\n\
                   Dome Argus,Australia,-80.35,77.4,4090,Dome,501,N\n\
                   Dome Argus,United States of America,-81,77,4000,Dome,501,N\n";
        let (tsv, _) = tsv(csv)?;
        let row: Vec<&str> = tsv.lines().nth(1).ok_or("no row")?.split('\t').collect();
        assert_eq!(row, ["Dome Argus", "-80.35", "77.4", "4090", "Dome"]);
        Ok(())
    }
}
