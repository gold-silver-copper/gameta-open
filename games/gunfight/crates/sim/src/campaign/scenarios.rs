//! What each day of a journey may be: ten pools, one a day, no scenario in
//! two of them. A scenario is a place, the ground it stands on (sites that
//! may each be one of a few kinds, in one of a few shapes, or a building of
//! storeys) and what may be asked there. Everything else about a day (its
//! numbers, its heading, its seed, its words for the way out) is the
//! journey's (`super::journey`), so a new scenario is an entry here and
//! nothing anywhere else.
//!
//! Briefs say what is there and why it matters, never what the survivor
//! has done; `{out}` in one is the journey's own way out ("the boat").

use super::{
    Region::{self, Block, City, Country, Home, Industry, Landing},
    block::{Building, Fit},
};
use crate::map::layout::Shape::{self, Abreast, Elbow, Row};

/// How a journey ends, drawn before anything else in it: its last day, what
/// its pass is for and which of the works lie on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Way {
    River,
    Rail,
    Road,
    Air,
}

impl Way {
    pub const ALL: [Self; 4] = [Self::River, Self::Rail, Self::Road, Self::Air];

    pub fn name(self) -> &'static str {
        match self {
            Self::River => "the boat",
            Self::Rail => "the train",
            Self::Road => "the convoy",
            Self::Air => "the plane",
        }
    }
}

/// What may have to be recovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    Insulin,
    Antibiotics,
    Filter,
    Radio,
    /// Takes up to four off those who hold the last day.
    Pass,
}

impl Thing {
    pub const ALL: [Self; 5] = [Self::Insulin, Self::Antibiotics, Self::Filter, Self::Radio, Self::Pass];

    /// Its item's definition.
    pub fn item(self) -> &'static str {
        match self {
            Self::Insulin => "campaign.insulin",
            Self::Antibiotics => "campaign.antibiotics",
            Self::Filter => "campaign.filter",
            Self::Radio => "campaign.radio",
            Self::Pass => "campaign.pass",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Insulin => "the insulin",
            Self::Antibiotics => "the antibiotics",
            Self::Filter => "the water filter",
            Self::Radio => "the field radio",
            Self::Pass => "the transit pass",
        }
    }
}

/// One thing a scenario may ask, with the line said before it. Whoever is
/// to be eliminated is on the last of the sites, and what is to be
/// recovered is deep in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    Clear(&'static str),
    Eliminate(&'static str, &'static str),
    Recover(Thing, &'static str),
    Reach(&'static str, &'static str),
}

/// Where the survivor is when the day begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// Coming onto the ground from its edge.
    Edge,
    /// In a room of the first site, and those on the ground come for it.
    Room,
}

