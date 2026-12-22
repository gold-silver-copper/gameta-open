//! A drum kit put together from the pieces of other kits: this kit's kick,
//! that kit's snare, a third's china, each piece with its own level and
//! tuning. It is plain data, owned by whoever made it ([`CustomKit`]: a
//! name and its pieces), kept nowhere else: two kits made from one
//! definition are two values, and dropping one frees all of it.
//!
//! In a song it is routes: [`CustomKit::place`] adds a node for each kit its
//! pieces come from (a [`Source`]: the drum machine, a modelled kit, the
//! chip kit, a storm kit), each made with its pieces' own levels and
//! tunings as every kit is ([`PieceTrims`](super::trims::PieceTrims)).
//! Each source kit is one node, so its pieces keep its playing rules (a
//! closed hat chokes the open hat beside it): two pieces that take one
//! piece of a kit at different trims are refused, in words. It gives back
//! where each piece goes ([`Placed`]); [`Placed::strike`] writes a stroke
//! of a piece as a note of its node.

use super::kit::Drum;
use super::modelled::Piece;
use super::{ChipDrums, Kit, Machine, ModelKit, Stroke, Word, chip};
use crate::instruments::KIT_PIECES;
use crate::fx::desk::{Desk, Track};
use crate::song::{Beat, NodeId, NodeRef, Note, NoteId, SongBuilder};

/// The most pieces a custom kit has.
pub const PIECES: usize = 64;
/// The most letters its name has.
pub const NAME_MAX: usize = 100;

/// A kit a custom kit's pieces are taken from: a row of one of the kit
/// kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Machine(Machine),
    /// (Kept apart: a modelled kit's drums are most of its size.)
    Model(Box<ModelKit>),
    Chip(ChipDrums),
    Kit(Kit),
}

/// What strikes a piece on its source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SourceHit {
    Machine(Word),
    Model(Piece),
    Chip(Word),
    Kit(Stroke),
}

/// A drum word's long name ("k": "kick").
fn long(word: &str) -> Option<&'static str> {
    KIT_PIECES.iter().find(|(w, _)| *w == word).map(|(_, n)| *n)
}

impl Source {
    /// Whether `other` is the same kit (its trims apart).
    fn same_kit(&self, other: &Source) -> bool {
        match (self, other) {
            (Source::Machine(a), Source::Machine(b)) => (a.preset, a.seed) == (b.preset, b.seed),
            (Source::Model(a), Source::Model(b)) => {
                (a.model, a.drums, a.name, a.seed) == (b.model, b.drums, b.name, b.seed)
            }
            (Source::Chip(a), Source::Chip(b)) => a.seed == b.seed,
            (Source::Kit(a), Source::Kit(b)) => (a.preset, a.seed) == (b.preset, b.seed),
            _ => false,
        }
    }

    /// The same kit with its piece `piece` at `db` and tuned `semitones`.
    fn trimmed(&self, piece: &str, db: f32, semitones: f32) -> Result<Source, String> {
        Ok(match self {
            Source::Machine(m) => Source::Machine(m.trim(piece, db, semitones)?),
            Source::Model(m) => Source::Model(Box::new(m.trim(piece, db, semitones)?)),
            Source::Chip(c) => Source::Chip(c.trim(piece, db, semitones)?),
            Source::Kit(k) => Source::Kit(k.trim(piece, db, semitones)?),
        })
    }

    /// The name the list gives it.
    pub fn name(&self) -> &'static str {
        match self {
            Source::Machine(m) => m.preset.name,
            Source::Model(k) => k.name,
            Source::Chip(_) => "chip kit",
            Source::Kit(k) => k.preset.name,
        }
    }

    /// Its pieces, by the names players use, and what strikes each.
    pub fn pieces(&self) -> Vec<(&'static str, SourceHit)> {
        match self {
            Source::Machine(m) => (m.preset.words.iter())
                .filter_map(|w| Some((long(w)?, SourceHit::Machine(Word::named(w)?))))
                .collect(),
            Source::Model(k) => (k.pieces().into_iter().enumerate())
                .filter_map(|(i, name)| {
                    let piece = u8::try_from(i).ok()?;
                    Some((name, SourceHit::Model(Piece { piece, tune: 0.0 })))
                })
                .collect(),
            Source::Chip(_) => (KIT_PIECES.iter())
                .filter_map(|(w, name)| {
                    let hit = Word::named(w)?;
                    chip::chip_drum(hit.word, 0.0)?;
                    Some((*name, SourceHit::Chip(hit)))
                })
                .collect(),
            Source::Kit(_) => (Drum::ALL.iter())
                .filter_map(|d| Some((long(d.word())?, SourceHit::Kit(Stroke::of(*d)))))
                .collect(),
        }
    }
}

/// A piece of a custom kit: the name players strike it by, the source it
/// is taken from (an index into the kit's sources), what that source calls
/// it and what strikes it there, and its level (dB) and tuning (semitones).
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub name: String,
    pub source: usize,
    pub piece: &'static str,
    hit: SourceHit,
    pub level: f32,
    pub tune: f32,
}

