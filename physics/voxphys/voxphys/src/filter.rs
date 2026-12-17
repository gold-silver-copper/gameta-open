//! Which bodies meet (Box2D's `b2Filter`): each body's layers, the layers
//! it meets, and its group (`docs/engine.md` §10).

/// What a body is to the others it may meet: two bodies meet if each is
/// on a layer the other meets, unless they share a group (not nought),
/// which decides alone: above nought they always meet, below never (the
/// parts of one person).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Filter {
    /// The layers it is on (bits).
    pub category: u64,
    /// The layers it meets (bits).
    pub mask: u64,
    /// Its group: nought for none.
    pub group: i32,
}

impl Filter {
    /// On the first layer, meeting every layer, in no group: every body's
    /// at first, and the still matter's always.
    pub const DEFAULT: Self = Self {
        category: 1,
        mask: u64::MAX,
        group: 0,
    };

    /// Whether a body filtered so meets one filtered `other`.
    pub fn meets(self, other: Self) -> bool {
        if self.group != 0 && self.group == other.group {
            return self.group > 0;
        }
        self.mask & other.category != 0 && other.mask & self.category != 0
    }
}

impl Default for Filter {
    fn default() -> Self {
        Self::DEFAULT
    }
}
