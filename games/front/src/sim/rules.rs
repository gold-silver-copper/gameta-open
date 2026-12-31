//! Every number of the war in one place, so that a tuning run or an ablation
//! can change one by name.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// The last day: a conference sits whatever the war looks like.
    pub days: f32,
    /// Army of a great power at the start, in divisions of ten thousand men.
    pub army: f32,
    pub armour: f32,
    /// Divisions a cell an offensive gathers at its point. 1 is the ablation:
    /// an arrow then moves nobody.
    pub gather: f32,
    /// The evidence's ablation: the seat (from 1) whose arrows gather nobody.
    pub blunt: f32,
    /// A division of tanks counts so many times more in open country.
    pub tank: f32,
    /// Beyond so many divisions a cell, more of them add half.
    pub crowd: f32,
    /// How much faster tanks are built each year than the year before: the
    /// war begins in trenches and ends on tracks.
    pub arms: f32,
    /// Losses a day for each unit of the other side's strength.
    pub blood: f32,
    /// Cells a day, on foot and on tracks, with no resistance.
    pub march: f32,
    pub drive: f32,
    /// How much a finished trench, a mountain and a river add to defence.
    pub trench: f32,
    /// Share of a trench dug in a day.
    pub spade: f32,
    pub hills: f32,
    pub river: f32,
    /// Readiness a day lost by attacking and won back at rest.
    pub strain: f32,
    pub rest: f32,
    /// Share of the army the railways can move in a day.
    pub trains: f32,
    /// Units a day down a railway, a road, and a mountain road.
    pub rail_cap: f32,
    pub road_cap: f32,
    pub hill_cap: f32,
    /// Shells fired a day for each unit of an attack's strength, and made for
    /// each point of industry on them.
    pub fire: f32,
    pub make: f32,
    /// Days before a young war can be talked about.
    pub pride: f32,
    /// How far the enemy's strength is misjudged at best.
    pub fog: f32,
    /// Chance's share of a battle.
    pub luck: f32,
    /// Divisions a day from the barracks of an unspent great power.
    pub recruits: f32,
    /// Weariness for losing the whole army once.
    pub grief: f32,
    /// Fear above which others act against a power.
    pub fear: f32,
    pub truce: f32,
    /// How much the staff answers a threat they see (0: spread evenly).
    pub answer: f32,
    /// Offensives a staff can run at once.
    pub staff: f32,
    /// What a planted fault gives for nothing (the evidence's own test).
    pub gift: f32,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            days: 1000.0,
            army: 130.0,
            armour: 12.0,
            gather: 7.0,
            blunt: 0.0,
            tank: 3.0,
            crowd: 8.0,
            arms: 1.0,
            blood: 0.017,
            march: 0.4,
            drive: 1.1,
            trench: 1.8,
            spade: 0.03,
            hills: 1.3,
            river: 0.65,
            strain: 0.014,
            rest: 0.016,
            trains: 0.012,
            rail_cap: 34.0,
            road_cap: 7.0,
            hill_cap: 2.0,
            fire: 0.12,
            make: 0.2,
            pride: 150.0,
            fog: 0.25,
            luck: 0.18,
            recruits: 0.19,
            grief: 45.0,
            fear: 1.24,
            truce: 150.0,
            answer: 0.7,
            staff: 3.0,
            gift: 0.0,
        }
    }
}

impl Rules {
    /// Divisions a cell that a power's offensives gather.
    pub fn gathers(&self, p: u8) -> f32 {
        if f32::from(p) + 1.0 == self.blunt { 1.0 } else { self.gather }
    }

    /// The same rules with `name=value` changed.
    pub fn with(&self, change: &str) -> Result<Rules, String> {
        let (name, value) = change.split_once('=').ok_or_else(|| format!("{change}: want name=value"))?;
        let value: f64 = value.parse().map_err(|e| format!("{change}: {e}"))?;
        let mut all = serde_json::to_value(self).map_err(|e| e.to_string())?;
        let slot = all.get_mut(name).ok_or_else(|| format!("no rule named {name}"))?;
        *slot = serde_json::json!(value);
        serde_json::from_value(all).map_err(|e| e.to_string())
    }
}
