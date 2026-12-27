//! The door's laws: what a band writes, what is heard, and what the game
//! says of it. None holds a song to what it happened to be: a song is in
//! bounds, the same when written again, and follows what the game says.

use crate::door::*;
use assert_no_alloc::assert_no_alloc;
use dsp::measure;

const GENRES: [Genre; 3] = [DUNGEON_SYNTH, BLACK_METAL, BAROQUE];

/// A door of `band` on an output with no sound card, its first song handed
/// over.
fn door(band: &Band, seed: u64) -> (Out, Music) {
    let out = Out::manual();
    let mut music = Music::start(&out, band, seed);
    music.settle();
    (out, music)
}

/// `secs` seconds of `music`, a game's frame at a time.
fn run(music: &mut Music, secs: f32) -> Vec<f32> {
    let mut sound = Vec::new();
    for _ in 0..(secs * 60.0) as usize {
        music.frame(1.0 / 60.0);
        sound.extend(music.advance(1.0 / 60.0));
    }
    sound
}

fn frames(out: &Out) -> u64 {
    out.heard().unwrap_or(0.0) as u64
}

#[test]
fn a_band_writes_a_song_in_bounds_and_the_same_again() {
    for genre in GENRES {
        for seed in 1..=3 {
            let band = Band::of(&genre);
            let sheet = band.write(seed).unwrap();
            assert_eq!(sheet, band.write(seed).unwrap(), "{} {seed}", genre.name);
            assert!((40.0..=300.0).contains(&sheet.bpm), "{}", sheet.bpm);
            assert!((0..12).contains(&sheet.key));
            assert!(sheet.bars() >= 8, "{} bars", sheet.bars());
            assert!(sheet.sections.iter().all(|s| s.bars > 0));
            assert!(
                sheet
                    .sections
                    .iter()
                    .all(|s| (0.0..=1.0).contains(&s.energy))
            );
            assert!(sheet.seconds() > 10.0 && sheet.seconds() < 1200.0);
            assert!(sheet.chairs.iter().any(|c| !c.is_empty()));
        }
    }
}

#[test]
fn a_setting_is_kept_by_the_doors_own_composers() {
    for genre in [DUNGEON_SYNTH, BLACK_METAL, BAROQUE] {
        let band = Band {
            setting: Setting {
                tempo: Some((60.0, 72.0)),
                key: Some(2),
                scale: Some(Scale::DORIAN),
            },
            ..Band::of(&genre)
        };
        for seed in 1..=4 {
            let sheet = band.write(seed).unwrap();
            assert!((59.0..=73.0).contains(&sheet.bpm), "{}", sheet.bpm);
            assert_eq!((sheet.key, sheet.scale), (2, "dorian"));
            // Every bar's chord is of the scale.
            let scale = Scale::DORIAN
                .steps
                .iter()
                .fold(0u16, |m, s| m | 1 << ((2 + s) % 12));
            assert!(sheet.chords.iter().all(|c| *c != 0 && c & !scale == 0));
            assert_eq!(sheet.chords.len() as u32, sheet.bars());
        }
    }
}

#[test]
fn a_silent_player_has_no_part_and_any_player_plays_any_song() {
    let nobody = Player::silent("nobody", Voice::Kit("kettle drums"));
    let band = Band::of(&BLACK_METAL)
        .with(chair::DRUMS, nobody)
        .with(chair::PAD, DUNGEON_SYNTH.players[chair::PAD])
        .with(chair::LEAD, BAROQUE.players[chair::LEAD]);
    let sheet = band.write(5).unwrap();
    assert!(sheet.chairs[chair::DRUMS].is_empty());
    assert_eq!(sheet.chairs[chair::PAD], ["dark pads"]);
    assert_eq!(sheet.chairs[chair::LEAD], ["violin"]);
    assert!(sheet.sections.iter().all(|s| !s.plays[chair::DRUMS]));
}

