//! Everything a cable room can do. The player's hand and the bots use this
//! one type, and a saved campaign is its seed and these.

use super::atlas::{Fleet, Place};
use super::rules::Resolve;
use serde::{Deserialize, Serialize};

/// Standing instructions: the page a commander acts on when nobody can ask home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub resolve: Resolve,
    /// If a stronger squadron lies there when he arrives, go on to this port.
    pub fallback: Option<Place>,
    /// Take the port by surprise on arrival, if it is a rival's station.
    pub descend: bool,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            resolve: Resolve::UnlessTold,
            fallback: None,
            descend: false,
        }
    }
}

/// How an order travels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    /// The fastest way there is, over anybody's wires.
    #[default]
    Fastest,
    /// Never over a rival's wire.
    OwnWires,
    /// At once, and every rival hears where the squadron is.
    Wireless,
}

/// A story about a squadron, true or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Story {
    pub fleet: Fleet,
    pub at: Place,
    pub strength: i32,
    pub bound: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    Plain,
    Doubted,
    Trusted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Sail {
        fleet: Fleet,
        to: Place,
        quiet: bool,
        page: Page,
        channel: Channel,
    },
    /// New instructions, same destination.
    Instruct {
        fleet: Fleet,
        page: Page,
        channel: Channel,
    },
    /// Hand a story to a newspaper at the port it names.
    Plant(Story),
    /// Telegraph an order never meant to be obeyed, for whoever is listening.
    Sham {
        fleet: Fleet,
        to: Place,
    },
    /// Ask where a report came from.
    Trace {
        report: u32,
    },
    /// How a report is weighed here from now on.
    Mark {
        report: u32,
        mark: Mark,
    },
    /// Man a station's guns for a fortnight.
    Alert {
        place: Place,
    },
    /// How sure the watch must be, in percent, before it mans the guns itself.
    Alarm(u8),
    /// Have a wire broken at sea.
    Cut {
        wire: u8,
    },
    BuyShip(Fleet),
    BuyWireless(Fleet),
    BuyAgent(Place),
    BuyListening {
        wire: u8,
    },
    /// Lay a cable along the sea route between neighbours.
    BuyCable {
        a: Place,
        b: Place,
    },
}
