//! What `scripts/clips.py` (before and after recordings of a change)
//! promises whatever it records, each promise tried on the script itself:
//! what it refuses, what it calls the same and what different, that a
//! true peak over the ceiling fails a round, what a new genre brings with
//! it, what it tries on BEFORE first, what a stem is on a commit whose
//! band has chairs and on one whose band has layers and when the two are
//! a pair, and that every run ends as a new numbered folder that says how
//! it went.
//!
//! Nothing here is built and no instrument sounds. The checkout is made
//! up, in a folder with a space in its name, on this machine
//! (`CLIPS_SERVER=local`); `cargo`, `flac` and the app are stand-ins
//! (`tests/clips/`): the app writes a second of a few samples that each
//! commit's `songs.json` names, so a test says exactly which samples a
//! commit records.

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stand-ins, and where this crate is.
const HERE: &str = env!("CARGO_MANIFEST_DIR");

/// The parts of a song every commit has the same: drums and bass that
/// sound, a lead that rests.
const SAME: &str = r#""Same": {"layers": {"drums": [3000,3000,-3000,-3000], "bass": [1000,-1000,1000,-1000], "lead": [0,0,0,0]}}"#;
/// A song as it was, and as it is from `two` on: one sample one higher,
/// and a note more in each part.
const WAS: &str =
    r#""Changed": {"layers": {"drums": [3000,3000,-3000,-3000], "bass": [500,-500,500,-500]}}"#;
const IS: &str = r#""Changed": {"layers": {"drums": [3000,3000,-3000,-3000], "bass": [500,-500,500,-500]}, "notes": 5, "nudge": 1}"#;
/// The same song with no drums in its band.
const THIN: &str = r#""Changed": {"layers": {"bass": [500,-500,500,-500]}}"#;
/// A genre only the commits before `two` have, and one they have not
/// (its lead rests).
const OLD: &str = r#""Old": {"layers": {"drums": [100,100,-100,-100]}}"#;
const FRESH: &str = r#""Fresh": {"layers": {"drums": [2000,2000,-2000,-2000], "lead": [0,0,0,0]}}"#;
/// A song whose samples all stay 2 dB under full scale and whose curve
/// goes 0.9 dB over it between them (a sine a quarter of the sample rate,
/// sampled an eighth of a turn off its peaks).
const LOUD: &str = r#""Loud": {"layers": {"drums": [25456,25456,-25456,-25456]}}"#;
/// A song whose export kills itself (the app's own process, no other),
/// and one whose export says it has begun and then takes a minute.
const DIES: &str = r#""Dying": {"layers": {"drums": [100,100,-100,-100]}, "dies": true}"#;
const SLOW: &str = r#""Slow": {"layers": {"drums": [100,100,-100,-100]}, "slow": 60}"#;
/// A song that is silence but for one sample of 29210: -0.9984 dBFS,
/// over the ceiling by less than a hundredth of a dB.
const EDGE: &str = r#""Edge": {"layers": {"drums": [0,0,0,0]}, "spike": 29210}"#;

/// A song with two tracks where its drums are, and the same song with
/// its snare moved to a place of its own (on a commit whose band has
/// chairs: a chair more).
const KIT: &str = r#""Kit": {"layers": {"drums": {"kick": [2000,0,0,0], "snare": [0,0,1000,0]}, "bass": [500,-500,500,-500]}}"#;
const SPLIT: &str = r#""Kit": {"layers": {"drums": {"kick": [2000,0,0,0]}, "pad": {"snare": [0,0,1000,0]}, "bass": [500,-500,500,-500]}}"#;
/// A song with a track that plays for no chair.
const SIDE: &str =
    r#""Side": {"layers": {"drums": [3000,3000,-3000,-3000], "-": {"click": [100,0,0,0]}}}"#;

/// A song whose only track plays in no layer: on a commit whose band has
/// layers, nothing of it can be heard alone.
const BESIDE: &str = r#""Beside": {"layers": {"-": {"click": [100,0,0,0]}}}"#;

/// The commits of the checkout, oldest first: its tag, what its app can
/// do, its genres, its instrument `beep`.
fn commits() -> Vec<(&'static str, &'static str, Vec<&'static str>, &'static str)> {
    let all = r#""genres", "band", "solo", "solos", "phrases""#;
    let chairs = r#""genres", "band", "solo", "solos", "phrases", "tracks""#;
    let beep = r#""beep": {"note": 40}, "bell": {"note": 60}"#;
    vec![
        // No --solo at all.
        ("zero", "", vec![SAME, WAS, OLD], ""),
        // One --solo: of several, the last alone is heard.
        ("one", r#""solo""#, vec![SAME, WAS, OLD], ""),
        // Several --solo heard together, and nothing else that is new.
        ("half", r#""solos""#, vec![SAME, WAS, OLD], ""),
        // The same, and it lists its genres: still no --band.
        ("mute", r#""genres", "solos""#, vec![SAME, WAS, OLD], ""),
        // Everything; its beep plays note 41 whatever note is asked.
        (
            "deaf",
            all,
            vec![SAME, WAS, OLD],
            r#""beep": {"note": 41, "deaf": true}, "bell": {"note": 60, "sounds": 2}"#,
        ),
        ("two", all, vec![SAME, IS, FRESH], beep),
        (
            "three",
            all,
            vec![SAME, IS, FRESH, LOUD, DIES, SLOW, EDGE],
            beep,
        ),
        // Everything, its band of layers still, with a song of two tracks
        // in one layer and one whose track is in none.
        ("layered", all, vec![SAME, WAS, KIT, BESIDE], beep),
        // A band of chairs (`--solo N`, a numbered `--band`) that hears
        // only the last of several `--solo`.
        (
            "last",
            r#""genres", "band", "solo", "phrases", "tracks""#,
            vec![SAME, WAS, KIT],
            beep,
        ),
        // A band of chairs and everything else; then the same with the
        // snare in a chair of its own.
        ("chairs", chairs, vec![SAME, IS, KIT, SIDE], beep),
        ("seated", chairs, vec![SAME, IS, SPLIT, SIDE], beep),
        // Everything, its band of layers, and the changed song's drums gone.
        ("thin", all, vec![SAME, THIN], beep),
    ]
}

/// A made-up checkout and what is around it.
struct Lab {
    /// Everything of the test: a folder this run of it made, which was
    /// not there before ([`lab`]).
    all: PathBuf,
    /// The checkout: `all`/the repo.
    repo: PathBuf,
}

/// The folder the test made is removed when the test is done with it,
/// and nothing else is: a test that failed leaves its folder to be read.
impl Drop for Lab {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.all);
        }
    }
}