#[test]
fn a_kit_names_its_drums() {
    for genre in GENRES {
        let kit = genre.players[chair::DRUMS].strikes;
        let drums = kit.drums();
        assert!(!drums.is_empty(), "{}", genre.name);
        for (k, name) in drums.iter().enumerate() {
            // (A name a kit has twice is its first.)
            let at = kit.drum(name).unwrap();
            assert_eq!(drums[usize::from(at)], *name);
            assert!(usize::from(at) <= k);
        }
        assert_eq!(kit.drum("no such drum"), None);
    }
    assert!(Voice::Keys("harpsichord").drums().is_empty());
}

/// A game's hit on any chair is heard: what each strikes is an instrument
/// there is, by its name today.
#[test]
fn every_chair_has_an_instrument_to_strike() {
    for genre in GENRES {
        let voices = genre.players.map(|p| p.strikes);
        assert!(hits::all_strike(&voices), "{}", genre.name);
    }
}

#[test]
fn every_genre_sounds_in_bounds() {
    for genre in GENRES {
        let (_out, mut music) = door(&Band::of(&genre), 3);
        music.set(Param::Intensity, 1.0);
        music.settle();
        let sound = run(&mut music, 6.0);
        assert!(sound.iter().all(|s| s.is_finite()), "{}", genre.name);
        assert!(measure::peak(&sound) <= 1.0, "{}", genre.name);
        let level = measure::level(&sound);
        assert!((-45.0..0.0).contains(&level), "{}: {level} dB", genre.name);
        let beat = music.beat();
        assert!(beat.playing && beat.bpm > 0.0 && beat.level > 0.0);
        assert_eq!(music.songs(), 1);
        assert_eq!(music.song().genre, genre.name);
    }
}

#[test]
fn a_seed_is_a_song_heard_the_same_again() {
    let render = |seed: u64| {
        let (_out, mut music) = door(&Band::of(&DUNGEON_SYNTH), seed);
        run(&mut music, 3.0)
    };
    let (a, b, other) = (render(11), render(11), render(12));
    assert!(measure::level(&a) > -60.0);
    assert!(a == b, "the same seed is the same sound");
    assert!(a != other, "another seed is another song");
}

#[test]
fn the_music_thread_and_the_sound_card_allocate_nothing() {
    let (out, mut music) = door(&Band::of(&BLACK_METAL), 2);
    let mut buffer = vec![0.0f32; 2 * 735];
    for frame in 0..240 {
        // (The game's thread may allocate: a hit writes the strike song
        // again. What plays it may not.)
        music.frame(1.0 / 60.0);
        if frame % 7 == 0 {
            music.hit(chair::DRUMS, Hit::default(), When::Now);
            music.hit(chair::RIFF, Hit::default(), When::Sixteenth);
        }
        if frame == 60 {
            music.await_next();
            music.next_song();
        }
        assert_no_alloc(|| out.advance_into(&mut buffer));
    }
    assert_eq!(music.songs(), 2, "a song took over meanwhile");
    assert!(music.heard(chair::DRUMS) > 0);
}

#[test]
fn a_hit_sounds_before_any_song_on_the_frame_asked_for() {
    let out = Out::manual();
    let mut music = Music::start(&out, &Band::of(&DUNGEON_SYNTH), 1);
    assert_eq!(music.sounded(chair::DRUMS), None);
    let silence = music.advance(0.05);
    assert!(measure::peak(&silence) == 0.0);
    let at = frames(&out) + 3000;
    music.hit(chair::DRUMS, Hit::default(), When::At(at));
    let sound = music.advance(0.5);
    assert_eq!(music.sounded(chair::DRUMS), Some((at, at)));
    // Nothing before the frame, the drum from it on.
    let (before, after) = sound.split_at(2 * 3000);
    assert!(measure::peak(before) == 0.0);
    assert!(measure::peak(after) > 0.01);
    // One said now sounds in the next buffer.
    let now = frames(&out);
    music.hit(chair::RIFF, Hit::default(), When::Now);
    music.advance(0.1);
    let (sounded, _) = music.sounded(chair::RIFF).unwrap();
    assert!(
        sounded >= now && sounded < now + 512,
        "{sounded} after {now}"
    );
    music.frame(0.0);
    assert_eq!(
        (music.heard(chair::DRUMS), music.heard(chair::RIFF)),
        (1, 1)
    );
}

