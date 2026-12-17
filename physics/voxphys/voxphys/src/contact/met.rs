//! What a pair's bricks met in an earlier round of its meeting, kept so
//! they are not met again (`Physics::meet_all`).

use glam::IVec3;

use super::{Side, Touch};
use crate::field::{Access, Lack, Map, Shape};

impl<'a> Side<'a> {
    /// The same side reading `shape` only (`Access::Read`), lacking
    /// nothing yet and keeping what it met afresh.
    pub(super) fn reading(&self, shape: &'a Shape) -> Side<'a> {
        Side {
            object: self.object,
            bounds: self.bounds,
            shape: Access::Read(shape, Lack::default()),
            pose: self.pose,
            passes: self.passes,
            came: self.came,
            met: Met {
                before: self.met.before,
                now: Vec::new(),
            },
        }
    }
}

/// What one side's bricks met in an earlier round of a pair's meeting,
/// read only (`Physics::meet_all`), and what they meet in this one: a
/// pair that lacked something is met again once it is made, and its
/// bricks that lacked nothing are not met again. (What a brick meets
/// reading only what is made is what it meets once all is made: what is
/// made when does not change what is met.)
#[derive(Default)]
pub(crate) struct Met<'a> {
    pub before: Option<&'a Kept>,
    pub now: Vec<(Meeting, Box<[Touch]>)>,
}

/// A brick's part in a meeting: its samples against the other's field as
/// the pair's first side or its second (`against`), or swept (`swept`).
pub(crate) type Meeting = (u8, IVec3);
pub(super) const AS_FIRST: u8 = 0;
pub(super) const AS_SECOND: u8 = 1;
pub(super) const SWEPT: u8 = 2;

/// What each brick's part in a pair's meeting met (`Met`).
pub(crate) type Kept = Map<Meeting, Box<[Touch]>>;

impl Met<'_> {
    /// What `meeting` met before, if it was kept.
    pub(super) fn before(&self, meeting: Meeting) -> Option<&[Touch]> {
        self.before.and_then(|k| k.get(&meeting)).map(|t| &t[..])
    }

    /// `touches` kept as what `meeting` met, if the meeting keeps any.
    pub(super) fn keep(&mut self, meeting: Meeting, touches: &[Touch]) {
        if self.before.is_some() {
            self.now.push((meeting, touches.into()));
        }
    }
}
