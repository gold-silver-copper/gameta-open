//! Functional trauma is distinct from both lifetime damage (`taken`) and
//! open wounds. Closing a wound prevents further loss; it doesn't undo it.

use super::{Health, PARTS, Part};

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
enum Care {
    #[default]
    Untreated,
    Stable,
    Treated,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Trauma {
    severity: f32,
    care: Care,
}

impl Trauma {
    fn impairment(self) -> f32 {
        self.severity * match self.care {
            Care::Untreated => 1.0,
            Care::Stable => 0.8,
            Care::Treated => 0.5,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Injury {
    parts: [Trauma; PARTS],
    lost_hp: f32,
}

impl Injury {
    pub fn hit(&mut self, part: Part, damage: f32, penetrated: bool) {
        // Only a substantial penetrating chest hit compromises breathing.
        let severity = match part {
            Part::Torso if penetrated => (damage - 12.0) / 30.0,
            p if p.limb().is_some() => damage / 24.0,
            _ => return,
        };
        if severity > 0.0 && let Some(wound) = self.parts.get_mut(part.index()) {
            wound.severity = (wound.severity + severity).min(1.0);
            wound.care = Care::Untreated;
        }
    }

    pub fn bleed(&mut self, hp: f32) {
        // Saturate shock, not the underlying HP loss. A long bleed must
        // not leave an invisible backlog of minutes at maximum distress.
        self.lost_hp = (self.lost_hp + hp.max(0.0)).min(30.0);
    }

    /// Once the bleeding stops, compensate gradually. Never refill HP or
    /// clear the trauma itself; those still require treatment and rest.
    pub(super) fn recover(&mut self, seconds: f32) {
        self.lost_hp = (self.lost_hp - 0.45 * seconds).max(0.0);
    }

    pub(crate) fn stabilize(&mut self, part: Part) {
        if let Some(wound) = self.parts.get_mut(part.index())
            && wound.severity > 0.0 && wound.care == Care::Untreated
        {
            wound.care = Care::Stable;
        }
    }

    pub(crate) fn treat(&mut self, part: Part) {
        if let Some(wound) = self.parts.get_mut(part.index()) {
            wound.care = Care::Treated;
        }
    }

    /// A paid rest with medical supplies, not just crossing a day boundary.
    pub fn rest(&mut self) {
        if let Some(part) = self.needs_care() {
            self.treat(part);
        }
        self.lost_hp = (self.lost_hp - 12.0).max(0.0);
    }

    pub fn night(&mut self, loss: f32) {
        if loss > 0.0 {
            self.bleed(loss);
        } else {
            self.lost_hp = (self.lost_hp - 8.0).max(0.0);
        }
        for wound in &mut self.parts {
            let recovery = match wound.care {
                Care::Untreated => 0.05,
                Care::Stable => 0.1,
                Care::Treated => 0.3,
            };
            wound.severity = (wound.severity - recovery).max(0.0);
        }
    }

    fn needs_care(&self) -> Option<Part> {
        Part::ALL.into_iter()
            .filter_map(|p| self.parts.get(p.index()).map(|w| (p, w)))
            .filter(|(_, w)| w.severity > 0.0 && w.care != Care::Treated)
            .max_by(|(_, a), (_, b)| a.impairment().total_cmp(&b.impairment()))
            .map(|(part, _)| part)
    }

    fn impairment(&self, part: Part) -> f32 {
        self.parts.get(part.index()).copied().map_or(0.0, Trauma::impairment)
    }
}

impl Health {
    /// The next part to treat with a medkit once bleeding is under control.
    pub fn needs_care(&self) -> Option<Part> {
        self.injury.needs_care()
    }

    pub fn arms(&self) -> f32 {
        use Part::*;
        [UpperArmL, ForearmL, HandL, UpperArmR, ForearmR, HandR]
            .map(|p| self.injury.impairment(p))
            .into_iter().sum::<f32>().min(1.0)
    }

    /// Left and right impairment, from sound (0) to unable to run (>= 0.7).
    pub fn legs(&self) -> [f32; 2] {
        use Part::*;
        [[ThighL, ShinL, FootL], [ThighR, ShinR, FootR]].map(|parts| {
            parts.map(|p| self.injury.impairment(p)).into_iter().sum::<f32>().min(1.0)
        })
    }

    pub fn lungs(&self) -> f32 {
        self.injury.impairment(Part::Torso)
    }

    /// Shock climbs faster when little reserve remains. Blunt damage alone
    /// never produces it; stopping a leak doesn't restore the lost blood.
    pub fn blood_loss(&self) -> f32 {
        (self.injury.lost_hp / (12.0 + 0.45 * self.hp.max(0.0))).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn care_changes_function_before_recovery_and_is_local() {
        let mut h = Health::new(40.0);
        h.injury.hit(Part::ShinR, 22.0, true);
        h.injury.hit(Part::Torso, 30.0, false);
        assert_eq!(h.lungs(), 0.0);
        assert_eq!(h.arms(), 0.0);
        assert_eq!(h.blood_loss(), 0.0);
        let [left, right] = h.legs();
        assert!(left == 0.0 && right >= 0.7);
        h.injury.stabilize(Part::ShinR);
        let stable = h.legs()[1];
        assert!(stable < right);
        h.injury.hit(Part::Torso, 30.0, true);
        let chest = h.lungs();
        h.injury.treat(Part::ShinR);
        let treated = h.legs()[1];
        assert!(treated > 0.0 && treated < stable);
        assert_eq!(h.needs_care(), Some(Part::Torso));
        h.injury.night(0.0);
        assert!(h.legs()[1] > 0.0 && h.legs()[1] < treated);
        assert!(chest > 0.0 && h.lungs() > 0.0);
        h.injury.rest();
        assert!(h.lungs() < chest / 2.0);
        assert_eq!(h.needs_care(), None);
    }

    #[test]
    fn blood_tracks_bleeding_not_missing_hp() {
        let mut h = Health::new(20.0);
        assert_eq!(h.blood_loss(), 0.0);
        h.injury.bleed(12.0);
        let early = h.blood_loss();
        h.injury.night(7.0);
        assert!(h.blood_loss() > early);
        h.injury.night(0.0);
        assert!(h.blood_loss() < early);
        let before = h.blood_loss();
        h.injury.recover(1.0);
        assert!(h.blood_loss() > 0.0 && h.blood_loss() < before);
        h.injury.rest();
        assert_eq!(h.blood_loss(), 0.0);
    }
}