#[test]
fn a_marked_hit_moves_and_is_taken_back() {
    let out = Out::manual();
    let mut music = Music::start(&out, &Band::of(&BLACK_METAL), 1);
    let kick = Hit::default();
    let mark = music.mark();
    music.hit_marked(chair::DRUMS, kick, When::At(10_000), mark);
    music.hit_marked(chair::DRUMS, kick, When::At(20_000), mark);
    let early = music.advance(15_000.0 / synth::play::SR);
    assert!(measure::peak(&early) == 0.0, "the hit moved: nothing yet");
    music.advance(10_000.0 / synth::play::SR);
    assert_eq!(music.sounded(chair::DRUMS), Some((20_000, 20_000)));
    music.frame(0.0);
    // The mark is spent: no other hit of it sounds.
    music.hit_marked(chair::DRUMS, kick, When::At(30_000), mark);
    // One taken back never sounds.
    let other = music.mark();
    music.hit_marked(chair::DRUMS, kick, When::At(32_000), other);
    music.take_back(other);
    music.advance(0.5);
    music.frame(0.0);
    assert_eq!(music.heard(chair::DRUMS), 1);
    assert_eq!(music.sounded(chair::DRUMS), Some((20_000, 20_000)));
}

#[test]
fn a_hit_for_the_next_line_lands_on_it() {
    let (out, mut music) = door(&Band::of(&DUNGEON_SYNTH), 4);
    run(&mut music, 1.0);
    for (when, grid) in [(When::Sixteenth, 0.25), (When::Beat, 1.0), (When::Bar, 4.0)] {
        let asked = frames(&out);
        music.hit(chair::LEAD, Hit::default(), when);
        // Until it sounds: where the music is on that frame.
        let mut on = None;
        for _ in 0..600 {
            music.frame(1.0 / 60.0);
            let before = music.sounded(chair::LEAD);
            music.advance(1.0 / 60.0);
            let now = music.sounded(chair::LEAD);
            if now != before
                && let Some((at, _)) = now
            {
                let place = music.shared.place();
                let song = music.cur.as_ref().unwrap();
                on = Some((at, song.beats(place.at(at as f64))));
                break;
            }
        }
        let (at, beats) = on.unwrap();
        assert!(at >= asked);
        let off = (beats / grid - (beats / grid).round()).abs() * grid;
        // (Within a millisecond: under a hundredth of a beat here.)
        assert!(off < 0.01, "{when:?}: {off} beats off its line");
    }
}

#[test]
fn the_intensity_brings_the_chairs_in_and_no_section_is_emptied() {
    let band = Band::of(&DUNGEON_SYNTH)
        .joining(chair::DRUMS, 0.8)
        .joining(chair::LEAD, 0.5);
    let (_out, mut music) = door(&band, 6);
    music.pace(0.0);
    let mut seen = Vec::new();
    for intensity in [0.0, 0.3, 0.45, 0.6, 0.75, 1.0] {
        music.set(Param::Intensity, intensity);
        music.frame(1.0 / 60.0);
        music.advance(1.0 / 60.0);
        seen.push((music.level(chair::LEAD), music.level(chair::DRUMS)));
    }
    // Each chair's level never falls as the intensity rises, from out to
    // all in, the lead before the drums.
    assert!(
        seen.windows(2)
            .all(|w| w[0].0 <= w[1].0 && w[0].1 <= w[1].1)
    );
    assert_eq!(seen.first(), Some(&(0.0, 0.0)));
    assert_eq!(seen.last(), Some(&(1.0, 1.0)));
    assert!(
        seen.iter()
            .any(|(lead, drums)| *lead > 0.0 && *drums == 0.0)
    );
    assert!(seen.iter().any(|(lead, _)| *lead > 0.0 && *lead < 1.0));
    assert_eq!(music.level(chair::PAD), 1.0);

    // A band whose chairs never come in still plays every section: by
    // the one that joins first.
    let mut never = Band::of(&DUNGEON_SYNTH);
    never.joins = [2.0, 1.5, 2.0, 2.0, 2.0];
    let (_out, mut music) = door(&never, 6);
    let sound = run(&mut music, 4.0);
    assert!(measure::level(&sound) > -60.0);
    let levels: Vec<f32> = (0..CHAIRS).map(|c| music.level(c)).collect();
    assert_eq!(levels.iter().filter(|l| **l > 0.0).count(), 1, "{levels:?}");
}