/// What a scenario stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    /// Sites, each one of these kinds (`gunfight.ron`'s themes), in one of
    /// these shapes.
    Sites(&'static [&'static [&'static str]], &'static [Shape]),
    /// One building, a storey at a time.
    Storeys(&'static Building),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scenario {
    pub title: &'static str,
    /// As a card heads it, and as it sits inside a sentence.
    pub place: &'static str,
    pub said: &'static str,
    pub region: Region,
    pub ground: Ground,
    pub wake: Wake,
    /// The ways out it lies on the road to (none named: any).
    pub toward: &'static [Way],
    pub asks: &'static [Ask],
}

const fn at(title: &'static str, place: &'static str, said: &'static str, region: Region, ground: Ground, asks: &'static [Ask]) -> Scenario {
    Scenario { title, place, said, region, ground, wake: Wake::Edge, toward: &[], asks }
}

impl Scenario {
    const fn waking(self) -> Self {
        Self { wake: Wake::Room, ..self }
    }

    const fn toward(self, toward: &'static [Way]) -> Self {
        Self { toward, ..self }
    }
}

use Ask::{Clear, Eliminate, Reach, Recover};
use Ground::{Sites, Storeys};
use Thing::{Antibiotics, Filter, Insulin, Pass, Radio};

const FAR: &str = "the far side";
const ANY: &[Shape] = &[Row, Elbow, Abreast];
const ALONG: &[Shape] = &[Row, Elbow];

static CARVER: Building = Building {
    half: (23.0, 10.0, 10.0),
    bays: 4,
    storeys: (3, 3),
    down: false,
    fit: (Fit::Flats, Fit::Wards),
    last: "CLINIC",
    light: ("evening through the stairwells", "the clinic's lamps"),
};
static INFIRMARY: Building = Building {
    half: (27.0, 10.0, 7.0),
    bays: 5,
    storeys: (2, 2),
    down: false,
    fit: (Fit::Wards, Fit::Wards),
    last: "DISPENSARY",
    light: ("daylight through dust sheets", "the dispensary's lamps"),
};
static LABORATORY: Building = Building {
    half: (18.5, 10.0, 10.0),
    bays: 3,
    storeys: (3, 3),
    down: false,
    fit: (Fit::Offices, Fit::Wards),
    last: "LABORATORY",
    light: ("evening through the blinds", "the laboratory's lamps"),
};
static COLD_STORE: Building = Building {
    half: (20.0, 10.0, 6.5),
    bays: 3,
    storeys: (2, 3),
    down: true,
    fit: (Fit::Stores, Fit::Stores),
    last: "COLD STORE",
    light: ("bulkhead lamps on the stairs", "the cold store's lamps"),
};
static TOWER: Building = Building {
    half: (18.5, 9.5, 9.5),
    bays: 3,
    storeys: (3, 3),
    down: false,
    fit: (Fit::Offices, Fit::Offices),
    last: "PASS OFFICE",
    light: ("grey light through the blinds", "a lamp left on upstairs"),
};
static CAR_PARK: Building = Building {
    half: (25.0, 7.0, 10.0),
    bays: 4,
    storeys: (2, 2),
    down: true,
    fit: (Fit::Stores, Fit::Offices),
    last: "CONTROL ROOM",
    light: ("emergency lamps", "the control room's lamps"),
};
static PIT: Building = Building {
    half: (29.0, 7.0, 7.0),
    bays: 5,
    storeys: (2, 3),
    down: true,
    fit: (Fit::Stores, Fit::Offices),
    last: "PAY OFFICE",
    light: ("lamps along the gallery", "the pay office's lamp"),
};

/// Day one: always a military base full of guns, armour, and soldiers.
const OPENINGS: &[Scenario] = &[
    at("Garrison", "Fort Halstead military base", "Fort Halstead", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach(FAR, "The garrison is mobilising and the armouries stand open. Grab what you can carry and break out."),
    ]).waking(),
    at("Armoury", "Redstone ordnance base", "Redstone ordnance base", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach("the perimeter road", "Racks of rifles sit unlocked across the compound. Soldiers are sweeping every hut."),
        Eliminate("the armoury officer", "The armoury officer locked down the base. Take his gear and clear the yard."),
    ]).waking(),
    at("Parade", "Alder Cross military base", "Alder Cross base", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach("the main gate", "The alarm woke the whole barracks. Every crate in the quad is packed with rifles and ammo."),
        Eliminate("the duty sergeant", "The duty sergeant is marshalling squads across the parade ground."),
    ]).waking(),
    at("Airbase", "Stane Field military base", "Stane Field base", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach("the perimeter fence", "The hangar compound is crowded with troops and stacked with weapons crates."),
        Eliminate("the flight officer", "The flight officer sealed the perimeter. He holds the far bunker."),
    ]).waking(),
    at("Motor pool", "Kestrel military base", "Kestrel base", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach("the service road", "Rifles and body armour are piled beside the lorries. Soldiers hold every lane."),
        Eliminate("the motor captain", "The motor captain runs the garrison patrols from the far compound."),
    ]).waking(),
    at("Ordnance", "Northgate military base", "Northgate base", Home, Sites(&[&["base"], &["base"]], ANY), &[
        Reach("the outer gate", "The ordnance yard is stacked floor to ceiling with military hardware and swarming with troops."),
        Eliminate("the depot major", "The depot major commands the base garrison from the back compound."),
    ]),
    at("Command", "Chalk Hill military base", "Chalk Hill base", Home, Sites(&[&["base"], &["base"]], ALONG), &[
        Reach("the ridge track", "Command barracks are overflowing with rifles, plates, and armed patrols."),
        Eliminate("the base commander", "The base commander gave the stand-to order. He is dug into the far compound."),
    ]).waking(),
    at("Stockade", "Wickham military base", "Wickham base", Home, Sites(&[&["base"], &["base"]], ANY), &[
        Reach("the tree line", "The stockade doors burst open at dawn. The armoury huts are full and the garrison is out in force."),
    ]).waking(),
];