/// A folder for `test` that this call made and nobody else has: its name
/// has this process's number and the first count for which making it
/// worked (`create_dir` makes a folder or fails, never takes one that is
/// there), so two runs of one test at once, in one target folder, have a
/// folder each, and what an earlier run left is never touched.
fn own_folder(test: &str) -> PathBuf {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let made = std::fs::create_dir_all(tmp);
    assert!(made.is_ok(), "{tmp:?}: {made:?}");
    let pid = std::process::id();
    // (The first name that is free; any other failure ends the search.)
    let made = (0..10_000).find_map(|count| {
        let all = tmp.join(format!("clips-{test}-{pid}-{count}"));
        match std::fs::create_dir(&all) {
            Ok(()) => Some(Ok(all)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
            Err(e) => Some(Err(e)),
        }
    });
    let made = made.unwrap_or_else(|| Err(std::io::Error::other("every name is taken")));
    assert!(made.is_ok(), "no folder for {test} in {tmp:?}: {made:?}");
    made.unwrap_or_default()
}

impl Lab {
    /// git in the checkout, with the test's own configuration.
    fn git(&self, args: &[&str]) -> String {
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.repo).args(args);
        c.env("GIT_CONFIG_GLOBAL", self.all.join("gitconfig"));
        c.env("GIT_CONFIG_NOSYSTEM", "1");
        let done = c.output();
        let went = done.as_ref().is_ok_and(|d| d.status.success());
        assert!(went, "git {args:?}: {done:?}");
        done.map_or(String::new(), |d| {
            String::from_utf8_lossy(&d.stdout).into_owned()
        })
    }

    /// The script asked for `args` from the checkout, its rounds kept in
    /// `all`/out and its own folders in `all`/work.
    fn clips(&self, args: &[&str]) -> std::io::Result<Output> {
        let mut c = self.script();
        c.arg("--out").arg(self.all.join("out")).args(args);
        c.output()
    }

    /// The script, with the stand-ins before everything else on PATH.
    fn script(&self) -> Command {
        let path = std::env::var("PATH").unwrap_or_default();
        let mut c = Command::new("python3");
        c.arg("-I")
            .arg(self.repo.join("scripts/clips.py"))
            .env("PATH", format!("{}:{path}", self.all.join("bin").display()))
            .env("CLIPS_SERVER", "local")
            .env("CLIPS_WORK", self.all.join("work"))
            .env_remove("CLIPS_NAME")
            .env("GIT_CONFIG_GLOBAL", self.all.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(&self.repo);
        c
    }

    /// What is in the folder the rounds are kept in, sorted.
    fn rounds(&self) -> Vec<String> {
        names_in(&self.all.join("out"))
    }

    /// A file of a round, as text (nothing where there is none).
    fn text(&self, round: &str, file: &str) -> String {
        std::fs::read_to_string(self.all.join("out").join(round).join(file)).unwrap_or_default()
    }
}

/// The names in `folder`, sorted; none where there is no such folder.
fn names_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let names = entries.flatten();
    let names = names.map(|e| e.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

/// A checkout of this test's own, in a folder made for this run of it
/// ([`own_folder`]), with every commit of [`commits`], each tagged, `two`
/// checked out; in it a file git is told to ignore, which no build may
/// see.
fn lab(test: &str) -> Lab {
    let all = own_folder(test);
    let lab = Lab {
        repo: all.join("the repo"),
        all,
    };
    let made = std::fs::create_dir_all(lab.repo.join("scripts"));
    let bin = std::fs::create_dir_all(lab.all.join("bin"));
    assert!(made.is_ok() && bin.is_ok(), "{made:?} {bin:?}");
    let from = Path::new(HERE).join("tests/clips");
    let copies = [
        (from.join("cargo"), lab.all.join("bin/cargo")),
        (from.join("flac"), lab.all.join("bin/flac")),
        (from.join("koh"), lab.all.join("bin/koh")),
        (from.join("layers.py"), lab.repo.join("layers.py")),
        (
            Path::new(HERE).join("../../scripts/clips.py"),
            lab.repo.join("scripts/clips.py"),
        ),
    ];
    for (from, to) in copies {
        let copied = std::fs::copy(&from, &to);
        let run = std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755));
        assert!(
            copied.is_ok() && run.is_ok(),
            "{from:?}: {copied:?} {run:?}"
        );
    }
    let config =
        "[user]\n\tname = a test\n\temail = test@localhost\n[init]\n\tdefaultBranch = main\n";
    let written = [
        std::fs::write(lab.all.join("gitconfig"), config),
        std::fs::write(lab.repo.join(".gitignore"), "*.secret\n"),
        std::fs::write(lab.repo.join("Cargo.lock"), "# the checkout's own\n"),
        std::fs::create_dir_all(lab.repo.join("Cargo")),
        std::fs::write(lab.repo.join("Cargo/kept.txt"), "the checkout's own\n"),
        std::fs::write(lab.repo.join("private.secret"), "nobody's but mine\n"),
    ];
    assert!(written.iter().all(Result::is_ok), "{written:?}");
    lab.git(&["init", "-q"]);
    for (tag, can, genres, beep) in commits() {
        let songs = format!(
            "{{\"can\": [{can}], \"genres\": {{{}}}, \"instruments\": {{{beep}}}}}\n",
            genres.join(", ")
        );
        let written = std::fs::write(lab.repo.join("songs.json"), songs);
        assert!(written.is_ok(), "{written:?}");
        lab.git(&["add", "."]);
        lab.git(&["commit", "-q", "-m", tag]);
        lab.git(&["tag", tag]);
    }
    // A commit with no app in it: it does not build.
    lab.git(&["rm", "-q", "layers.py"]);
    lab.git(&["commit", "-q", "-m", "broken"]);
    lab.git(&["tag", "broken"]);
    lab.git(&["checkout", "-q", "two"]);
    lab
}

/// What a run said and its status.
fn said(out: &Output) -> (Option<i32>, String) {
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.code(),
        text + &String::from_utf8_lossy(&out.stderr),
    )
}