#[test]
fn a_chair_held_shut_is_out_and_comes_back() {
    let (_out, mut music) = door(&Band::of(&BAROQUE), 2);
    music.hold(chair::LEAD, 0.0, 0.0);
    music.frame(0.0);
    assert_eq!(music.level(chair::LEAD), 0.0);
    music.hold(chair::LEAD, 1.0, 1.0);
    let mut last = 0.0;
    for _ in 0..600 {
        music.frame(1.0 / 60.0);
        music.advance(1.0 / 60.0);
        assert!(music.level(chair::LEAD) >= last, "it only comes back");
        last = music.level(chair::LEAD);
    }
    assert_eq!(last, 1.0);
}

#[test]
fn the_next_song_takes_over_on_a_bar_line_of_the_one_playing() {
    let (_out, mut music) = door(&Band::of(&DUNGEON_SYNTH), 9);
    run(&mut music, 2.0);
    music.await_next();
    let (origin, bar) = {
        let cur = music.cur.as_ref().unwrap();
        (cur.origin, cur.song.bar_frames())
    };
    music.next_song();
    let mut sound = Vec::new();
    for _ in 0..1200 {
        music.frame(1.0 / 60.0);
        sound.extend(music.advance(1.0 / 60.0));
        if music.songs() == 2 && music.before.is_none() {
            break;
        }
    }
    assert_eq!(music.songs(), 2);
    let line = music.cur.as_ref().unwrap().line;
    let bars = (line as i64 - origin) as f64 / bar;
    assert!((bars - bars.round()).abs() * bar < 1.0, "{bars} bars in");
    assert!(bars.round() >= 1.0);
    // Another song, and still sound on both sides of the line.
    sound.extend(run(&mut music, 3.0));
    assert!(sound.iter().all(|s| s.is_finite()));
    assert!(measure::level(sound.get(sound.len() - 2 * 44_100..).unwrap()) > -60.0);
    assert!(music.beat().playing);
}

#[test]
fn a_song_played_through_hands_over_to_the_next() {
    // (Played fast: the deck is told to stop only by the game.)
    let band = Band {
        setting: Setting {
            tempo: Some((290.0, 300.0)),
            ..Setting::default()
        },
        ..Band::of(&BAROQUE)
    };
    let (_out, mut music) = door(&band, 3);
    let secs = music.song().seconds();
    assert!(secs < 60.0);
    music.await_next();
    let mut sounding = 0;
    for _ in 0..((secs + 4.0) * 60.0) as usize {
        music.frame(1.0 / 60.0);
        music.advance(1.0 / 60.0);
        sounding += usize::from(music.beat().playing);
    }
    assert_eq!(music.songs(), 2);
    assert!(music.beat().playing);
    assert!(
        sounding as f32 > (secs + 3.0) * 60.0,
        "no gap between the songs"
    );
}

#[test]
fn a_band_expected_has_its_song_at_once_and_its_instruments_take_the_hits() {
    let (_out, mut music) = door(&Band::of(&DUNGEON_SYNTH), 5);
    let church = Band::of(&BAROQUE).with(chair::DRUMS, BLACK_METAL.players[chair::DRUMS]);
    music.expect(&[church]);
    music.await_next();
    assert!(!music.making() || music.ready.is_some());
    assert_eq!(music.voice(chair::DRUMS), Some(Voice::Kit("kettle drums")));
    music.band(&church);
    assert!(music.ready.is_some(), "the song kept is the next");
    assert_eq!(music.voice(chair::DRUMS), Some(Voice::Kit("drum kit")));
    music.next_song();
    run(&mut music, 12.0);
    assert_eq!(music.song().genre, "baroque");
    assert_eq!(music.songs(), 2);
}

