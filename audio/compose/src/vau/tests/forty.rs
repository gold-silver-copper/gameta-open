//! What the first songs of every genre are asked. Each is written and played
//! once, and every law is handed all of them; all that is wrong with a genre is
//! told at once, so that no fault hides another.

use super::heard::{self, Heard, Of};
use super::*;
use crate::vau::facts::{Facts, facts};
use std::collections::{BTreeMap, BTreeSet};

/// A song, and all that more than one law reads of it.
struct One {
    p: Piece,
    /// Its page, read.
    trees: Vec<read::Node>,
    /// The same, each player on the instrument their book hired them with.
    hired: Vec<read::Node>,
    heard: Heard,
    facts: Facts,
    shape: Vec<(String, Vec<String>)>,
}

impl One {
    fn of(genre: &str, n: u64) -> Self {
        Self::read(piece(genre, n).unwrap_or_else(|e| panic!("{e}")))
    }

    fn read(p: Piece) -> Self {
        let trees = read("page", &p.page).unwrap();
        let hired = as_hired(&p.page);
        let heard = Heard::read(p.page.clone());
        Self {
            facts: facts("page", &p.page, books).unwrap(),
            shape: shape_of(&heard.song, &trees, &heard.scenes),
            p,
            trees,
            hired,
            heard,
        }
    }

    fn song(&self) -> &[read::Node] {
        let song = self.trees.iter().find(|t| t.head() == Some("song"));
        song.unwrap().list().unwrap()
    }

    /// Its players as the page has them: name, instrument, and how they are set.
    fn players(&self) -> impl Iterator<Item = &[read::Node]> {
        let song = self.hired.iter().find(|t| t.head() == Some("song"));
        let lines = song.unwrap().list().unwrap();
        let all = lines.iter().find(|l| l.head() == Some("players"));
        all.unwrap().list().unwrap()[1..]
            .iter()
            .map(|p| p.list().unwrap())
    }

    fn odd(&self) -> bool {
        self.p.page.contains("(meter ") && !self.p.page.contains("(meter 1)")
    }
}

/// What is wrong with a genre, of its first forty songs, and of sixty.
type Law = fn(&str, &[One], &[One]) -> Vec<String>;

const LAWS: &[Law] = &[
    |_, all, _| each(all, |s| scenes_astray(&s.p.page)),
    |_, all, _| each(all, not_as_written_out),
    |_, all, _| {
        each(all, |s| {
            (written_again(s)).then(|| "is another when written again".into())
        })
    },
    |_, all, _| each(all, lit_astray),
    |_, all, _| each(all, in_two_chairs),
    |_, all, _| each(all, too_long_or_short),
    |_, all, _| each(all, too_full_or_too_new),
    |_, all, _| each(&all[..12], left_unplayed),
    |_, _, all| {
        each(all, |s| {
            s.odd()
                .then(|| lost_past_the_bar(&s.p, s.heard.song.meter.to_f64()))?
        })
    },
    |_, _, all| each(all, silent),
    |_, _, all| each(all, an_empty_room),
    begin_and_end,
    bands,
    peaks,
    tunes,
    chords,
    goes_away,
    forms,
    names,
    metres,
    beats,
    drops,
];

/// What one song at a time is asked.
fn each(all: &[One], wrong: impl Fn(&One) -> Option<String>) -> Vec<String> {
    let said = |s: &One| wrong(s).map(|w| format!("{}: {w}", s.p.number));
    all.iter().filter_map(said).collect()
}

fn asked(genre: &str) {
    let sixty: Vec<One> = (0..60).map(|n| One::of(genre, n)).collect();
    let laws = LAWS.iter();
    let wrong: Vec<_> = laws
        .flat_map(|law| law(genre, &sixty[..40], &sixty))
        .collect();
    assert!(wrong.is_empty(), "{genre}: {wrong:#?}");
}