/// Day two: out of the district.
const CROSSINGS: &[Scenario] = &[
    at("Crossing", "The Ferrier district", "the Ferrier district", City, Sites(&[&["cqb"], &["market"], &["office"]], ALONG), &[
        Reach(FAR, "The district is three blocks of what it was. The far side is the way."),
    ]),
    at("Bridge", "Saltgate bridge", "Saltgate bridge", City, Sites(&[&["bridge"], &["market", "terrace"]], ALONG), &[
        Reach("the far bank", "One bridge still stands, and whoever holds it knows that."),
        Eliminate("the bridge captain", "The bridge captain has his quarters past the far end. Toll is taken in people."),
    ]),
    at("Checkpoint", "The Harrow Road checkpoint", "the Harrow Road checkpoint", City, Sites(&[&["roadblock"], &["cells", "cqb"]], ANY), &[
        Reach("the open road", "Papers are checked at the barrier. Nobody whose papers were taken came out."),
        Eliminate("the examiner", "The examiner sits behind the barrier and decides who was never here."),
    ]),
    at("Arcades", "The Exchange arcades", "the Exchange arcades", City, Sites(&[&["market"], &["market"], &["ruin", "office"]], ALONG), &[
        Reach("the glass doors", "Two streets under glass, and most of the glass is down."),
    ]),
    at("Sidings", "Cutler's sidings", "Cutler's sidings", City, Sites(&[&["railyard"], &["terrace", "works"]], ANY), &[
        Reach("the far fence", "The streets are watched. The wagons are only watched at the ends."),
        Eliminate("the yardmaster", "The yardmaster lets people sleep in his wagons, then locks them."),
    ]),
    at("Old Town", "Old Town, Marten Street", "Marten Street", City, Sites(&[&["ruin"], &["ruin"], &["terrace", "market"]], ALONG), &[
        Reach("the ring road", "The shelling took the roofs and left the doorways. So did the people after it."),
    ]),
    at("Precinct", "The civic precinct", "the civic precinct", City, Sites(&[&["office"], &["ward", "cells"]], ANY), &[
        Reach("the park gates", "The precinct still has power. Everything with power has an owner."),
        Eliminate("the recruiter", "The recruiter works from the far building. His recruits do not get a choice."),
    ]),
    at("Towpath", "The canal at Weir End", "the canal at Weir End", City, Sites(&[&["bridge"], &["ruin", "shelter"], &["terrace"]], ALONG), &[
        Reach("the last lock", "The canal goes under everything the streets go round. It is not empty."),
    ]),
];