#[test]
fn the_music_keeps_the_games_time() {
    let out = Out::manual();
    let mut music = Music::start(&out, &Band::of(&DUNGEON_SYNTH), 8);
    // A game whose beat is 97 a minute, a beat every 60/97 s from frame
    // 5000 on: the songs are written at it.
    let game = |bpm: f32| Time {
        at: 5000,
        bpm,
        every: 1.0,
    };
    music.follow(Some(game(97.0)));
    music.settle();
    music.await_next();
    for sheet in [music.song(), &music.ready.as_ref().unwrap().sheet] {
        assert!((sheet.bpm - 97.0).abs() <= 0.5, "written at {}", sheet.bpm);
    }
    // The game's beat is another now: the deck plays the song at it, and
    // the beat comes round onto the game's.
    for bpm in [97.0, 104.0] {
        music.follow(Some(game(bpm)));
        run(&mut music, 25.0);
        let beat = music.beat();
        assert!((beat.bpm - bpm).abs() < 1.5, "{bpm}: heard at {}", beat.bpm);
        let beats =
            (out.heard().unwrap() - 5000.0) * f64::from(bpm) / (60.0 * f64::from(synth::play::SR));
        let off = (f64::from(beat.phase) - beats.fract() + 0.5).rem_euclid(1.0) - 0.5;
        assert!(off.abs() < 0.08, "{bpm}: {off} of a beat off the game's");
    }
    // Let go, the music keeps its own time again.
    music.follow(None);
    run(&mut music, 3.0);
    assert!((music.beat().bpm - music.song().bpm).abs() < 0.5);
}

#[test]
fn the_band_says_what_it_strikes_in_order() {
    let (_out, mut music) = door(&Band::of(&BLACK_METAL), 4);
    music.set(Param::Intensity, 1.0);
    music.settle();
    let mut all: Vec<Strike> = Vec::new();
    for _ in 0..600 {
        music.frame(1.0 / 60.0);
        music.advance(1.0 / 60.0);
        all.extend_from_slice(music.struck());
    }
    assert!(all.len() > 20, "{} notes in ten seconds", all.len());
    assert!(all.windows(2).all(|w| w[0].beat <= w[1].beat));
    assert!(
        all.iter()
            .all(|s| s.chair < CHAIRS && (0.0..=1.0).contains(&s.loud))
    );
    // A drummer's note says its drum, every other its pitch.
    let kit = BLACK_METAL.players[chair::DRUMS].strikes.drums();
    for s in &all {
        match (s.chair == chair::DRUMS, s.stroke, s.pitch) {
            (true, Some(drum), None) => assert!(kit.contains(&drum), "{drum}"),
            (false, None, Some(pitch)) => assert!((24..=108).contains(&pitch), "{pitch}"),
            _ => panic!("{s:?}"),
        }
    }
    assert!(all.iter().any(|s| s.chair == chair::DRUMS));
    // None is ahead of what is rendered by more than a frame's worth.
    let beat = music.beat();
    let heard = f64::from(beat.bar) * 4.0 + f64::from(beat.beat);
    assert!(all.last().unwrap().beat <= heard + 1.0);
}