macro_rules! genres {
    ($($name:ident $genre:literal)*) => {
        $(#[test] fn $name() { asked($genre); })*

        #[test]
        fn no_genre_is_left_out() {
            assert!(GENRES.iter().all(|g| [$($genre),*].contains(g)));
        }
    };
}

genres! {
    breakcore "breakcore"
    trap "trap"
    dubstep "dubstep"
    thall "thall"
    black_metal "black metal"
    dungeon_synth "dungeon synth"
    baroque "baroque"
    living "living"
    witch_house "witch house"
}

// ---- One song at a time ----

/// Written out where they are played, its sections are the very same.
fn not_as_written_out(s: &One) -> Option<String> {
    let sections = s.song().iter().filter(|n| n.head() == Some("section"));
    let written: Vec<_> = sections.cloned().collect();
    let (asked, whole) = asked_for(&s.p.page);
    if !whole || asked.len() != written.len() {
        return None;
    }
    let is = |(s, w): (&Scene, &read::Node)| {
        let l = w.list().unwrap();
        s.written == *w
            && (beats_in(&l[1]), l[2].to_string()) == (s.bars, s.role.clone())
            && (beats_in(&l[3]), &l[4..]) == (s.heat, &s.lines[..])
    };
    let played = &s.heard.scenes;
    let same = played.len() == written.len() && played.iter().zip(&written).all(is);
    (!same).then(|| "what is played is not what is written out".into())
}

fn written_again(s: &One) -> bool {
    piece(s.p.genre, s.p.number).unwrap().score != s.p.score
}

fn lit_astray(s: &One) -> Option<String> {
    let end = s.p.score.chart.end.to_f64();
    let astray = |l: &&super::super::Lit| {
        // (What stands in a version of a phrase has its place in that text.)
        let text = l
            .version
            .map_or(&s.p.page, |v| &s.p.versions[v as usize].text);
        let line = text.lines().nth(l.line as usize - 1).unwrap();
        let c = line.chars().nth(l.col as usize - 1);
        l.from < 0.0 || l.to > end + 1e-9 || c.is_none_or(char::is_whitespace)
    };
    if !s.p.lit.iter().any(|l| l.who.is_some()) {
        return Some("nobody is lit".into());
    }
    s.p.lit.iter().find(astray).map(|l| format!("{l:?}"))
}

fn in_two_chairs(s: &One) -> Option<String> {
    let mut seen = BTreeSet::new();
    let twice = |w: &String| {
        !["tr808", "tr909", "kit"].contains(&&**w)
            && !w.ends_with("-kit")
            && !seen.insert(w.clone())
    };
    let twice = s.players().map(|p| p[1].to_string()).find(twice);
    twice.map(|w| format!("{w} sits in two chairs"))
}

fn too_long_or_short(s: &One) -> Option<String> {
    let long = s.p.score.chart.end.to_f64() * 240.0 / s.p.score.chart.bpm.get();
    (!(85.0..=230.0).contains(&long)).then(|| format!("{long:.0} s"))
}

/// Six in a quiet place at the most; and nobody sings something new for the
/// first time in a rise full of others.
fn too_full_or_too_new(s: &One) -> Option<String> {
    let mut seen = BTreeSet::new();
    for part in &s.facts.sections {
        let (role, many) = (part.role.as_str(), part.lines.len());
        if matches!(role, "quiet" | "still") && many > 6 {
            return Some(format!("bar {}: {many} in a quiet place", part.from + 1));
        }
        for l in part
            .lines
            .iter()
            .filter(|l| matches!(l.who.as_str(), "lead" | "bow"))
        {
            if l.phrase.as_ref().is_some_and(|p| seen.insert(p)) && role == "rise" && many > 3 {
                return Some(format!(
                    "bar {}: {} is new in a rise",
                    part.from + 1,
                    l.said
                ));
            }
        }
    }
    None
}

fn left_unplayed(s: &One) -> Option<String> {
    let (_, said) = score("page", &s.p.page, books).unwrap();
    let much = |s: &String| {
        let numbers: Vec<usize> = s.split(' ').filter_map(|w| w.parse().ok()).collect();
        s.contains("could not play") && numbers[0] * 12 > numbers[1]
    };
    said.into_iter().find(much)
}

fn silent(s: &One) -> Option<String> {
    let all = named_and_silent_in(&s.heard.song, &s.trees, &s.facts, &s.heard.scenes);
    (!all.is_empty()).then(|| all.join("; "))
}

/// A rise lands where it is written to, and somebody is always there.
fn an_empty_room(s: &One) -> Option<String> {
    s.heard.scenes.iter().find_map(|x| {
        let lines: Vec<String> = x.lines.iter().map(ToString::to_string).collect();
        let sound = lines.iter().filter(|l| gives_something(l));
        let sound: Vec<_> = sound.collect();
        let rests = !sound.is_empty() && sound.iter().all(|l| l.contains("(rest "));
        let lands = |l: &&String| (1..=8).any(|k| l.contains(&format!("(last {k} (rise {k}))")));
        let astray = lines
            .iter()
            .filter(|l| l.contains("(rise "))
            .find(|l| !lands(l));
        let empty = (sound.len() <= 2 && rests).then(|| format!("{sound:?} is nobody"));
        empty.or_else(|| astray.map(|l| format!("{l} lands nowhere")))
    })
}

/// Whether a line of a section is somebody's.
fn gives_something(line: &str) -> bool {
    let nobody = ["(breath", "(out", "(over"]
        .iter()
        .any(|w| line.starts_with(w));
    !nobody && !edits(line)
}

// ---- How breakcore begins ----

/// A beginning: whose it is, who is there, with what, for how many bars, and whether
/// it is heard from far off or through a wall.
#[derive(Clone)]
struct Beginning {
    world: String,
    who: String,
    with: String,
    bars: i64,
    dark: bool,
}

impl Beginning {
    fn of(number: u64) -> Self {
        let page = super::super::page("breakcore", number).unwrap();
        let word = |after: &str| -> Option<String> {
            let rest = page.split_once(after)?.1;
            let word = rest.split_whitespace().next()?;
            Some(word.trim_matches(['(', ')']).to_owned())
        };
        let band = page.split_once("(players").unwrap().1;
        let plays = |chair: &str| -> String {
            let said = band.split_once(&format!("({chair} ")).unwrap().1;
            let said = said.split_whitespace().next().unwrap();
            let said = said.trim_matches(['(', ')']);
            // (A sound of their own is a phrase, and its first word is who they are.)
            match said.starts_with("sound-of-") {
                true => word(&format!("(phrase {said}")).unwrap(),
                false => said.to_owned(),
            }
        };
        let first = &scenes(&page)[0];
        let there = first
            .lines
            .iter()
            .filter(|l| gives_something(&l.to_string()));
        let who: BTreeSet<&str> = there.clone().filter_map(Node::head).collect();
        let with: Vec<String> = who.iter().map(|w| plays(w)).collect();
        let far = |l: &Node| {
            ["(dark ", "(far "]
                .iter()
                .any(|w| l.to_string().contains(w))
        };
        Self {
            world: word("(style ").unwrap(),
            who: who.into_iter().collect::<Vec<_>>().join(" "),
            with: with.join(" "),
            bars: first.bars as i64,
            dark: there.clone().any(far),
        }
    }
}

/// What is too much alike in how these songs begin, in the order a station has them.
/// Breakcore holds its drop back: of eight pairs a listener took the quiet beginning in
/// seven. So its beginnings are not asked to be hot, but to differ: in who opens, how
/// long, how dark, and how many are there.
fn beginnings_alike(songs: &[Beginning]) -> Vec<String> {
    let mut wrong = Vec::new();
    let of = songs.len();
    let how_many = |s: &Beginning| s.who.split(' ').count();
    let kinds = songs.iter().map(|s| (&s.with, s.bars, s.dark, how_many(s)));
    let kinds = kinds.collect::<BTreeSet<_>>().len();
    if kinds * 200 < LEAST_BEGINNINGS * of {
        wrong.push(format!("{kinds} kinds of beginning in {of} songs"));
    }
    let mut worlds: BTreeMap<&str, BTreeSet<_>> = BTreeMap::new();
    let mut bands: BTreeMap<&str, usize> = BTreeMap::new();
    for s in songs {
        worlds
            .entry(&s.world)
            .or_default()
            .insert((&s.who, s.bars, s.dark));
        *bands.entry(&s.who).or_default() += 1;
    }
    for (world, ways) in worlds.iter().filter(|w| w.1.len() < 3) {
        wrong.push(format!("{world} begins in {} ways: {ways:?}", ways.len()));
    }
    for (who, n) in bands.iter().filter(|b| b.1 * 5 >= of) {
        wrong.push(format!("{who} begin {n} of {of}"));
    }
    let again = songs
        .windows(2)
        .filter(|w| w[0].who == w[1].who && w[0].bars == w[1].bars);
    let again = again.count();
    if again * 20 > of {
        wrong.push(format!("{again} of {of} begin as the one before"));
    }
    wrong
}

/// Different beginnings in two hundred songs, at the least.
const LEAST_BEGINNINGS: usize = 120;

#[test]
fn breakcore_begins_in_many_ways() {
    let songs: Vec<Beginning> = (0..200).map(Beginning::of).collect();
    assert_eq!(beginnings_alike(&songs), Vec::<String>::new());
    let caught = |songs: &[Beginning], what: &str| {
        let said = beginnings_alike(songs);
        assert!(said.iter().any(|w| w.contains(what)), "{what}: {said:?}");
    };
    // (Planted: all begin as the first of them does; a world that always begins as its
    // first song does; one band for every third song; and the songs in the order of how
    // they begin.)
    let all_alike = vec![songs[0].clone(); songs.len()];
    for what in [
        " kinds of beginning",
        "begins in 1 ways",
        " begin 200 of 200",
        "as the one before",
    ] {
        caught(&all_alike, what);
    }
    let mut one_way = songs.clone();
    let first = songs.iter().find(|s| s.world == "mashcore").unwrap();
    for s in one_way.iter_mut().filter(|s| s.world == "mashcore") {
        *s = first.clone();
    }
    caught(&one_way, "mashcore begins in 1 ways");
    let mut one_band = songs.clone();
    for s in one_band.iter_mut().step_by(3) {
        "drums lead".clone_into(&mut s.who);
    }
    caught(&one_band, "drums lead begin");
    let mut sorted = songs;
    sorted.sort_by(|a, b| (&a.who, a.bars).cmp(&(&b.who, b.bars)));
    caught(&sorted, "begin as the one before");
}

// ---- All of a genre ----

fn begin_and_end(genre: &str, _: &[One], all: &[One]) -> Vec<String> {
    // (A fugue begins with one voice and ends with all, every time.)
    if genre == "baroque" {
        return Vec::new();
    }
    let asked = asked_how_it_ends(genre);
    let more = (all.len() as u64..asked).map(|n| scenes(&super::super::page(genre, n).unwrap()));
    let more: Vec<_> = more.collect();
    let songs = all.iter().take(asked as usize).map(|s| &s.heard.scenes);
    let songs: Vec<&Vec<Scene>> = songs.chain(&more).collect();
    let end = |s: &Scene| {
        let who = s.lines.iter().map(ToString::to_string);
        let who = who.filter(|l| gives_something(l) && !l.contains("(silence"));
        ((s.heat * 100.0) as i64, who.count())
    };
    let first = songs.iter().map(|s| end(&s[0])).collect::<Vec<_>>();
    let last = songs
        .iter()
        .map(|s| end(&s[s.len() - 1]))
        .collect::<Vec<_>>();
    let mut wrong = Vec::new();
    for (what, ends) in [("begin", first), ("end", last)] {
        let (alone, of) = (ends.iter().filter(|e| e.1 == 1).count(), ends.len());
        let hot = ends.iter().filter(|e| e.0 >= 62).count();
        let heats: BTreeSet<i64> = ends.iter().map(|e| e.0).collect();
        // (A deathcore song ends in its slam.)
        let most = if genre == "thall" { 26 } else { 18 };
        // (Five times the songs have not five times the heats: sets of forty had
        // 18 to 25, the two hundred 39 and 48. Twelve is three in five of the 20 a
        // set of forty ends with, and 24 three in five of 39.)
        let least = if of == 200 { 24 } else { 12 };
        // (How breakcore begins is not asked by its heat: see `beginnings_alike`.)
        let by_heat = genre != "breakcore" || what != "begin";
        let warm = a_share(hot, of, 3, most) && heats.len() >= least;
        if by_heat && !warm || !some_alone(alone, of) {
            wrong.push(format!(
                "{what}: {hot} hot and {alone} alone of {of}, {heats:?}"
            ));
        }
    }
    wrong
}

/// A band is not the last one, it rarely sings, and there are a few of them.
fn bands(_: &str, all: &[One], _: &[One]) -> Vec<String> {
    const VOICES: [&str; 8] = [
        "dark-choir",
        "choir",
        "choir-pads",
        "monks",
        "chant",
        "witch-voice",
        "howl",
        "diva",
    ];
    let told = |s: &One| -> Vec<String> {
        let whole = |p: &[read::Node]| p.iter().map(ToString::to_string).collect::<Vec<_>>();
        s.players().map(|p| whole(p).join(" ")).collect()
    };
    let bands: Vec<Vec<String>> = all.iter().map(told).collect();
    let mut wrong = Vec::new();
    for (n, w) in bands.windows(2).enumerate() {
        if 2 * w[0].iter().filter(|p| w[1].contains(p)).count() > w[0].len() {
            wrong.push(format!("{n}: half of its band is the next one's"));
        }
    }
    let sings = |s: &&One| s.players().any(|p| VOICES.contains(&&*p[1].to_string()));
    let sung = all.iter().filter(sings).count();
    let who = |s: &One| -> BTreeSet<String> {
        let lines = s.facts.sections.iter().flat_map(|x| &x.lines);
        lines.map(|l| l.who.clone()).collect()
    };
    let unlike = all.iter().map(who).collect::<BTreeSet<_>>().len();
    if sung > 12 || unlike < 3 {
        wrong.push(format!("{sung} of 40 sing, in {unlike} bands"));
    }
    wrong
}

/// Peaks, and the way into them, are not all alike.
fn peaks(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let (mut full, mut whole, mut small) = (0, 0, 0);
    let (mut into, mut stopped, mut partly) = (0, 0, 0);
    for s in all {
        let most = s.shape.iter().map(|x| x.1.len()).max().unwrap();
        for (k, x) in s.heard.scenes.iter().enumerate() {
            if x.role == "full" {
                full += 1;
                whole += usize::from(s.shape[k].1.len() == most);
                small += usize::from(s.shape[k].1.len() + 2 <= most);
            }
            if s.heard
                .scenes
                .get(k + 1)
                .is_some_and(|y| y.heat - x.heat > 0.12)
            {
                let has = |head| usize::from(x.lines.iter().any(|y| y.head() == Some(head)));
                into += 1;
                // (Said in the scene, or in its seam: a stop leaves somebody or not.)
                let seam = super::seams::seam_before(&s.p.page, k + 1).unwrap_or_default();
                let left = seam.split("(stop-short ").skip(1);
                let left: Vec<bool> = left
                    .map(|w| w.split(')').next().is_some_and(|w| w.contains(' ')))
                    .collect();
                let early = seam.contains("(leaves-early ") || left.contains(&true);
                stopped += has("breath").max(usize::from(left.contains(&false)));
                partly += has("out").max(usize::from(early));
            }
        }
    }
    // (Without its guitars, its low end and its drums thall is not thall: there is
    // little to leave out; a band that is small already has fewer to spare; and
    // five players in a crypt all play in its vault.)
    let spares = matches!(genre, "thall" | "dungeon synth" | "baroque") || 10 * small > full;
    let some_are_not = genre == "dungeon synth" || 10 * whole < 7 * full;
    if spares && some_are_not && 3 * stopped < into && 10 * partly > into {
        return Vec::new();
    }
    vec![format!(
        "{full} peaks, {whole} whole, {small} small; into {into}, {stopped} stop, {partly} partly"
    )]
}

/// As it is played, a quarter of a song's big scenes say its tune, at least half
/// of it as it was first said; and a genre keeps what it is made of.
fn tunes(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let mut wrong = each(all, |s| {
        let [_, says, of] = heard::says_its_tune(&s.heard);
        let (walls, full) = heard::walls(&s.heard);
        let low = if genre == "thall" {
            heard::as_one(&s.heard, "bass", "sub")
        } else {
            1.0
        };
        if matches!(genre, "thall" | "black metal") && walls + 1 < full {
            return Some(format!("guitars in {walls} of {full}"));
        }
        if low < 0.95 {
            return Some(format!("the low end is one in {low:.2}"));
        }
        (says < 1 || 4 * says < of).then(|| format!("the tune in {says} of {of}"))
    });
    let sung = all
        .iter()
        .filter(|s| heard::a_guitar_sings(&s.heard))
        .count();
    // (Nor does every one that picks the tune pick it long enough to be told.)
    if genre == "black metal" && sung < 30 {
        wrong.push(format!("a guitar is heard to sing in {sung} of 40"));
    }
    wrong
}

fn chords(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    // (A fugue stands on its subject, a concerto on its ritornello.)
    if genre == "baroque" {
        return Vec::new();
    }
    let loops = all
        .iter()
        .map(|s| s.heard.home().iter().map(ToString::to_string).collect());
    alike_in_chords(genre, "heard", &loops.collect::<Vec<_>>())
}

/// It goes somewhere else, and mostly comes back.
fn goes_away(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let count = |is: fn(&Heard) -> bool| all.iter().filter(|s| is(&s.heard)).count();
    let (gone, home) = (count(|h| h.goes().0), count(|h| h.goes().1));
    // (Any song may end at home; not more than half of them elsewhere.)
    let away = count(heard::ends_away);
    // (Of 200 songs of breakcore six began elsewhere, of witch house four: a new
    // set of dice has more than this by chance once in seventy times or less.)
    let begins = count(|h| heard::begins_at_home(h) == Some(false));
    let begins = if matches!(genre, "breakcore" | "witch house") {
        begins
    } else {
        0
    };
    if gone >= 36 && home >= 20 && away <= 20 && begins <= 4 {
        return Vec::new();
    }
    vec![format!(
        "{gone} go, {home} come back, {away} end and {begins} begin away"
    )]
}

fn forms(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let mut wrong = each(all, |x| {
        let s = &x.shape;
        // Every switch changes the band, unless all of it plays. (Now and then it
        // goes on as it was. Where a style has scenes of its own nearly all of its
        // band may play in each, and what they play is what changes.)
        let every: BTreeSet<&String> = s.iter().flat_map(|x| &x.1).collect();
        let same = |w: &&[(String, Vec<String>)]| {
            w[0].1 == w[1].1 && !every.iter().all(|p| w[0].1.contains(p))
        };
        let goes_on = if matches!(genre, "trap" | "dubstep" | "breakcore") {
            s.windows(2).filter(same).count()
        } else {
            // (Its lines may be the same words, and what they say not.)
            x.heard.goes_on()
        };
        let fits = (4..=30).contains(&s.len()) && goes_on * 5 <= s.len();
        (!fits).then(|| format!("{goes_on} of {} scenes go on as they were", s.len()))
    });
    // (A style with a few forms of its own deals one again now and then.)
    let unlike = all.iter().map(|s| &s.shape).collect::<BTreeSet<_>>().len();
    if unlike < if genre == "baroque" { 20 } else { 36 } {
        wrong.push(format!("{unlike} forms in 40 songs"));
    }
    wrong
}

/// No two songs near each other share a name, nor two neighbours their lines.
fn names(_: &str, all: &[One], sixty: &[One]) -> Vec<String> {
    let names: BTreeSet<&String> = sixty.iter().map(|s| &s.p.name).collect();
    let mut wrong = Vec::new();
    if names.len() < sixty.len() {
        wrong.push(format!("{} names for {} songs", names.len(), sixty.len()));
    }
    let lines = |s: &One| -> Vec<String> {
        let all = s.p.page.lines().map(|l| l.trim().to_owned());
        all.filter(|l| l.len() > 12).collect()
    };
    for w in all[..13].windows(2) {
        let (a, b) = (lines(&w[0]), lines(&w[1]));
        let same = a.iter().filter(|l| b.contains(l)).count();
        if same * 100 >= a.len() * 62 {
            wrong.push(format!(
                "{}: {same} of {} lines are the next one's",
                w[0].p.number,
                a.len()
            ));
        }
    }
    wrong
}

fn metres(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let (least, most) = match genre {
        "dungeon synth" => (6, 24),
        "black metal" | "thall" => (4, 20),
        "breakcore" => (2, 14),
        "trap" => (0, 0),
        _ => (0, 40),
    };
    let odd = all.iter().filter(|s| s.odd()).count();
    let wrong = !(least..=most).contains(&odd);
    wrong
        .then(|| format!("{odd} of 40 are not in four"))
        .into_iter()
        .collect()
}

/// What so many of the songs have of their own.
fn beats(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let least = match genre {
        "breakcore" | "dubstep" => [(Sound::Kick, 30), (Sound::Snare, 20)],
        "thall" => [(Sound::Kick, 18), (Sound::Snare, 0)],
        _ => return Vec::new(),
    };
    let heard: Vec<&Heard> = all.iter().map(|s| &s.heard).collect();
    // (The two bars a song's drummers play oftenest, one to a song.)
    let had = least.map(|(drum, least)| (drum, heard::beats_apart(&heard, drum), least));
    let few = had.iter().filter(|x| x.1 < x.2);
    few.map(|x| format!("{} main beats of the {:?}", x.1, x.0))
        .collect()
}

/// A drop is not the last song's; and in thall the feet follow the riff.
fn drops(genre: &str, all: &[One], _: &[One]) -> Vec<String> {
    let (by, least) = match genre {
        "dubstep" => (Of::Lows, 30),
        "breakcore" => (Of::Drums, 30),
        "black metal" => (Of::Guitars, 30),
        "thall" => (Of::Guitars, 36),
        _ => return Vec::new(),
    };
    let heard: Vec<&Heard> = all.iter().map(|s| &s.heard).collect();
    let mut wrong = Vec::new();
    let unlike = heard::drops_apart(&heard, by);
    if unlike < least {
        wrong.push(format!("{by:?}: {unlike} drops in 40 songs"));
    }
    if genre == "thall" {
        // (Of what is played in the big scenes, kicks fall while a stroke rings,
        // too, and in fills: half of them on a stroke, and under a fifth on another
        // song's.)
        let middle = |by: usize| {
            let on = |k: usize| heard::feet_on(heard[k], heard[(k + by) % 40]).unwrap();
            let mut on: Vec<f64> = (0..40).map(on).collect();
            on.sort_by(f64::total_cmp);
            on[20]
        };
        let (own, next) = (middle(0), middle(1));
        if own < 0.4 || own - next < 0.2 {
            wrong.push(format!(
                "{own:.2} of the kicks on its riff, {next:.2} on another's"
            ));
        }
    }
    wrong
}

// ---- That they catch what they are for ----

#[test]
fn one_song_forty_times_is_caught() {
    let same: Vec<One> = (0..60).map(|_| One::of("dubstep", 3)).collect();
    for law in [begin_and_end, bands, chords, forms, names, beats, drops] {
        assert!(!law("dubstep", &same[..40], &same).is_empty());
    }
    let in_four = metres("black metal", &same[..40], &same);
    assert_eq!(in_four.len(), 1, "{in_four:?}");
}

#[test]
fn a_song_with_one_fault_is_caught() {
    let tune =
        "(phrase theme (tune (1 1) (2 1) (3 1) (4 1))) (phrase stomp (grid (kick \"X---\")))";
    let planted = |players: &str, scenes: &str| {
        let song = format!("(song t (bpm 120) (key d minor) (players {players}) {scenes})");
        One::read(piece_of("trap", 0, format!("{tune} {song}")).unwrap())
    };
    let four = "(lead cello) (alto viola) (sub bassgtr) (keys grand)";
    let plays = |who: &str| -> String {
        who.split(' ')
            .map(|w| format!("({w} (loop theme)) "))
            .collect()
    };
    let is_sound = planted(
        four,
        &format!("(section 60 full 0.8 {})", plays("lead alto sub keys")),
    );
    for law in [
        in_two_chairs,
        too_long_or_short,
        too_full_or_too_new,
        silent,
        an_empty_room,
        lit_astray,
        not_as_written_out,
    ] {
        assert_eq!(law(&is_sound), None);
    }
    type Asks = fn(&One) -> Option<String>;
    let cases: [(Asks, &str, String, &str); 6] = [
        (
            in_two_chairs,
            "(lead cello) (alto cello)",
            format!("(section 4 full 0.8 {})", plays("lead alto")),
            "two chairs",
        ),
        (
            too_long_or_short,
            four,
            format!("(section 4 full 0.8 {})", plays("lead")),
            "8 s",
        ),
        (
            too_full_or_too_new,
            "(lead cello) (a viola) (b grand) (c bassgtr) (d clean) (e horn) (f flute)",
            format!("(section 4 quiet 0.8 {})", plays("lead a b c d e f")),
            "in a quiet place",
        ),
        (
            too_full_or_too_new,
            four,
            format!(
                "(section 4 rise 0.8 {}) (section 4 full 0.8 (lead theme))",
                plays("lead alto sub keys")
            ),
            "new in a rise",
        ),
        (
            silent,
            four,
            "(section 4 full 0.8 (lead (loop theme)) (alto (rest 4)))".into(),
            "alto",
        ),
        (
            an_empty_room,
            four,
            "(section 4 full 0.8 (lead (rest 4))) (section 4 full 0.8 (lead (loop theme)))".into(),
            "nobody",
        ),
    ];
    for (law, players, scenes, said) in cases {
        let found = law(&planted(players, &scenes));
        assert!(
            found.as_ref().is_some_and(|w| w.contains(said)),
            "{said}: {found:?}"
        );
    }
}

/// Whatever a page says, two at whole kits trade half bars.
#[test]
fn two_drummers_never_play_at_once() {
    let page = "(phrase stomp (grid (kick \"X---X---X---X---\")))
(song t (bpm 120) (key d minor) (players (drums kit) (other tight-kit))
(section 8 full 0.8 (drums stomp) (other stomp)))";
    let mut halves: BTreeMap<i64, BTreeSet<String>> = BTreeMap::new();
    for b in piece_of("trap", 0, page.into()).unwrap().beats {
        if b.what == Sound::Kick {
            halves
                .entry((2.0 * b.at + 1e-6) as i64)
                .or_default()
                .insert(b.who);
        }
    }
    assert!(halves.values().all(|who| who.len() == 1), "{halves:?}");
    let both: BTreeSet<_> = halves.values().flatten().collect();
    assert_eq!(both.len(), 2, "{halves:?}");
}

#[test]
fn scratch_beginnings() {
    let songs: Vec<Beginning> = (0..200).map(Beginning::of).collect();
    let count = |f: &dyn Fn(&Beginning) -> String| songs.iter().map(f).collect::<BTreeSet<_>>().len();
    println!("BEGIN kinds {} openers {} bands {} dark {} bars4 {} many {:?}", count(&|s| format!("{} {} {} {}", s.with, s.bars, s.dark, s.who.split(' ').count())), count(&|s| s.with.clone()), count(&|s| s.who.clone()), songs.iter().filter(|s| s.dark).count(), songs.iter().filter(|s| s.bars == 4).count(), (1..6).map(|k| songs.iter().filter(|s| s.who.split(' ').count() == k).count()).collect::<Vec<_>>());
    let mut w: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for s in &songs { w.entry(&s.world).or_default().insert(format!("{} {} {}", s.who, s.bars, s.dark)); }
    for (k, v) in &w { println!("BEGIN {k}: {} ways", v.len()); }
    let mut n: BTreeMap<&str, usize> = BTreeMap::new(); for s in &songs { *n.entry(&s.who).or_default() += 1; }
    println!("BEGIN commonest {:?}", n.iter().max_by_key(|x| x.1));
    // Any two hundred in a row, for how much it moves by the dice.
    for from in [1_000u64, 2_000, 3_000] { let more: Vec<Beginning> = (from..from + 200).map(Beginning::of).collect(); let k = more.iter().map(|s| (s.with.clone(), s.bars, s.dark, s.who.split(' ').count())).collect::<BTreeSet<_>>().len(); println!("BEGIN from {from}: {k} kinds, said {:?}", beginnings_alike(&more)); }
    println!("BEGIN said {:?}", beginnings_alike(&songs)); panic!("shown");
}