/// Day three: something the road cannot be walked without.
const NEEDS: &[Scenario] = &[
    at("Medicine", "Carver Block", "Carver Block", Block, Storeys(&CARVER), &[
        Recover(Insulin, "A nurse on the top floor kept a cold box. Up, then down the same stairs."),
    ]),
    at("Cold store", "The meat market cellars", "the meat market cellars", Block, Storeys(&COLD_STORE), &[
        Recover(Insulin, "The cellars still have power, and one thing in them is still kept cold."),
    ]),
    at("Wards", "Saint Agnes infirmary", "Saint Agnes", Block, Storeys(&INFIRMARY), &[
        Recover(Antibiotics, "Saint Agnes buried its patients in the garden. The dispensary upstairs was locked first."),
    ]),
    at("Set", "The college laboratories", "the college laboratories", Block, Storeys(&LABORATORY), &[
        Recover(Radio, "Someone on the top floor has been transmitting. The voice stopped; the carrier has not."),
    ]),
    at("Pharmacy", "Bellwether's pharmacy", "Bellwether's pharmacy", City, Sites(&[&["market"], &["ward"]], ANY), &[
        Recover(Antibiotics, "The shop was emptied months ago. The stockroom behind the surgery was not."),
        Recover(Insulin, "The surgery's fridge ran off a car battery. Somebody has kept changing it."),
    ]),
    at("Aid", "The aid convoy, Mill Hill", "the aid convoy on Mill Hill", City, Sites(&[&["roadblock"], &["camp", "shelter"]], ANY), &[
        Recover(Filter, "An aid convoy was stopped on the hill. What the raiders could not eat, they kept."),
        Recover(Antibiotics, "The last lorry was medical. It was unloaded by the people who stopped it."),
    ]),
    at("Waterworks", "Saltern waterworks", "the waterworks", City, Sites(&[&["works"], &["bridge", "marsh"]], ANY), &[
        Recover(Filter, "Every well on the road is fouled. The waterworks kept filters for its own crews."),
    ]),
    at("Surgery", "The surgery at Marsh End", "the surgery at Marsh End", City, Sites(&[&["terrace", "shelter"], &["farmhouse"]], ANY), &[
        Recover(Insulin, "The vet at Marsh End stocked insulin for dogs. It is close enough."),
        Recover(Antibiotics, "The vet at Marsh End kept what the hospitals ran out of. The dose is for a horse."),
    ]),
    at("Listeners", "The listening post, Cope Hill", "the post on Cope Hill", City, Sites(&[&["woods"], &["cells", "compound"]], ANY), &[
        Recover(Radio, "The post on the hill still talks to someone. Its spare set is inside."),
    ]),
];

/// Day four: the middle of the city.
const CITY: &[Scenario] = &[
    at("Market", "Corn Hall market", "Corn Hall market", City, Sites(&[&["market"], &["cqb", "ruin"]], ANY), &[
        Clear("The stalls are held. Nobody passes while they are."),
        Eliminate("the toll keeper", "One man decides who crosses the market. He has decided."),
    ]),
    at("Yard", "The drill yard", "the drill yard", City, Sites(&[&["cqb"], &["cqb"]], ANY), &[
        Clear("Plywood rooms built for practice. They are not practising."),
        Recover(Pass, "A pass for {out} went into the yard in someone's pocket."),
    ]),
    at("Tower", "The Meridian building", "the Meridian building", Block, Storeys(&TOWER), &[
        Recover(Pass, "Passes for {out} were signed on the top floor. The last one was never collected."),
    ]),
    at("Headquarters", "Police headquarters, Union Square", "police headquarters", City, Sites(&[&["office"], &["cells"]], ANY), &[
        Clear("The garrison moved into headquarters and kept the cells in use."),
        Eliminate("the inspector", "The inspector stayed when the police left. He still has the cells."),
    ]),
    at("Press", "The Courier print works", "the Courier print works", City, Sites(&[&["works"], &["market", "office"]], ANY), &[
        Eliminate("the printer", "The printer makes the posters with the faces on. He has a new plate ready."),
        Recover(Pass, "The Courier printed the passes for {out}. One proof was stamped by mistake."),
    ]),
    at("Tram sheds", "The tram sheds, Albion Road", "the tram sheds", City, Sites(&[&["railyard"], &["cqb", "shelter"]], ANY), &[
        Clear("The only lit street runs through the sheds, and so does everyone armed."),
        Reach("Albion Road", "The sheds run the length of four streets. Inside is quicker than round."),
    ]),
    at("Close", "The cathedral close", "the cathedral close", City, Sites(&[&["ruin"], &["ruin", "farmhouse"]], ANY), &[
        Reach("the gatehouse", "The close is walled, and the wall came down on both sides of it."),
        Eliminate("the deacon", "The deacon rings the bell when he sees anyone on the road."),
    ]),
];