/// On an output with threads of its own and no sound card (as a game with
/// no device plays): the first song comes in by itself and plays in time.
#[test]
fn on_its_own_threads_the_music_plays_in_time() {
    let out = Out::silent();
    let mut music = Music::start(&out, &Band::of(&DUNGEON_SYNTH), 3);
    let wait = |music: &mut Music, secs: f32| {
        let until = Instant::now() + Duration::from_secs_f32(secs);
        while Instant::now() < until {
            music.frame(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(16));
        }
    };
    let until = Instant::now() + Duration::from_secs(60);
    while !music.beat().playing && Instant::now() < until {
        wait(&mut music, 0.1);
    }
    let beats = |b: Beat| f64::from(b.bar) * 4.0 + f64::from(b.beat);
    let (from, began) = (beats(music.beat()), Instant::now());
    wait(&mut music, 3.0);
    let now = music.beat();
    assert!(now.playing && now.level > 0.0);
    assert_eq!(music.songs(), 1);
    // (Loosely: the machine may be busy.)
    let played = (beats(now) - from) * 60.0 / f64::from(now.bpm);
    let took = began.elapsed().as_secs_f64();
    assert!(
        (played / took - 1.0).abs() < 0.3,
        "{played} s of music in {took} s"
    );
    // A hit for now is let go (nothing is heard), and nothing waits.
    music.hit(chair::DRUMS, Hit::default(), When::Now);
    wait(&mut music, 0.2);
    assert_eq!(music.heard(chair::DRUMS), 0);
}

#[test]
fn stopped_the_music_is_silent_and_the_hits_still_sound() {
    let (_out, mut music) = door(&Band::of(&DUNGEON_SYNTH), 2);
    run(&mut music, 1.0);
    let was = music.beat();
    music.play(false);
    // (The room rings out first.)
    music.advance(0.1);
    let quiet = run(&mut music, 1.0);
    assert!(measure::peak(&quiet) == 0.0);
    let now = music.beat();
    assert!(!now.playing && (now.bar, now.section) == (was.bar, was.section));
    music.hit(chair::DRUMS, Hit::default(), When::Now);
    assert!(measure::peak(&run(&mut music, 0.5)) > 0.01);
    music.play(true);
    assert!(measure::level(&run(&mut music, 2.0)) > -60.0);
}

#[test]
fn every_chair_sounds_alone_and_falls_silent_when_muted() {
    let bands = [
        Band::of(&DUNGEON_SYNTH),
        Band::of(&BLACK_METAL),
        Band::of(&BAROQUE),
        Band::of(&BLACK_METAL).borrow(&DUNGEON_SYNTH, &[chair::PAD]),
        Band::of(&BLACK_METAL).borrow(&DUNGEON_SYNTH, &[chair::PAD, chair::LEAD]),
    ];
    let cfg = Config {
        rate: synth::play::SR as u32,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: LEVELS,
        ..Config::default()
    };
    for band in &bands {
        let written = band.song(3, &write::Asked::default()).unwrap();
        let pull = |levels: [f32; CHAIRS], bar: u32, secs: f32| {
            let (mut host, engine) = Host::new(&cfg).unwrap();
            let mut render = synth::mixer::Render::new(engine);
            let words = host.words();
            for (k, (ch, range)) in written.parts.iter().enumerate() {
                if let Some(lw) = words.get(k) {
                    lw.set(word(levels[*ch], *range));
                }
            }
            host.seek_at(
                &written.song,
                EngineFrame(0),
                SongFrame(written.bar_frame(bar)),
            )
            .unwrap();
            let late = written.song.latency() as usize;
            let frames = (secs * synth::play::SR).round() as usize;
            let mut buf = vec![0.0f32; (frames + late) * 2];
            render.pull(&mut buf, 2);
            buf.split_off(late * 2)
        };
        for c in 0..CHAIRS {
            let mut bar = 0;
            let start = written.sheet.sections.iter().find_map(|s| {
                let at = bar;
                bar += s.bars;
                s.plays[c].then_some(at)
            });
            let start = start.unwrap_or_else(|| panic!("chair {c} never plays"));
            let mut lv = [0.0; CHAIRS];
            lv[c] = 1.0;
            let solo = pull(lv, start, 3.0);
            let db = measure::amp_db(measure::rms(&solo));
            assert!(db > -50.0, "chair {c} too quiet solo: {db:.1} dB");
        }
        let muted = pull([0.0; CHAIRS], 0, 2.0);
        let peak = measure::amp_db(measure::true_peak(&muted));
        assert!(peak < -55.0, "muted band not silent: {peak:.1} dBTP");
    }
}