/// What cannot be recorded is refused before anything is made: a commit
/// git does not know, seeds and layers that are none, nothing asked; on
/// this machine more jobs than six and, without `--long`, every genre or
/// more than ten minutes of audio; a folder for the rounds whose name is
/// no text; a checkout with a changed file or a file no commit has (and
/// git told not to list such files changes nothing). Each is said in
/// words, by status 2, and no round is made.
#[test]
fn what_cannot_be_recorded_is_refused_and_makes_no_round() {
    let lab = lab("refused");
    for (args, says) in [
        (&["--against", "no-such-commit"][..], "no such commit"),
        (&["--against", "HEAD", "--seeds", "3..1"], "--seeds"),
        (&["--against", "HEAD", "--seeds", "1,1"], "--seeds"),
        (&["--against", "HEAD", "--core", "drums,kazoo"], "--core"),
        (&["--against", "HEAD", "--core", "drums,2"], "--core"),
        (&["--against", "HEAD", "--core", "0"], "--core"),
        (&["--against", "HEAD", "--seconds", "0"], "--seconds"),
        (&["--against", "HEAD", "--genres", "none"], "nothing asked"),
        (
            &["--against", "HEAD", "--genres", "same", "--jobs", "32"],
            "--jobs",
        ),
        (
            &["--against", "HEAD", "--genres", "same", "--jobs", "7"],
            "--jobs",
        ),
        (&["--against", "HEAD"], "--long"),
        (
            &[
                "--against",
                "HEAD",
                "--genres",
                "none",
                "--instruments",
                "beep",
                "bell",
                "gong",
            ],
            "--long",
        ),
        (
            &["--against", "HEAD", "--genres", "same", "--seconds", "200"],
            "--long",
        ),
    ] {
        let (status, said) = said(&lab.clips(args).unwrap());
        assert_eq!(status, Some(2), "{args:?}: {said}");
        assert!(said.contains(says), "{args:?}: {said}");
    }
    let odd = lab.all.join(std::ffi::OsStr::from_bytes(b"out-\xff"));
    let mut asked = lab.script();
    asked.arg("--out").arg(&odd);
    asked.args(["--against", "HEAD", "--genres", "same"]);
    let (status, text) = said(&asked.output().unwrap());
    assert_eq!(status, Some(2), "{text}");
    assert!(text.contains("UTF-8") && !odd.exists(), "{text}");

    lab.git(&["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(lab.repo.join("new.txt"), "no commit has this").unwrap();
    let (status, text) = said(
        &lab.clips(&["--against", "HEAD", "--genres", "same"])
            .unwrap(),
    );
    assert_eq!(status, Some(2), "{text}");
    assert!(text.contains("new.txt"), "{text}");
    std::fs::remove_file(lab.repo.join("new.txt")).unwrap();
    std::fs::write(lab.repo.join("songs.json"), "{}").unwrap();
    let (status, text) = said(
        &lab.clips(&["--against", "HEAD", "--genres", "same"])
            .unwrap(),
    );
    assert_eq!(status, Some(2), "{text}");
    assert_eq!(lab.rounds(), Vec::<String>::new());
}

/// Two recordings are the same when every sample is, and different when
/// one sample is one higher; the README says which pair is which, and of
/// the pair that differs what changed in its band. Both commits are
/// recorded as git has them: the checkout's ignored file reaches no build
/// (the stand-in cargo would refuse it). A genre only BEFORE has is
/// named. And what the run kept for itself is gone when it ends, from the
/// one place a relative CLIPS_WORK means wherever the command is run (here
/// the checkout's own top), with nothing there that was not the run's
/// touched: an old Cargo.lock beside a folder Cargo stays.
#[test]
fn a_pair_is_the_same_only_when_every_sample_is() {
    let lab = lab("verdicts");
    let mut asked = lab.script();
    // Where the runs work is the checkout's own top, where an old
    // Cargo.lock and a folder Cargo are: neither is the command's.
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let lock = std::fs::File::options()
        .append(true)
        .open(lab.repo.join("Cargo.lock"));
    lock.unwrap().set_modified(long_ago).unwrap();
    asked.env("CLIPS_WORK", ".");
    asked.current_dir(&lab.all);
    asked.arg("--out").arg(lab.all.join("out"));
    asked.args(["--against", "deaf", "--genres", "same,changed"]);
    asked.args(["--seeds", "1", "--seconds", "1", "--core", "drums"]);
    let (status, text) = said(&asked.output().unwrap());
    assert_eq!(status, Some(0), "{text}");
    assert_eq!(lab.rounds(), ["round-1"]);
    let readme = lab.text("round-1", "README.md");
    for says in [
        "Same 1, full band: sample-identical\n",
        "Same 1, core (drums): sample-identical\n",
        "Changed 1, full band: DIFFERENT\n",
        "Changed 1, core (drums): DIFFERENT\n",
        "2 sample-identical, 2 different",
        "- Changed 1, full band: drums: 5 notes (was 4); bass: 5 notes (was 4)\n",
        "**Old is gone**",
        "Stale if the branch has moved",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    let heads = lab.text("round-1", "HEADS.txt");
    assert!(
        heads.contains(lab.git(&["rev-parse", "two"]).trim()),
        "{heads}"
    );
    assert!(
        heads.contains(lab.git(&["rev-parse", "deaf"]).trim()),
        "{heads}"
    );
    // The two full-band recordings of the pair that differs: one sample.
    let pcm = |file: &str| std::fs::read(lab.all.join("out/round-1").join(file)).unwrap();
    let (new, old) = (
        pcm("changed-01-full-after.flac"),
        pcm("changed-01-full-before.flac"),
    );
    assert_eq!(new.iter().zip(&old).filter(|(a, b)| a != b).count(), 1);
    assert_eq!(
        pcm("same-01-full-after.flac"),
        pcm("same-01-full-before.flac")
    );
    assert!(lab.repo.join("Cargo.lock").exists() && lab.repo.join("Cargo/kept.txt").exists());
    assert!(!lab.repo.join("gameta-clips-runs").exists());
    assert!(!lab.all.join("gameta-clips-runs").exists());
    assert_eq!(lab.git(&["status", "--porcelain"]), "");
    assert_eq!(lab.git(&["worktree", "list"]).lines().count(), 1);
}

/// A recording whose curve goes over the ceiling between its samples
/// fails the round though every sample of it is under full scale: status
/// 1, a folder called failed, a README that begins with the file and its
/// true peak, and both figures in the list of files. So does one that is
/// over by less than the two places a level is written with.
#[test]
fn a_true_peak_over_the_ceiling_fails_the_round() {
    let lab = lab("over");
    lab.git(&["checkout", "-q", "three"]);
    let asked = [
        "--against",
        "HEAD",
        "--genres",
        "loud,same",
        "--seeds",
        "1",
        "--seconds",
        "1",
    ];
    let (status, text) = said(&lab.clips(&asked).unwrap());
    assert_eq!(status, Some(1), "{text}");
    assert_eq!(lab.rounds(), ["round-1.failed"]);
    let readme = lab.text("round-1.failed", "README.md");
    assert!(readme.contains("THIS ROUND FAILED"), "{readme}");
    for says in [
        "- loud-01-full-after.flac: true peak +0.9",
        "- loud-01-full-before.flac: true peak +0.9",
        "over the ceiling of -1 dBTP",
        "Loud 1, full band: sample-identical, AFTER OVER (+0.9",
        "Same 1, full band: sample-identical\n",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    assert!(
        !readme.contains("same-01-full-after.flac: true peak"),
        "{readme}"
    );
    let files = lab.text("round-1.failed", "files.tsv");
    let loud = files.lines().find(|l| l.starts_with("loud-01-full-after"));
    // After its name and hash: its true peak, its loudest sample, its length.
    let figures = loud.unwrap().split('\t').skip(2).flat_map(str::parse);
    let figures: Vec<f32> = figures.collect();
    assert!(
        matches!(figures.as_slice(), [t, s, 1.0] if *t > 0.8 && *s < -2.0),
        "{files}"
    );
    // Over by less than a hundredth of a dB is over: nothing is rounded
    // before it is compared, and what is written shows which side it is.
    let edge = [
        "--against",
        "HEAD",
        "--genres",
        "edge",
        "--seeds",
        "1",
        "--seconds",
        "1",
    ];
    let (status, text) = said(&lab.clips(&edge).unwrap());
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-2.failed", "README.md");
    let says = "- edge-01-full-after.flac: true peak -0.998 dBTP, over the ceiling of -1 dBTP";
    assert!(readme.contains(says), "{readme}");
}

/// A round with a new genre in it also records, the same seeds, every
/// genre both commits have, so that it shows they did not move; with
/// `--alone` it does not, and says that nothing in it shows that. A new
/// genre's core that rests (it has no before) is said to be silent, a
/// genre recorded with it whose bands have no such layer is said to have
/// no core, and the round is whole.
#[test]
fn a_new_genre_is_recorded_with_the_genres_both_commits_have() {
    let lab = lab("new");
    let asked = [
        "--against",
        "deaf",
        "--genres",
        "fresh",
        "--seeds",
        "1",
        "--seconds",
        "1",
    ];
    let (status, text) = said(
        &lab.clips(&[&asked[..], &["--core", "lead"]].concat())
            .unwrap(),
    );
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-1", "README.md");
    for says in [
        "**Fresh is new**",
        "Fresh 1, full band: NEW, no before\n",
        "Fresh 1, core (lead): NEW, no before, SILENT",
        "recorded too, though not asked for by name: Same, Changed.",
        "Same 1, full band: sample-identical\n",
        "Changed 1, full band: DIFFERENT\n",
        "Changed 1, core (lead): NOT RECORDED: no band of the song has it, on either side\n",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    let (status, text) = said(&lab.clips(&[&asked[..], &["--alone"]].concat()).unwrap());
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-2", "README.md");
    assert!(readme.contains("nothing in this round shows"), "{readme}");
    let kept = names_in(&lab.all.join("out/round-2"));
    assert!(
        kept.contains(&"fresh-01-full-after.flac".to_string()),
        "{kept:?}"
    );
    assert!(
        !kept.iter().any(|name| name.starts_with("same")),
        "{kept:?}"
    );
}

/// What BEFORE must be able to do for what was asked is tried on it
/// before any recording is made, by doing it: a commit with no `--solo`,
/// one that hears only the last of several, one with no phrases are each
/// refused in words with nothing recorded; one that hears several
/// together is recorded though it has nothing else that is new, a core
/// with a layer that rests too. And an instrument BEFORE plays on another
/// note than AFTER is refused before any song is recorded; on the same
/// note it is a pair.
#[test]
fn what_before_cannot_do_is_found_before_anything_is_recorded() {
    let lab = lab("can");
    let song = ["--genres", "same", "--seeds", "1", "--seconds", "1"];
    let beep = ["--genres", "none", "--instruments", "beep"];
    for (n, (against, asked, says)) in [
        (
            "one",
            [&song[..], &["--core", "drums,bass"]].concat(),
            "it records bass alone",
        ),
        (
            "zero",
            [&song[..], &["--core", "bass"]].concat(),
            "cannot record bass alone",
        ),
        (
            "one",
            beep.to_vec(),
            "cannot record an instrument's phrases",
        ),
        ("broken", song.to_vec(), "does not build"),
    ]
    .into_iter()
    .enumerate()
    {
        let asked = [&["--against", against][..], &asked].concat();
        let (status, text) = said(&lab.clips(&asked).unwrap());
        assert_eq!(status, Some(1), "{asked:?}: {text}");
        let round = format!("round-{}.failed", n + 1);
        let readme = lab.text(&round, "README.md");
        assert!(readme.contains("THIS ROUND FAILED"), "{asked:?}: {text}");
        assert!(
            readme.contains(says),
            "{asked:?}: no {says:?} in:\n{readme}"
        );
        let kept = names_in(&lab.all.join("out").join(&round));
        assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
    }
    let asked = [&["--against", "half"][..], &song, &["--core", "drums,bass"]].concat();
    let (status, text) = said(&lab.clips(&asked).unwrap());
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-5", "README.md");
    for says in [
        "Same 1, core (drums + bass): sample-identical",
        // (It has no --genres either: its genres are read off what it
        // says when asked for one it has not.)
        "**Old is gone**",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    // A core with a layer that rests is recorded as it is: whether BEFORE
    // hears several is tried on two layers that sound.
    let asked = [&["--against", "half"][..], &song, &["--core", "drums,lead"]].concat();
    let (status, text) = said(&lab.clips(&asked).unwrap());
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-6", "README.md");
    let says = "Same 1, core (drums + lead): sample-identical";
    assert!(readme.contains(says), "{readme}");

    // An instrument BEFORE plays on another note than it was asked for is
    // found before any song is recorded.
    let asked = [
        &["--against", "deaf"][..],
        &song,
        &["--instruments", "beep"],
    ]
    .concat();
    let (status, text) = said(&lab.clips(&asked).unwrap());
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-7.failed", "README.md");
    let says = "plays beep on note 41 when asked for note 40";
    assert!(readme.contains(says), "{readme}");
    // (The two recordings of the instrument are kept: they are the proof.)
    let kept = names_in(&lab.all.join("out/round-7.failed"));
    assert!(
        !kept.iter().any(|name| name.starts_with("same")),
        "{kept:?}"
    );
    // On the same note it is a pair; and one whose phrases are other
    // phrases differs, and the README says that (not "the sound").
    let both = ["--genres", "none", "--instruments", "beep"];
    let (status, text) = said(
        &lab.clips(&[&["--against", "two"][..], &both].concat())
            .unwrap(),
    );
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-8", "README.md");
    let says = "beep alone on MIDI note 40: sample-identical";
    assert!(readme.contains(says), "{readme}");
    let bell = [
        "--against",
        "deaf",
        "--genres",
        "none",
        "--instruments",
        "bell",
    ];
    let (status, text) = said(&lab.clips(&bell).unwrap());
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-9", "README.md");
    let says = "the phrases are not the same: 1 sounds in turn after, 2 before";
    assert!(readme.contains(says), "{readme}");
}

/// The first samples of a recording a round kept (the stand-in for flac
/// keeps the WAV file as it is: 44 bytes, then the samples).
fn samples(lab: &Lab, round: &str, file: &str) -> Vec<i16> {
    let bytes = std::fs::read(lab.all.join("out").join(round).join(file)).unwrap_or_default();
    let samples = bytes.as_chunks::<2>().0.iter().skip(22).take(4);
    samples.map(|pair| i16::from_le_bytes(*pair)).collect()
}

/// One song of each genre named, a second of it, asked against `against`
/// with `more`: the run's status and what it said.
fn stems(lab: &Lab, against: &str, genres: &str, more: &[&str]) -> (Option<i32>, String) {
    let asked = ["--against", against, "--genres", genres];
    let span = ["--seeds", "1", "--seconds", "1"];
    let run = lab.clips(&[&asked[..], &span, more].concat());
    run.map_or_else(|e| (None, e.to_string()), |out| said(&out))
}

/// On commits whose band has chairs (their `--band` numbers its tracks
/// and `--solo` takes a number) a stem is a chair: one export with a
/// `--solo` for each of its tracks, never a sum of recordings, named by
/// the chair's number and its first track; the tracks of no chair are
/// one stem; a stem that rests is silence and no failure; chairs are
/// paired by their number, and one only AFTER has is its alone. A core
/// names chairs by number: one that names a chair no song of the round
/// has on either side fails the round with nothing recorded, and where
/// one song has it and another has not, that other is said to have none.
/// A commit that hears only the last of several
/// `--solo` is refused for a chair of two tracks before anything is
/// recorded, and recorded where every chair is one track.
#[test]
fn a_stem_of_a_band_of_chairs_is_a_chair_in_one_export() {
    let lab = lab("chairs");
    lab.git(&["checkout", "-q", "seated"]);
    let (status, text) = stems(&lab, "chairs", "same,kit,side", &["--stems", "--core", "1"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-1", "README.md");
    for says in [
        "Same 1, full band: sample-identical\n",
        "Same 1, core (chair 1): sample-identical\n",
        "Same 1, stem chair 1 (drums): sample-identical\n",
        "Same 1, stem chair 2 (bass): sample-identical\n",
        "Same 1, stem chair 3 (lead): sample-identical, SILENT",
        "Kit 1, full band: sample-identical\n",
        "Kit 1, stem chair 1 (kick), BEFORE's chair 1 (kick +1): DIFFERENT\n",
        "Kit 1, stem chair 2 (snare), BEFORE's chair 2 (bass): DIFFERENT\n",
        "Kit 1, stem chair 3 (bass): AFTER only, not paired\n",
        "Side 1, stem beside the chairs (click): sample-identical\n",
        "1 of one side only (not paired)",
        "AFTER: its band has chairs: a `--solo N` for each chair's tracks",
        "BEFORE: its band has chairs: a `--solo N` for each chair's tracks",
        "No stems were summed.",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    assert!(!readme.contains("--solo LAYER"), "{readme}");
    // A chair of two tracks is both in the one export; each alone is its own.
    for (file, heard) in [
        ("kit-01-stem-chair-1-kick+1-before.flac", [2000, 0, 1000, 0]),
        ("kit-01-stem-chair-1-kick-after.flac", [2000, 0, 0, 0]),
        ("kit-01-stem-chair-2-snare-after.flac", [0, 0, 1000, 0]),
        (
            "kit-01-stem-chair-3-bass-after.flac",
            [500, -500, 500, -500],
        ),
        (
            "side-01-stem-beside-the-chairs-click-after.flac",
            [100, 0, 0, 0],
        ),
        ("same-01-core-after.flac", [3000, 3000, -3000, -3000]),
    ] {
        assert_eq!(samples(&lab, "round-1", file), heard, "{file}");
    }

    let (status, text) = stems(&lab, "last", "kit", &["--stems"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-2.failed", "README.md");
    let says = "cannot record several tracks heard together in one export: with --solo 1 --solo 2 it records 2 alone";
    assert!(readme.contains(says), "{readme}");
    let kept = names_in(&lab.all.join("out/round-2.failed"));
    assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
    let (status, text) = stems(&lab, "last", "same", &["--stems", "--core", "2"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-3", "README.md");
    let says = "Same 1, core (chair 2): sample-identical\n";
    assert!(readme.contains(says), "{readme}");
    // A core by layers' words, where neither commit has layers.
    let (status, text) = stems(&lab, "chairs", "same", &["--core", "drums"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-4.failed", "README.md");
    assert!(readme.contains("name chairs by number"), "{readme}");
    // A core of a chair no band of the song has, on either side: what was
    // asked for would not be in the round, so there is no round.
    let (status, text) = stems(&lab, "chairs", "same,kit", &["--core", "99"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-5.failed", "README.md");
    let says = "--core 99: nothing of it in any song of the round, on either side";
    assert!(readme.contains("THIS ROUND FAILED"), "{readme}");
    assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    let kept = names_in(&lab.all.join("out/round-5.failed"));
    assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
    // In one song of two it is recorded, and the other is said to have
    // none: a second chair, which Same has and Side (one chair, a track
    // beside it) has not.
    let (status, text) = stems(&lab, "chairs", "same,side", &["--core", "2"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-6", "README.md");
    for says in [
        "Same 1, core (chair 2): sample-identical\n",
        "Side 1, core (chair 2): NOT RECORDED: no band of the song has it, on either side\n",
        "Side 1: no core of AFTER",
        "Side 1: no core of BEFORE",
        "; 1 not recorded (no band of the song has it).",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
}

/// On commits whose band has layers (their `--band` begins each line
/// with its layer's word, which `--solo` takes) a stem is a layer that
/// has a part, named by its word and paired by it. Which kind a commit
/// is, is read off what its app prints: one too old to say its band is
/// refused for stems in words, and a core by chairs' numbers is refused
/// where neither commit has chairs. A core of layers no band of the
/// round's songs has on either side fails the round with nothing
/// recorded, and so do stems where no song has one on either side; a
/// core with one layer of the band's in it is recorded, the others
/// resting.
#[test]
fn a_stem_of_a_band_of_layers_is_a_layer() {
    let lab = lab("layers");
    let (status, text) = stems(&lab, "deaf", "same,changed", &["--stems"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-1", "README.md");
    for says in [
        "Same 1, stem drums layer: sample-identical\n",
        "Same 1, stem bass layer: sample-identical\n",
        "Same 1, stem lead layer: sample-identical, SILENT",
        "Changed 1, stem bass layer: DIFFERENT\n",
        "AFTER: its band has layers: a `--solo LAYER` for each layer",
        "BEFORE: its band has layers: a `--solo LAYER` for each layer",
        "No stems were summed.",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    assert!(!readme.contains("--solo N"), "{readme}");
    let heard = samples(&lab, "round-1", "same-01-stem-bass-before.flac");
    assert_eq!(heard, [1000, -1000, 1000, -1000]);
    for (n, against, asked, says) in [
        (2, "half", &["--stems"][..], "cannot say its band"),
        (3, "deaf", &["--core", "1"], "name layers by word"),
        // A layer no band of the song has, on either side: there would
        // be no core in the round.
        (
            4,
            "deaf",
            &["--core", "guitars"],
            "--core guitars: nothing of it in any song of the round, on either side",
        ),
    ] {
        let (status, text) = stems(&lab, against, "same", asked);
        assert_eq!(status, Some(1), "{text}");
        let round = format!("round-{n}.failed");
        let readme = lab.text(&round, "README.md");
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
        let kept = names_in(&lab.all.join("out").join(&round));
        assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
    }
    // A core of layers the song's band has one of is recorded, the other
    // resting.
    let (status, text) = stems(&lab, "deaf", "same", &["--core", "drums,guitars"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-5", "README.md");
    let says = "Same 1, core (drums + guitars): sample-identical\n";
    assert!(readme.contains(says), "{readme}");
    // And stems of a song whose only track is in no layer, on either
    // side, are none: refused the same way.
    lab.git(&["checkout", "-q", "layered"]);
    let (status, text) = stems(&lab, "layered", "beside", &["--stems"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-6.failed", "README.md");
    let says = "--stems: no stem of any song of the round, on either side";
    assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    let kept = names_in(&lab.all.join("out/round-6.failed"));
    assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
}

/// That a song has the core is known, never taken for granted. A BEFORE
/// too old to say its band (`half`: no `--band`) records what it is asked
/// for, and that is no word that the core is in its song: it has it only
/// where its recording is not silent. So a core that no band AFTER says
/// has, and that BEFORE records as silence in every song, fails the round
/// once it is recorded (the recordings kept: they are what shows it); one
/// BEFORE is heard to play is its alone in a good round; one AFTER's band
/// has is in the round though it rests on both sides; and in a round that
/// has the core in another song, a song of silence is said to be that.
/// With neither commit able to say its band nothing is recorded at all:
/// AFTER must say its own.
#[test]
fn a_core_is_in_a_song_only_where_that_is_known() {
    let lab = lab("known");
    let (status, text) = stems(&lab, "half", "same", &["--core", "guitars"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-1.failed", "README.md");
    for says in [
        "THIS ROUND FAILED",
        "--core guitars: nothing of it in any song of the round, on either side: no band of AFTER has what it names; BEFORE (",
        ") cannot say its band (it has no `--band`), and what it recorded for the core is silence",
        "Same 1, core (guitars): BEFORE only, not paired, SILENT (BEFORE cannot say its band",
        "Same 1: no core of AFTER",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    let kept = names_in(&lab.all.join("out/round-1.failed"));
    let core = |side: &str| kept.contains(&format!("same-01-core-{side}.flac"));
    assert!(core("before") && !core("after"), "{kept:?}");
    assert_eq!(
        samples(&lab, "round-1.failed", "same-01-core-before.flac"),
        [0; 4]
    );

    // A layer AFTER's band says it has is in the round, resting.
    let (status, text) = stems(&lab, "half", "same", &["--core", "lead"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-2", "README.md");
    let says =
        "Same 1, core (lead): sample-identical, SILENT (nothing of it plays in these seconds)";
    assert!(readme.contains(says), "{readme}");
    // And with it in one song of the round, another where no band is said
    // to have it and BEFORE records silence is no failure, and is said.
    let (status, text) = stems(&lab, "half", "same,changed", &["--core", "lead"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-3", "README.md");
    for says in [
        "Same 1, core (lead): sample-identical, SILENT (nothing of it plays in these seconds)",
        "Changed 1, core (lead): BEFORE only, not paired, SILENT (BEFORE cannot say its band",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    assert!(!readme.contains("THIS ROUND FAILED"), "{readme}");

    // What BEFORE is heard to play, where no band of AFTER has it, is in
    // the round: BEFORE's alone.
    lab.git(&["checkout", "-q", "thin"]);
    let (status, text) = stems(&lab, "half", "changed", &["--core", "drums"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-4", "README.md");
    let says = "Changed 1, core (drums): BEFORE only, not paired\n";
    assert!(readme.contains(says), "{readme}");
    assert_eq!(
        samples(&lab, "round-4", "changed-01-core-before.flac"),
        [3000, 3000, -3000, -3000]
    );
    // Silence there fails that round as it failed the first.
    let (status, text) = stems(&lab, "half", "changed", &["--core", "guitars"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-5.failed", "README.md");
    let says = "--core guitars: nothing of it in any song of the round, on either side";
    assert!(readme.contains(says), "{readme}");

    // Neither commit can say its band: refused, with nothing recorded.
    lab.git(&["checkout", "-q", "mute"]);
    let (status, text) = stems(&lab, "half", "same", &["--core", "guitars"]);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-6.failed", "README.md");
    let says = "AFTER cannot say its band";
    assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    let kept = names_in(&lab.all.join("out/round-6.failed"));
    assert!(!kept.iter().any(|name| name.ends_with(".flac")), "{kept:?}");
}

/// AFTER with chairs against BEFORE with layers: a chair and a layer are
/// a pair only in a song where the two bands, as each app prints its
/// own, come to as many chairs as layers holding tracks of the same
/// names in the same order; then in that order, each side heard as its
/// own `--solo` takes it (a chair of two tracks against the layer they
/// were in), and a core named either way is each side's of the pair. In
/// a song where they do not (a chair more than there were layers) the
/// whole bands are a pair still, every stem is recorded under its own
/// side's name and the README says they are not paired and why: no
/// pairing is made up.
#[test]
fn a_chair_and_a_layer_are_a_pair_only_where_both_bands_say_so() {
    let lab = lab("mixed");
    lab.git(&["checkout", "-q", "chairs"]);
    let asked = ["--stems", "--core", "1,2"];
    let (status, text) = stems(&lab, "layered", "same,changed,kit", &asked);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-1", "README.md");
    for says in [
        "Same 1, core (chair 1 + chair 2): sample-identical\n",
        "Same 1, stem chair 1 (drums), BEFORE's drums layer: sample-identical\n",
        "Same 1, stem chair 3 (lead), BEFORE's lead layer: sample-identical, SILENT",
        "Changed 1, stem chair 2 (bass), BEFORE's bass layer: DIFFERENT\n",
        "Kit 1, stem chair 1 (kick +1), BEFORE's drums layer: sample-identical\n",
        "Kit 1, stem chair 2 (bass), BEFORE's bass layer: sample-identical\n",
        "AFTER: its band has chairs: a `--solo N` for each chair's tracks",
        "BEFORE: its band has layers: a `--solo LAYER` for each layer",
        "BEFORE: its band has layers: a `--solo LAYER` for the layers paired with them",
        "So paired: 3 of 3 songs.",
        "No stems were summed.",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    assert!(!readme.contains("not paired"), "{readme}");
    for file in [
        "kit-01-stem-chair-1-kick+1-after.flac",
        "kit-01-stem-drums-before.flac",
    ] {
        assert_eq!(samples(&lab, "round-1", file), [2000, 0, 1000, 0], "{file}");
    }
    // A core by layers' words: AFTER's is of the chairs paired with them.
    let (status, text) = stems(&lab, "layered", "same", &["--core", "bass"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-2", "README.md");
    let says = "Same 1, core (bass): sample-identical\n";
    assert!(readme.contains(says), "{readme}");
    let heard = samples(&lab, "round-2", "same-01-core-after.flac");
    assert_eq!(heard, [1000, -1000, 1000, -1000]);

    // Three chairs where there were two layers: nothing says which is which.
    lab.git(&["checkout", "-q", "seated"]);
    let (status, text) = stems(&lab, "layered", "kit", &["--stems", "--core", "1"]);
    assert_eq!(status, Some(0), "{text}");
    let readme = lab.text("round-3", "README.md");
    for says in [
        "**Kit 1: stems NOT PAIRED** (AFTER's band has 3 chairs with tracks and BEFORE's 2 layers)",
        "So paired: 0 of 1 songs.",
        "Kit 1, full band: sample-identical\n",
        "Kit 1, stem chair 1 (kick): AFTER only, not paired\n",
        "Kit 1, stem chair 2 (snare): AFTER only, not paired\n",
        "Kit 1, stem chair 3 (bass): AFTER only, not paired\n",
        "Kit 1, stem drums layer: BEFORE only, not paired\n",
        "Kit 1, stem bass layer: BEFORE only, not paired\n",
        "Kit 1, core (chair 1): AFTER only, not paired\n",
        "Kit 1: no core of BEFORE",
        "1 pairs: **1 sample-identical, 0 different**",
    ] {
        assert!(readme.contains(says), "no {says:?} in:\n{readme}");
    }
    let kept = names_in(&lab.all.join("out/round-3"));
    for file in [
        "kit-01-stem-chair-2-snare-after.flac",
        "kit-01-stem-drums-before.flac",
        "kit-01-core-after.flac",
    ] {
        assert!(kept.contains(&file.to_string()), "{kept:?}");
    }
    assert!(
        !kept.contains(&"kit-01-core-before.flac".to_string()),
        "{kept:?}"
    );
    // (BEFORE's layer of two parts is one stem, as its `--solo` has it.)
    let heard = samples(&lab, "round-3", "kit-01-stem-drums-before.flac");
    assert_eq!(heard, [2000, 0, 1000, 0]);
}

/// Every run has a folder of its own, and one that fails says so,
/// however it fails: a commit that does not build, an export that dies
/// by a signal, a run that is told to stop half way (this test's own
/// child, by the pid it was given when it started it). Each ends with a
/// folder `round-N.failed` whose README begins with what failed; N is
/// one more than any round there (whole, failed, unfinished) and what
/// was there is as it was. Two runs at once into one folder have a round
/// each. Nothing is left where the runs worked, not even what a run
/// killed outright before them left there, and the checkout is as it was
/// found.
#[test]
fn every_run_has_a_new_round_and_a_failed_one_says_why() {
    let lab = lab("rounds");
    let song = ["--genres", "same", "--seeds", "1", "--seconds", "1"];
    // What a run that was killed outright left where the runs work: its
    // folder, and beside it the file it held while it lived.
    // Beside it and around it, what is nobody's run: an old Cargo.lock
    // by a folder Cargo, sessions.lock by sessions, and in the runs' own
    // folder a lock whose name is not a run's. None is the command's.
    let work = lab.all.join("work");
    let runs = work.join("gameta-clips-runs");
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let dead = runs.join("a-checkout-r3-20261119-101500-0a1b2c3d");
    let others = [
        work.join("Cargo"),
        work.join("sessions"),
        runs.join("notes"),
    ];
    for folder in others.iter().chain([&dead]) {
        std::fs::create_dir_all(folder.join("kept")).unwrap();
        let lock = std::fs::File::create(format!("{}.lock", folder.display())).unwrap();
        lock.set_modified(long_ago).unwrap();
    }
    let failed = |n: u32, status: i32, out: &Output, says: &str| {
        let (code, text) = said(out);
        assert_eq!(code, Some(status), "run {n}: {text}");
        let round = lab.all.join(format!("out/round-{n}.failed"));
        let readme = lab.text(&format!("round-{n}.failed"), "README.md");
        assert!(readme.contains("THIS ROUND FAILED"), "run {n}: {text}");
        assert!(readme.contains(says), "run {n}: no {says:?} in:\n{readme}");
        assert!(text.contains(&round.display().to_string()), "{text}");
    };
    let broken = [&["--against", "broken"][..], &song].concat();
    failed(1, 1, &lab.clips(&broken).unwrap(), "does not build");
    // A round somebody kept, and one that was stopped half way.
    let kept = lab.all.join("out/round-7");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join("song.flac"), "kept").unwrap();
    std::fs::create_dir_all(lab.all.join("out/round-9.part")).unwrap();
    lab.git(&["checkout", "-q", "three"]);
    let new = [
        "--against",
        "two",
        "--alone",
        "--seeds",
        "1",
        "--seconds",
        "1",
    ];
    // (One at a time: no two of these exports are ever alive together.)
    let dying = [&new[..], &["--genres", "dying", "--jobs", "1"]].concat();
    let says = "dying-01-full-after: the export failed (status -9)";
    failed(10, 1, &lab.clips(&dying).unwrap(), says);
    // A run told to stop while an export is going: begun here, and
    // signalled by the pid of the child this test itself began.
    let mark = lab.all.join("the slow export has begun");
    let mut run = lab.script();
    run.arg("--out").arg(lab.all.join("out")).args(new);
    run.args(["--genres", "slow"]).env("CLIPS_TEST_MARK", &mark);
    run.stdout(std::process::Stdio::piped());
    run.stderr(std::process::Stdio::piped());
    let run = run.spawn().unwrap();
    let begun = std::time::Instant::now();
    while !mark.exists() && begun.elapsed().as_secs() < 120 {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(mark.exists(), "the slow export never began");
    let told = Command::new("kill")
        .arg("-TERM")
        .arg(run.id().to_string())
        .status();
    assert!(told.is_ok_and(|s| s.success()), "the run was gone already");
    // (And again while it clears up: the round is finished all the same.)
    std::thread::sleep(std::time::Duration::from_millis(200));
    let _ = Command::new("kill")
        .arg("-TERM")
        .arg(run.id().to_string())
        .status();
    let out = run.wait_with_output().unwrap();
    assert!(begun.elapsed().as_secs() < 50, "it waited for the export");
    failed(11, 130, &out, "this run was stopped before it was done");
    // Two at once.
    let asked = [&["--against", "two"][..], &song].concat();
    let mut both = Vec::new();
    for _ in 0..2 {
        let mut c = lab.script();
        c.arg("--out").arg(lab.all.join("out")).args(&asked);
        both.push(c.stdout(std::process::Stdio::piped()).spawn().unwrap());
    }
    for run in both {
        let (status, text) = said(&run.wait_with_output().unwrap());
        assert_eq!(status, Some(0), "{text}");
    }
    assert_eq!(
        lab.rounds(),
        [
            "round-1.failed",
            "round-10.failed",
            "round-11.failed",
            "round-12",
            "round-13",
            "round-7",
            "round-9.part"
        ]
    );
    assert_eq!(std::fs::read(kept.join("song.flac")).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 1);
    assert_eq!(
        names_in(&work),
        [
            "Cargo",
            "Cargo.lock",
            "gameta-clips-runs",
            "sessions",
            "sessions.lock"
        ]
    );
    assert_eq!(names_in(&runs), ["notes", "notes.lock"]);
    assert!(others.iter().all(|folder| folder.join("kept").exists()));
    assert_eq!(lab.git(&["status", "--porcelain"]), "");
    assert_eq!(lab.git(&["worktree", "list"]).lines().count(), 1);
}

/// A run on the build server (here a stand-in for koh, whose server is a
/// folder) leaves nothing there when it ends; and when what it made there
/// cannot be removed, the round says so and fails, with its recordings
/// kept and judged as they are.
#[test]
fn what_stays_on_the_server_fails_the_round_and_is_said() {
    let lab = lab("server");
    let server = lab.all.join("server");
    let run = |keeps: bool| {
        let mut c = lab.script();
        c.env("CLIPS_SERVER", "pretend").env("KOH_HOME", &server);
        if keeps {
            c.env("KOH_KEEPS", "1");
        }
        c.arg("--out").arg(lab.all.join("out"));
        c.args([
            "--against",
            "deaf",
            "--genres",
            "same",
            "--seeds",
            "1",
            "--seconds",
            "1",
        ]);
        said(&c.output().unwrap())
    };
    let (status, text) = run(false);
    assert_eq!(status, Some(0), "{text}");
    let says = "Same 1, full band: sample-identical";
    assert!(lab.text("round-1", "README.md").contains(says), "{text}");
    assert_eq!(
        names_in(&server.join("gameta-clips")),
        Vec::<String>::new()
    );

    let (status, text) = run(true);
    assert_eq!(status, Some(1), "{text}");
    let readme = lab.text("round-2.failed", "README.md");
    assert!(readme.contains("NOT REMOVED on the server"), "{readme}");
    assert!(readme.contains(says), "{readme}");
    let kept = names_in(&lab.all.join("out/round-2.failed"));
    assert!(
        kept.contains(&"same-01-full-after.flac".to_string()),
        "{kept:?}"
    );
    assert_eq!(names_in(&server.join("gameta-clips")).len(), 1);
}

/// The stand-ins and the script signal no process they did not start:
/// none of them asks who its parent is or names a group or a program to
/// kill, in any words. And the stand-in app's export that dies, begun
/// here by this test (so its parent is this test, not a rendering),
/// kills itself and nothing else: it ends by signal 9 having written
/// nothing, and this test goes on.
#[test]
fn the_stand_in_app_signals_nothing_but_itself() {
    let here = Path::new(HERE);
    for file in [
        "tests/clips/layers.py",
        "tests/clips/cargo",
        "tests/clips/flac",
        "tests/clips/koh",
        "../../scripts/clips.py",
    ] {
        let source = std::fs::read_to_string(here.join(file)).unwrap();
        for word in ["getppid", "killpg", "pkill", "killall", "process_group"] {
            assert!(!source.contains(word), "{file} has {word}");
        }
        // (By number only the stand-in app, and only itself: below.)
        let by_number = source.contains("os.kill(") || source.contains("send_signal(");
        assert!(!by_number || file == "tests/clips/layers.py", "{file}");
    }
    let app = std::fs::read_to_string(here.join("tests/clips/layers.py")).unwrap();
    let kills: Vec<&str> = app.lines().filter(|l| l.contains("os.kill(")).collect();
    assert_eq!(kills.len(), 1, "{kills:?}");
    assert!(
        kills.iter().all(|l| l.contains("os.kill(os.getpid(), ")),
        "{kills:?}"
    );

    let lab = lab("stand-in");
    lab.git(&["checkout", "-q", "three"]);
    let wav = lab.all.join("dying.wav");
    let mut export = Command::new("python3");
    export.arg("-I").arg(lab.repo.join("layers.py"));
    export.args([
        "--genre",
        "dying",
        "--seed",
        "1",
        "--seconds",
        "1",
        "--export",
    ]);
    let status = export.arg(&wav).status().unwrap();
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&status),
        Some(9)
    );
    assert!(!wav.exists());
}