/// Day five: the edge of the city.
const EDGES: &[Scenario] = &[
    at("Paper", "District offices, Ferrier Street", "the district offices", City, Sites(&[&["office"], &["office"]], ANY), &[
        Recover(Pass, "Passes for {out} were stamped here. One was never collected."),
        Eliminate("the registrar", "The registrar kept the lists. He keeps the stairs now."),
    ]),
    at("Flyover", "The Orbital flyover", "the flyover", City, Sites(&[&["bridge"], &["roadblock"]], ANY), &[
        Reach("the slip road", "The flyover goes over the worst of it. Everyone with a rifle has thought of that."),
        Eliminate("the spotter", "Nobody crosses the flyover that the spotter has not seen first."),
    ]),
    at("Estate", "The Larkhill estate", "the Larkhill estate", City, Sites(&[&["terrace"], &["terrace", "shelter"]], ANY), &[
        Clear("Every curtain on Larkhill is drawn, and behind every one is a rifle."),
        Eliminate("the landlord", "The landlord collects from every house on Larkhill. Rent is whoever is in it."),
    ]),
    at("School", "Larch Road school", "Larch Road school", City, Sites(&[&["ward", "office"], &["cqb", "shelter"]], ANY), &[
        Clear("The school is a barracks now. The registers are still on the desks."),
        Recover(Pass, "Families waited at the school for {out}. One pass was never claimed."),
    ]),
    at("Car park", "The Ringway car park", "the Ringway car park", Block, Storeys(&CAR_PARK), &[
        Recover(Pass, "Whoever runs the crossing to {out} keeps the passes underground, with the cameras."),
    ]),
    at("Garage", "Number 9 bus garage", "the bus garage", City, Sites(&[&["works"], &["roadblock"]], ANY), &[
        Clear("The garage closes the road out of the city. It opens for nobody."),
        Eliminate("the dispatcher", "The dispatcher sends the patrols out. Without him they wait for orders."),
    ]),
    at("Stadium", "The Vale Park stadium", "the stadium", City, Sites(&[&["market"], &["camp"]], ANY), &[
        Reach("the turnstiles", "They sorted people at the stadium. The turnstiles only open outward."),
        Eliminate("the commissioner", "The commissioner has a hut on the centre spot and a light on all night."),
    ]),
];

/// Day six: the first of the open country.
const FIELDS: &[Scenario] = &[
    at("Open ground", "The Harrow fields", "the Harrow fields", Country, Sites(&[&["open"], &["open"]], ANY), &[
        Reach("the far gate", "Two fields and a hedge line. The far gate is all that matters."),
        Eliminate("the watcher", "Someone in these fields has been counting travellers."),
    ]),
    at("Farm", "Sedge farm", "Sedge farm", Country, Sites(&[&["open"], &["home", "farmhouse"]], ANY), &[
        Clear("The farm sits across the only lane. It is occupied."),
        Recover(Pass, "The farmer drove for {out}. His pass is still in the house."),
    ]),
    at("Woods", "Hag Wood", "Hag Wood", Country, Sites(&[&["woods"], &["woods"]], ANY), &[
        Reach("the edge of the wood", "The road is watched from both ends. The wood is watched from inside."),
        Eliminate("the trapper", "The trapper works the paths in Hag Wood. Not for rabbits."),
    ]),
    at("Causeway", "The flood causeway", "the flood causeway", Country, Sites(&[&["marsh", "open"], &["bridge"]], ANY), &[
        Reach("dry land", "The river took the valley. What is left of the road is one lane wide."),
        Clear("Men on the causeway, and no way round them that is not under water."),
    ]),
    at("Orchard", "Pell orchard", "Pell orchard", Country, Sites(&[&["woods"], &["farmhouse"]], ANY), &[
        Eliminate("the steward", "The steward feeds the garrison from this orchard. Pickers do not go home."),
        Clear("Somebody has been shooting at the road from between the trees."),
    ]),
    at("Deserters", "The deserters' camp, Long Barrow", "the camp at Long Barrow", Country, Sites(&[&["open", "woods"], &["camp"]], ANY), &[
        Clear("They left the garrison and kept the rifles. The road goes past their fires."),
        Eliminate("the corporal", "The deserters elected a corporal. The raids began the same week."),
    ]),
    at("Priory", "Wenlow priory", "Wenlow priory", Country, Sites(&[&["ruin"], &["open", "marsh"]], ANY), &[
        Reach("the valley road", "The priory was a ruin before any of this. It has better walls than most."),
        Eliminate("the preacher", "The preacher says the sick are a judgement. His congregation carries rifles."),
    ]),
];