#[test]
fn drum_chair_and_hit_drum_share_the_same_instrument() {
    let bands = [
        Band::of(&DUNGEON_SYNTH),
        Band::of(&BLACK_METAL),
        Band::of(&BAROQUE),
        Band::of(&BLACK_METAL).borrow(&DUNGEON_SYNTH, &[chair::PAD]),
        Band::of(&BLACK_METAL).borrow(&DUNGEON_SYNTH, &[chair::PAD, chair::LEAD]),
    ];
    for band in &bands {
        let written = band.song(3, &write::Asked::default()).unwrap();
        let hit_voice = band.players[chair::DRUMS].strikes;
        assert_eq!(written.sheet.chairs[chair::DRUMS], [hit_voice.name()]);
        let drums = hit_voice.drums();
        let drum_strikes: Vec<_> = written
            .strikes
            .iter()
            .filter(|s| s.chair == chair::DRUMS)
            .collect();
        assert!(!drum_strikes.is_empty());
        for s in drum_strikes {
            let stroke = s.stroke.expect("drum strike must name its drum");
            assert!(drums.contains(&stroke), "{stroke} not in {drums:?}");
        }
    }
}

#[test]
fn every_bars_chord_fits_the_sheets_scale_and_unsupported_scale_is_refused() {
    let mask_of = |key: i32, name: &str| -> u16 {
        let steps: &[i32] = match name {
            "aeolian" => &Scale::AEOLIAN.steps,
            "dorian" => &Scale::DORIAN.steps,
            "phrygian" => &Scale::PHRYGIAN.steps,
            "harmonic minor" => &Scale::HARMONIC_MINOR.steps,
            "major" => &Scale::MAJOR.steps,
            "lydian" => &[0, 2, 4, 6, 7, 9, 11],
            "locrian" => &[0, 1, 3, 5, 6, 8, 10],
            other => panic!("unexpected scale {other}"),
        };
        steps
            .iter()
            .fold(0u16, |m, s| m | (1 << (key + s).rem_euclid(12)))
    };
    for genre in GENRES {
        let band = Band::of(&genre);
        for seed in 1..=8 {
            let sheet = band.write(seed).unwrap();
            let scale = mask_of(sheet.key, sheet.scale);
            assert!(
                sheet.chords.iter().all(|c| *c != 0 && c & !scale == 0),
                "{} seed {seed}: chord outside {} in key {}",
                genre.name,
                sheet.scale,
                sheet.key
            );
        }
    }
    let custom = Band {
        setting: Setting {
            scale: Some(Scale::of("whole tone", [0, 2, 4, 6, 8, 10, 12])),
            ..Setting::default()
        },
        ..Band::of(&DUNGEON_SYNTH)
    };
    assert!(custom.write(1).is_err());
}

#[test]
fn kettle_drops_ride_ostinato_adds_last_bar_fill_and_hands_travel_when_borrowed() {
    let ds = Band::of(&DUNGEON_SYNTH)
        .song(1, &write::Asked::default())
        .unwrap();
    let mut bar = 0u32;
    for sec in &ds.sheet.sections {
        if sec.plays[chair::DRUMS] {
            let lo = f64::from(bar) * 4.0;
            let hi = f64::from(bar + sec.bars) * 4.0;
            let war = ds
                .strikes
                .iter()
                .filter(|s| {
                    s.chair == chair::DRUMS
                        && s.beat >= lo
                        && s.beat < hi
                        && s.stroke == Some("war drum")
                })
                .count();
            assert!(
                war < sec.bars as usize * 4,
                "ride turned into war-drum ostinato: {war} war hits in {} bars",
                sec.bars
            );
            let fill_lo = f64::from(bar + sec.bars - 1) * 4.0 + 3.0;
            let fill = ds
                .strikes
                .iter()
                .filter(|s| {
                    s.chair == chair::DRUMS
                        && s.beat >= fill_lo - 1e-4
                        && s.beat < hi - 1e-4
                        && s.stroke == Some("kettle drum")
                })
                .count();
            assert_eq!(fill, 4, "expected 4-sixteenth kettle fill on closing bar");
        }
        bar += sec.bars;
    }
    let borrowed = Band::of(&BLACK_METAL)
        .borrow(&DUNGEON_SYNTH, &[chair::BASS])
        .song(1, &write::Asked::default())
        .unwrap();
    let bass_hits = borrowed
        .strikes
        .iter()
        .filter(|s| s.chair == chair::BASS)
        .count();
    assert!(
        bass_hits <= borrowed.sheet.bars() as usize * 2,
        "borrowed organ pedal should hold whole bars, got {bass_hits} hits in {} bars",
        borrowed.sheet.bars()
    );
}