/// A custom kit's definition: made only by [`CustomKit::new`], so every one
/// can be played.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomKit {
    name: String,
    sources: Vec<Source>,
    pieces: Vec<Chosen>,
}

impl CustomKit {
    /// A kit called `name` of `pieces`: each the name players will strike
    /// it by, the source it is taken from, and what that source calls it.
    /// Refused, in words, where it cannot be played: no name, a name too
    /// long, no pieces or too many, two pieces of one name, a piece its
    /// source has not.
    pub fn new(name: &str, pieces: &[(&str, Source, &str)]) -> Result<CustomKit, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a kit needs a name".into());
        }
        if name.chars().count() > NAME_MAX {
            return Err(format!("a kit's name has at most {NAME_MAX} letters"));
        }
        if pieces.is_empty() || pieces.len() > PIECES {
            return Err(format!(
                "a kit has 1 to {PIECES} pieces: \"{name}\" has {} pieces",
                pieces.len()
            ));
        }
        let mut sources: Vec<Source> = Vec::new();
        let mut chosen: Vec<Chosen> = Vec::with_capacity(pieces.len());
        for (piece, from, its) in pieces {
            let piece = piece.trim();
            if piece.is_empty() {
                return Err(format!("the kit \"{name}\" has a piece with no name"));
            }
            if chosen.iter().any(|c| c.name == piece) {
                return Err(format!(
                    "the kit \"{name}\" has two pieces called \"{piece}\""
                ));
            }
            let Some((at, hit)) = from.pieces().into_iter().find(|(n, _)| n == its) else {
                return Err(format!(
                    "the kit \"{name}\" takes its \"{piece}\" from the {}'s \"{its}\", which it has not",
                    from.name()
                ));
            };
            let source = match sources.iter().position(|s| s == from) {
                Some(i) => i,
                None => {
                    sources.push(from.clone());
                    sources.len() - 1
                }
            };
            chosen.push(Chosen {
                name: piece.to_string(),
                source,
                piece: at,
                hit,
                level: 0.0,
                tune: 0.0,
            });
        }
        Ok(CustomKit {
            name: name.to_string(),
            sources,
            pieces: chosen,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its pieces, in the order a screen shows them.
    pub fn pieces(&self) -> &[Chosen] {
        &self.pieces
    }

    /// The kits its pieces are taken from, each once, in the order of the
    /// first piece taken from each.
    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    /// The piece called `name`, by its place in [`CustomKit::pieces`].
    pub fn piece(&self, name: &str) -> Option<usize> {
        self.pieces.iter().position(|p| p.name == name)
    }

    /// Piece `name` set `level` dB (-60 .. 12) and `tune` semitones
    /// (-24 .. 24); refused for a piece it has not or a value out of range.
    pub fn trim(&mut self, name: &str, level: f32, tune: f32) -> Result<(), String> {
        let (lo, hi) = super::trims::LEVELS;
        if !(level.is_finite() && (lo..=hi).contains(&level)) {
            return Err(format!("a piece's level is {lo} to {hi} dB, not {level}"));
        }
        let most = super::trims::TUNES;
        if !(tune.is_finite() && tune.abs() <= most) {
            return Err(format!(
                "a piece's tuning is -{most} to {most} semitones, not {tune}"
            ));
        }
        let Some(p) = self.pieces.iter_mut().find(|p| p.name == name) else {
            return Err(format!("the kit \"{}\" has no \"{name}\"", self.name));
        };
        (p.level, p.tune) = (level, tune);
        Ok(())
    }

    /// The nodes its pieces are placed on: each source kit once, with the
    /// trims of the pieces taken from it, and each piece's node. Refused
    /// where two pieces take one piece of a kit at different trims: one kit
    /// plays a piece at one trim, and a second node of it would split that
    /// piece from those it chokes.
    fn nodes(&self) -> Result<(Vec<Source>, Vec<usize>), String> {
        let mut nodes: Vec<(Source, Vec<Set>)> = Vec::new();
        let mut at = Vec::with_capacity(self.pieces.len());
        for p in &self.pieces {
            let Some(from) = self.sources.get(p.source) else {
                return Err(format!("the kit \"{}\" lost a source", self.name));
            };
            let k = match nodes.iter().position(|(n, _)| n.same_kit(from)) {
                Some(k) => k,
                None => {
                    nodes.push((from.clone(), Vec::new()));
                    nodes.len() - 1
                }
            };
            let Some((node, set)) = nodes.get_mut(k) else {
                return Err(format!("the kit \"{}\" lost a node", self.name));
            };
            match set.iter().find(|(q, ..)| *q == p.piece) {
                Some((_, db, st)) if (*db, *st) != (p.level, p.tune) => {
                    return Err(format!(
                        "the kit \"{}\" takes \"{}\" at two trims ({db} dB {st} st, \
                         and {} dB {} st for \"{}\"): one kit plays a piece at one trim",
                        self.name, p.piece, p.level, p.tune, p.name
                    ));
                }
                Some(_) => {}
                None => {
                    *node = node.trimmed(p.piece, p.level, p.tune)?;
                    set.push((p.piece, p.level, p.tune));
                }
            }
            at.push(k);
        }
        Ok((nodes.into_iter().map(|(n, _)| n).collect(), at))
    }

    /// Adds its nodes to `s` as `first`, `first + 1`... and gives back its
    /// routes; refused, with nothing added, where those ids would run past
    /// the last.
    pub fn place(&self, s: &mut SongBuilder, first: NodeId) -> Result<Placed, String> {
        let (sources, at) = self.nodes()?;
        let count = u32::try_from(sources.len()).unwrap_or(u32::MAX);
        if first.0.checked_add(count.saturating_sub(1)).is_none() {
            return Err(format!(
                "the kit \"{}\" needs {count} node ids from {}: past the last",
                self.name, first.0
            ));
        }
        let nodes = (sources.iter().enumerate())
            .map(|(k, source)| {
                let id = NodeId(first.0.saturating_add(k as u32));
                match source {
                    Source::Machine(m) => Placement::Machine(s.add_as(id, *m)),
                    Source::Model(m) => Placement::Model(s.add_as(id, **m)),
                    Source::Chip(c) => Placement::Chip(s.add_as(id, *c)),
                    Source::Kit(k) => Placement::Kit(s.add_as(id, *k)),
                }
            })
            .collect();
        let pieces = (self.pieces.iter().zip(at))
            .map(|(p, node)| (node, p.hit))
            .collect();
        Ok(Placed { nodes, pieces })
    }
}

/// A source piece set on a node: its name, level (dB) and tuning.
type Set = (&'static str, f32, f32);

/// A source's node in a song.
#[derive(Clone, Copy)]
enum Placement {
    Machine(NodeRef<Machine>),
    Model(NodeRef<ModelKit>),
    Chip(NodeRef<ChipDrums>),
    Kit(NodeRef<Kit>),
}

/// A custom kit in a song: its nodes, and for each piece its node and its
/// hit there.
#[derive(Clone)]
pub struct Placed {
    nodes: Vec<Placement>,
    pieces: Vec<(usize, SourceHit)>,
}

impl Placed {
    /// How many nodes it added.
    pub fn nodes(&self) -> usize {
        self.nodes.len()
    }

    /// A stroke of piece `piece` (its place in [`CustomKit::pieces`]) as
    /// note `id` from `at` for `len`, as hard as `vel`: false for a piece it
    /// has not.
    pub fn strike(
        &self,
        s: &mut SongBuilder,
        piece: usize,
        (id, at, len): (NoteId, Beat, Beat),
        vel: f32,
    ) -> bool {
        let Some(&(node, hit)) = self.pieces.get(piece) else {
            return false;
        };
        let Some(placement) = self.nodes.get(node) else {
            return false;
        };
        match (placement, hit) {
            (Placement::Machine(n), SourceHit::Machine(w)) => {
                s.note(*n, Note::new(at, len, w).id(id).velocity(vel));
            }
            (Placement::Model(n), SourceHit::Model(p)) => {
                s.note(*n, Note::new(at, len, p).id(id).velocity(vel));
            }
            (Placement::Chip(n), SourceHit::Chip(w)) => {
                s.note(*n, Note::new(at, len, w).id(id).velocity(vel));
            }
            (Placement::Kit(n), SourceHit::Kit(k)) => {
                s.note(*n, Note::new(at, len, k).id(id).velocity(vel));
            }
            _ => return false,
        }
        true
    }

    /// Every source's outputs onto the song's channels 0 and 1 (left
    /// outputs on 0, right on 1), unmixed.
    pub fn output(&self, s: &mut SongBuilder) {
        for placement in &self.nodes {
            match placement {
                Placement::Machine(n) => (0..2).for_each(|o| s.output(*n, o, o)),
                Placement::Model(n) => (0..2).for_each(|o| s.output(*n, o, o)),
                Placement::Chip(n) => (0..2).for_each(|o| s.output(*n, o, o)),
                Placement::Kit(n) => {
                    let outs = 2 * crate::instruments::storm::GROUPS as u16;
                    (0..outs).for_each(|o| s.output(*n, o, o % 2));
                }
            }
        }
    }

    /// Every source's outputs onto strips of `desk`.
    pub fn route(&self, s: &mut SongBuilder, desk: &mut Desk) {
        let track = Track {
            level: -3.0,
            room: Some(-14.0),
            ..Track::PLAIN
        };
        for placement in &self.nodes {
            match placement {
                Placement::Machine(n) => {
                    desk.track(s, n.pair(), track);
                }
                Placement::Model(n) => {
                    desk.track(s, n.pair(), track);
                }
                Placement::Chip(n) => {
                    desk.track(s, n.pair(), track);
                }
                Placement::Kit(n) => {
                    for g in 0..crate::instruments::storm::GROUPS as u16 {
                        desk.track(s, n.channels(2 * g, 2 * g + 1), track);
                    }
                }
            }
        }
    }
}