/// Day seven: the far country.
const HILLS: &[Scenario] = &[
    at("Camp", "The quarry camp", "the quarry camp", Country, Sites(&[&["open", "quarry"], &["compound"]], ANY), &[
        Eliminate("the quartermaster", "The camp runs on one man's ledger."),
        Reach("the track", "The track runs under the camp's wall. Go under it."),
    ]),
    at("Moor", "The relay station, Black Moor", "the relay station", Country, Sites(&[&["open"], &["compound", "cells"]], ANY), &[
        Clear("The relay tells the garrison who is on the moor. Everyone who mans it is at home."),
        Recover(Pass, "The relay crew had passes for {out} in case they had to run. One is left."),
    ]),
    at("Marsh", "Gannet marsh", "Gannet marsh", Country, Sites(&[&["marsh"], &["marsh"]], ANY), &[
        Reach("firm ground", "No road, no walls, and a drain to lie in every thirty steps."),
        Eliminate("the wildfowler", "The wildfowler knows every dry step in the marsh, and waits at the last one."),
    ]),
    at("Lodge", "The shooting lodge, Ardle", "the lodge at Ardle", Country, Sites(&[&["woods"], &["farmhouse", "home"]], ANY), &[
        Eliminate("the gamekeeper", "The gamekeeper takes guests again. He gives them a start."),
        Recover(Pass, "An officer left the lodge in a hurry. His pass for {out} did not."),
    ]),
    at("Village", "Nether Combe", "Nether Combe", Country, Sites(&[&["terrace"], &["open", "farmhouse"]], ANY), &[
        Clear("The village is three houses deep and all of it is theirs."),
        Reach("the top of the lane", "One lane in, the same lane out, and lamps in every window along it."),
    ]),
    at("Pit", "Blackstone quarry", "Blackstone quarry", Country, Sites(&[&["quarry"], &["quarry", "works"]], ANY), &[
        Clear("The quarry is one way through the hill, and they have dug into it."),
        Eliminate("the blaster", "The blaster closed the other roads. There is enough left for this one."),
    ]),
    at("Airfield", "The gliding club, Marl Down", "the gliding club", Country, Sites(&[&["open"], &["warehouse"]], ANY), &[
        Reach("the perimeter road", "A mile of mown grass and one hangar. Every rifle is in the hangar."),
        Recover(Pass, "The club flew officials out in the spring. One pass for {out} is in the hangar office."),
    ]),
];

/// Day eight: into the works.
const WORKS: &[Scenario] = &[
    at("Depot", "The rail depot", "the rail depot", Industry, Sites(&[&["warehouse"], &["warehouse"]], ANY), &[
        Recover(Pass, "Crews carried passes for {out}. One is in the depot office."),
        Clear("Two sheds with the line between them, and men in both."),
    ]),
    at("Station", "Number 2 pumping station", "the pumping station", Industry, Sites(&[&["compound"], &["warehouse", "works"]], ANY), &[
        Eliminate("the foreman", "The foreman sells the water and the road with it."),
        Clear("The station is walled and the wall is manned."),
    ]),
    at("Timber", "Holm timber yard", "the timber yard", Industry, Sites(&[&["woods"], &["railyard"]], ANY), &[
        Clear("The saws run all night so that nobody hears what else goes on."),
        Reach("the log road", "The stacks are taller than a man and the lanes between them are straight."),
    ]),
    at("Power", "Thornley power station", "the power station", Industry, Sites(&[&["works"], &["compound"]], ANY), &[
        Eliminate("the engineer", "The engineer keeps the searchlights lit. Only the searchlights."),
        Reach("the cooling ponds", "The station is the one lit thing for miles, and the road goes through its light."),
    ]),
    at("Refinery", "The Calder refinery", "the refinery", Industry, Sites(&[&["works"], &["works"]], ANY), &[
        Clear("Every lorry the garrison has is fuelled here. So is everyone guarding it."),
        Eliminate("the chemist", "The chemist found something else to make with what was left in the tanks."),
    ]),
    at("Containers", "The inland port", "the inland port", Industry, Sites(&[&["railyard"], &["railyard"]], ANY), &[
        Reach("the main gate", "A town of steel boxes, some of them lived in, some of them locked from outside."),
        Recover(Pass, "The port checked papers for {out}. One set was never given back."),
    ]),
    at("Pithead", "Number 4 pit", "the pit", Block, Storeys(&PIT), &[
        Recover(Pass, "The garrison pays its people underground. A pass for {out} is worth a month of it."),
    ]),
];