/// What a chair strikes in some bars of a song: when from the first of them on,
/// and what (a drum by its name).
fn struck(song: &write::Written, chair: usize, from: u32, bars: u32) -> Vec<(i64, String)> {
    let start = f64::from(4 * from);
    let theirs = song.strikes.iter().filter(|s| s.chair == chair);
    theirs
        .filter(|s| (start..start + f64::from(4 * bars)).contains(&s.beat))
        .map(|s| {
            let what = s
                .stroke
                .map(str::to_owned)
                .or(s.pitch.map(|p| p.to_string()));
            (((s.beat - start) * 96.0).round() as i64, what.unwrap())
        })
        .collect()
}

/// No two songs of a genre go one way: in twelve, forms, ways of chords, tempi and
/// keys differ, and no tune is another's, in whatever key. And a song goes
/// somewhere: a loud scene come back is not what it was, and within one no four
/// bars are the four before.
#[test]
fn songs_of_a_genre_are_not_alike_and_a_song_goes_somewhere() {
    use std::collections::BTreeSet;
    for genre in GENRES {
        let name = genre.name;
        let band = Band::of(&genre);
        let (mut forms, mut ways, mut tunes) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let (mut tempi, mut keys) = (BTreeSet::new(), BTreeSet::new());
        let mut back = 0;
        for seed in 1..=12 {
            let song = band.song(seed, &write::Asked::default()).unwrap();
            let sheet = &song.sheet;
            forms.insert(sheet.sections.iter().map(|s| s.name).collect::<Vec<_>>());
            // (In c, whatever its key.)
            let home =
                |c: &u16| (0..12).fold(0u16, |m, k| m | ((c >> ((k + sheet.key) % 12)) & 1) << k);
            ways.insert(sheet.chords.iter().take(16).map(home).collect::<Vec<_>>());
            tempi.insert(sheet.bpm as u32);
            keys.insert(sheet.key);
            let line: Vec<i32> = (song.strikes.iter())
                .filter(|s| s.chair == chair::LEAD)
                .filter_map(|s| s.pitch)
                .take(24)
                .collect();
            assert!(line.len() > 8, "{name} {seed}: no tune");
            tunes.insert(line.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
            let all = |from, bars| -> Vec<_> {
                (0..CHAIRS).map(|c| struck(&song, c, from, bars)).collect()
            };
            let (mut at, mut seen) = (0, Vec::<(&str, Vec<_>)>::new());
            for s in &sheet.sections {
                if s.energy >= 0.7 && s.bars >= 8 {
                    for bar in (at..=at + s.bars - 8).step_by(4) {
                        assert_ne!(all(bar, 4), all(bar + 4, 4), "{name} {seed}: bar {bar}");
                    }
                    let is = all(at, 8);
                    if let Some((_, was)) = seen.iter().find(|w| w.0 == s.name) {
                        assert_ne!(*was, is, "{name} {seed}: {} come back", s.name);
                        back += 1;
                    }
                    seen.push((s.name, is));
                }
                at += s.bars;
            }
        }
        assert!(back > 0, "{name}: nothing comes back");
        let of = [
            forms.len(),
            ways.len(),
            tunes.len(),
            tempi.len(),
            keys.len(),
        ];
        let least = [2, 6, 12, 6, 6];
        assert!(
            of.iter().zip(least).all(|(is, least)| *is >= least),
            "{name}: {of:?}"
        );
    }
}