/// Day nine: the last of the works, on the way to the way out.
const APPROACHES: &[Scenario] = &[
    at("Works", "The cement works", "the cement works", Industry, Sites(&[&["warehouse", "works"], &["office"]], ANY), &[
        Reach("the river road", "Through the works to the river road. No other way round."),
        Recover(Pass, "The works office issued passes for {out}."),
    ]).toward(&[Way::River]),
    at("Locks", "The Gorse lock gates", "the lock gates", Industry, Sites(&[&["bridge"], &["compound"]], ANY), &[
        Eliminate("the lock keeper", "Nothing passes the lock unless the lock keeper says so, and that goes for {out}."),
        Clear("The gates are the only way over the cut, and they are manned end to end."),
    ]).toward(&[Way::River]),
    at("Boatyard", "Ferris boatyard", "the boatyard", Industry, Sites(&[&["works"], &["marsh"]], ANY), &[
        Clear("They have burned every hull but one, and they are guarding the matches."),
        Eliminate("the chandler", "The chandler tells the picket who has been asking about {out}."),
    ]).toward(&[Way::River]),
    at("Marshalling", "The marshalling yard", "the marshalling yard", Industry, Sites(&[&["railyard"], &["railyard"]], ANY), &[
        Clear("Nothing moves on this line until the yard lets it."),
        Eliminate("the controller", "The controller decides what is coupled to {out}. He has plans for it."),
    ]).toward(&[Way::Rail]),
    at("Signals", "Hallam signal works", "the signal works", Industry, Sites(&[&["warehouse"], &["cells", "cqb"]], ANY), &[
        Eliminate("the signalman", "The signalman can hold {out} outside the junction all night."),
        Recover(Pass, "The signal works checked the crews' passes for {out}. It kept one."),
    ]).toward(&[Way::Rail]),
    at("Viaduct", "The Crane viaduct", "the viaduct", Industry, Sites(&[&["bridge"], &["railyard"]], ANY), &[
        Reach("the junction road", "Eleven arches and a low wall. The line on it leads where {out} leaves."),
        Clear("The viaduct is held at the far end by people who have had time to dig in."),
    ]).toward(&[Way::Rail]),
    at("Weighbridge", "The customs weighbridge", "the weighbridge", Industry, Sites(&[&["roadblock"], &["warehouse"]], ANY), &[
        Clear("Everything on the frontier road is weighed here. Then most of it is kept."),
        Recover(Pass, "Customs held back one pass for {out}. It is with the confiscated goods."),
    ]).toward(&[Way::Road]),
    at("Barracks", "The frontier barracks", "the frontier barracks", Industry, Sites(&[&["camp"], &["cells", "cqb"]], ANY), &[
        Eliminate("the provost", "The provost searches {out} himself, every vehicle."),
        Clear("The barracks are half empty. The half that stayed are awake."),
    ]).toward(&[Way::Road]),
    at("Truck stop", "The Ridge truck stop", "the truck stop", Industry, Sites(&[&["market"], &["roadblock"]], ANY), &[
        Reach("the frontier road", "The drivers of {out} drank here. The road past it has not been clear since."),
        Eliminate("the fixer", "The fixer sells places on {out} that do not exist, and then the buyers."),
    ]).toward(&[Way::Road]),
    at("Fuel farm", "The aviation fuel farm", "the fuel farm", Industry, Sites(&[&["works"], &["open", "compound"]], ANY), &[
        Clear("Without fuel there is no plane, and they are sitting on the fuel."),
        Eliminate("the bowser driver", "The bowser driver fills {out}, or is paid not to."),
    ]).toward(&[Way::Air]),
    at("Radar", "The radar huts, Stane Ridge", "the radar huts", Industry, Sites(&[&["quarry"], &["compound"]], ANY), &[
        Clear("While the radar turns, nothing lands that they do not know about."),
        Recover(Pass, "The radar crew were promised seats. One pass for {out} is still in the huts."),
    ]).toward(&[Way::Air]),
    at("Foundry", "The Anvil Lane foundry", "the foundry", Industry, Sites(&[&["works"], &["works", "warehouse"]], ANY), &[
        Eliminate("the armourer", "The armourer refits what the dead were carrying. It is all going to the last picket."),
        Clear("The furnace is lit and the shift does not change."),
    ]),
    at("Freight", "The freight sheds, Dock Road", "the freight sheds", Industry, Sites(&[&["railyard"], &["warehouse"]], ANY), &[
        Clear("The sheds are the last cover before the open. They know that too."),
        Eliminate("the tallyman", "The tallyman counts heads for the people holding {out}."),
    ]),
];

/// Day ten: the way out itself, one or more for each.
const ENDINGS: &[Scenario] = &[
    at("The landing", "Tannery reach", "Tannery reach", Landing, Sites(&[&["open"], &["warehouse"], &["compound"]], ALONG), &[
        Reach("the boat", "The last boat ties up past the tannery. Everyone left alive knows it."),
    ]).toward(&[Way::River]),
    at("Last lock", "Gorse basin", "Gorse basin", Landing, Sites(&[&["marsh"], &["works"], &["compound", "camp"]], ALONG), &[
        Reach("the boat", "A coal barge, low in the water, engine running. It will not wait for a crowd."),
    ]).toward(&[Way::River]),
    at("Fish quay", "The fish quay, Staithe", "the fish quay", Landing, Sites(&[&["market"], &["railyard"], &["bridge", "compound"]], ALONG), &[
        Reach("the boat", "One trawler still has fuel. The quay between here and it is all garrison."),
    ]).toward(&[Way::River]),
    at("Last train", "Hallam junction", "Hallam junction", Landing, Sites(&[&["railyard"], &["warehouse"], &["camp", "compound"]], ALONG), &[
        Reach("the train", "It leaves at dark with no lights and no announcement."),
    ]).toward(&[Way::Rail]),
    at("The halt", "Black Moor halt", "Black Moor halt", Landing, Sites(&[&["open", "quarry"], &["compound"], &["railyard"]], ALONG), &[
        Reach("the train", "The train slows at the halt. It has not stopped for anyone since the spring."),
    ]).toward(&[Way::Rail]),
    at("Frontier", "The Kite Pass frontier post", "the frontier post", Landing, Sites(&[&["roadblock"], &["compound"], &["bridge", "roadblock"]], ALONG), &[
        Reach("the convoy", "The last convoy forms up beyond the barrier. On this side it is every man for himself."),
    ]).toward(&[Way::Road]),
    at("Depot road", "The relief depot, Ridge End", "the relief depot", Landing, Sites(&[&["quarry", "woods"], &["camp"], &["warehouse"]], ALONG), &[
        Reach("the convoy", "The lorries are loaded with people now. The garrison wants the lorries."),
    ]).toward(&[Way::Road]),
    at("Airstrip", "Cold Harbour airstrip", "the airstrip", Landing, Sites(&[&["open"], &["warehouse"], &["camp", "compound"]], ALONG), &[
        Reach("the plane", "One engine is already turning. The other will bring everyone who hears it."),
    ]).toward(&[Way::Air]),
    at("Racecourse", "Highmoor racecourse", "the racecourse", Landing, Sites(&[&["market"], &["compound"], &["open"]], ALONG), &[
        Reach("the plane", "The straight is long enough for a small plane, once, if it is light."),
    ]).toward(&[Way::Air]),
];

/// Each day's pool, day one first.
pub const POOLS: [&[Scenario]; super::DAYS] =
    [OPENINGS, CROSSINGS, NEEDS, CITY, EDGES, FIELDS, HILLS, WORKS, APPROACHES, ENDINGS];
