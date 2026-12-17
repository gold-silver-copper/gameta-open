use crate::api::{Block, Kind, Light, Mat, Prop};
use crate::audio::Cue;
use crate::items::{FINISH, PARCEL, SWATCHES, cycle};
use crate::sim::Sim;
use crate::space::{Space, WIDTH};
use glam::{Quat, Vec3, vec3};

mod loose;
pub(crate) use loose::Dynamics;
mod share;
pub use share::SHEETS;

fn bounds(p: &Prop) -> (Vec3, Vec3) {
    let mut lo = Vec3::MAX;
    let mut hi = Vec3::MIN;
    for b in p.blocks().filter(|b| b.solid) {
        let e = crate::mechanisms::extent(b);
        let c = b.center - p.pos;
        lo = lo.min(c - e);
        hi = hi.max(c + e);
    }
    if lo.cmpgt(hi).any() {
        return (Vec3::splat(-0.05), Vec3::splat(0.05));
    }
    (lo, hi)
}

impl Space {
    pub fn check_parcels(&self, props: &[Prop]) -> Result<(), String> {
        for p in props.iter().filter(|p| p.id >= PARCEL) {
            if p.blocks().filter(|b| b.solid).any(|mut a| {
                let e = crate::mechanisms::extent(a);
                a.half -= Vec3::splat(0.002).min(a.half * 0.2);
                self.candidates(a.center - e, a.center + e, p.id, |_, b| {
                    crate::mechanisms::contact(a, Vec3::ZERO, b).is_some()
                })
            }) {
                return Err(format!("Recover {} before restoring this layout", p.name));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub fn pointed(&self, distance: f32) -> Option<u32> {
        let id = self.space.ray(self.eye(), self.aim() * distance).id;
        (id != 0).then_some(id)
    }
    pub fn interact(&mut self, throwing: bool) {
        let dir = self.aim();
        if let Some(id) = self.held.take() {
            if let Some(p) = self.w.props.iter_mut().find(|p| p.id == id)
                && throwing
            {
                p.vel = dir * (12.0 / p.mass.max(1.0).powf(0.22)) + self.w.body.vel * 0.5;
                self.w.cooldown = self.w.cooldown.max(16);
                self.sound(Cue::Dash, self.eye(), 0.42, 1.6);
            }
            return;
        }
        if let Some(id) = self.floor_item() {
            if self.w.bag.recover(id) {
                self.w.props.retain(|p| p.id != (id | PARCEL));
                self.w.dynamics.set(id | PARCEL, 0.0);
                self.space.sync(&self.w.props);
                self.say("Returned to inventory");
            } else {
                self.say("Make space first");
            }
            return;
        }
        let hit = self.space.ray(self.eye(), dir * 3.1);
        let Some(p) = self
            .w
            .props
            .iter_mut()
            .find(|p| p.id == hit.id && !p.broken)
        else {
            return;
        };
        let cue = match p.kind {
            Kind::Switch(group) => {
                p.active = !p.active;
                for (n, l) in self
                    .w
                    .lights
                    .iter_mut()
                    .enumerate()
                    .filter(|(_, l)| l.group == group)
                {
                    l.power = if l.power > 0.0 {
                        0.0
                    } else {
                        self.room.lights.get(n).map_or(1.0, |l| l.power.max(0.1))
                    };
                }
                Cue::Menu
            }
            Kind::Swing(_) | Kind::Slide(_) | Kind::Lift(_) => {
                p.active = !p.active;
                Cue::Door
            }
            Kind::Loose | Kind::Breakable => {
                self.held = Some(p.id);
                self.w.dynamics.grip = p.yaw - self.w.body.yaw - self.head;
                let (lo, hi) = bounds(p);
                self.reach = (1.12 + (hi - lo).length() * 0.44).clamp(1.25, 3.4);
                Cue::Bump
            }
            Kind::Fixed => {
                self.selected = Some(p.id);
                return;
            }
        };
        self.reach_for(hit.end);
        self.sound(cue, hit.end, 0.68, 1.0);
    }
    pub fn physics(&mut self, wheel: i32) {
        let eye = self.eye();
        let dir = self.aim();
        if self.held.is_some() {
            self.reach = (self.reach + wheel as f32 * 0.18).clamp(0.9, 4.6);
        }
        let support = self.support();
        self.mechanisms(support);
        self.loose_props(eye, eye + dir * self.reach, support);
        self.ground_velocity = self.support_velocity(support);
    }

    pub(crate) fn support(&self) -> u32 {
        if self.mover.ground.is_none() {
            return 0;
        }
        let floor = self.space.sweep(
            surf::body::metres(self.mover.pos),
            Vec3::NEG_Y * 0.055,
            vec3(-WIDTH, 0.0, -WIDTH),
            vec3(WIDTH, 0.02, WIDTH),
            0,
        );
        if floor.normal.y >= surf::body::STANDABLE {
            floor.id
        } else {
            0
        }
    }

    pub(crate) fn support_velocity(&self, id: u32) -> Vec3 {
        if id == 0 {
            return Vec3::ZERO;
        }
        self.w
            .props
            .iter()
            .zip(&self.surface_velocity)
            .find_map(|(p, v)| (p.id == id).then_some(*v))
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Place,
    Copy,
    Yaw,
    Scale,
    X,
    Y,
    Z,
    Finish,
    Tint,
    Mass,
    Anchor,
    Group,
    Remove,
    Lamp,
    Power,
    LampTint,
}

struct Layout {
    props: Vec<Prop>,
    lights: Vec<Light>,
    selected: Option<u32>,
}
impl Layout {
    fn from(sim: &Sim) -> Self {
        let props = sim
            .w
            .props
            .iter()
            .filter(|p| !sim.w.parcel(p.id))
            .cloned()
            .collect();
        Self {
            props,
            lights: sim.w.lights.clone(),
            selected: sim.selected,
        }
    }
    fn accessible(&mut self, sim: &mut Sim) -> Result<(), String> {
        let n = self.props.len();
        self.props
            .extend(sim.w.props.iter().filter(|p| sim.w.parcel(p.id)).cloned());
        let valid = crate::save::valid_layout(&self.props, &self.lights);
        if !valid {
            self.props.truncate(n);
            return Err("Object or size limit".into());
        }
        sim.space.sync(&self.props);
        let clear = sim.space.check_parcels(&self.props);
        self.props.truncate(n);
        if let Err(e) = clear {
            sim.space.sync(&sim.w.props);
            return Err(e);
        }
        if !sim
            .space
            .clear(sim.w.body.feet, sim.w.hull_height(&sim.mover))
        {
            sim.space.sync(&sim.w.props);
            return Err("Move clear of the edit".into());
        }
        Ok(())
    }
    fn install(mut self, sim: &mut Sim) {
        self.props
            .extend(sim.w.props.iter().filter(|p| sim.w.parcel(p.id)).cloned());
        sim.w.props = self.props;
        sim.w.dynamics = Dynamics::default();
        sim.w.lights = self.lights;
        sim.selected = self.selected;
        sim.held = None;
        sim.invalidate();
    }
}
#[derive(Default)]
pub struct Editor {
    undo: Vec<Layout>,
    redo: Vec<Layout>,
    pub form: usize,
    pub grouped: bool,
    pub sheet: usize,
}
impl Editor {
    pub fn undo(&mut self, sim: &mut Sim, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(mut old) = src.pop() {
            if let Err(e) = old.accessible(sim) {
                src.push(old);
                sim.say(e);
                return;
            }
            dst.push(Layout::from(sim));
            old.install(sim);
        }
    }
    pub fn apply(&mut self, sim: &mut Sim, op: Edit, direction: i32) -> Result<(), String> {
        use Edit::*;
        let mut next = Layout::from(sim);
        let eye = sim.eye();
        let hit = sim.space.ray(eye, sim.aim() * 5.0);
        // Removing the highest-numbered original must not free its identity
        // for a different model in a shared layout.
        let id = next
            .props
            .iter()
            .chain(&sim.room.props)
            .map(|p| p.id)
            .filter(|id| *id < PARCEL)
            .max()
            .unwrap_or(0)
            + 1;
        if id >= PARCEL - 2048 {
            return Err("ID limit".into());
        }
        let step = direction as f32;
        match op {
            Place => {
                let form = sim.lib.forms.get(self.form).ok_or("Pick a form")?;
                let half = form.size * 0.5;
                let rot = Quat::from_rotation_x(form.pitch);
                let yaw = sim.w.body.yaw;
                let normal = hit.normal;
                let h = half.dot((rot.conjugate() * Quat::from_rotation_y(yaw) * normal).abs());
                let pos = hit.end + normal * (h + 0.01);
                let mut parts = vec![Block {
                    half,
                    mat: form.mat,
                    rot,
                    color: form.color,
                    solid: true,
                    ..Block::default()
                }];
                for sign in [-1.0, 1.0] {
                    let center = rot * vec3(sign * half.x * 0.87, half.y, 0.0);
                    parts.push(Block {
                        center,
                        half: vec3(half.x * 0.034, 0.004, half.z * 0.96),
                        rot,
                        mat: Mat::Rubber,
                        color: 0xf3ce80,
                        ..Block::default()
                    });
                }
                next.props.push(Prop {
                    id,
                    name: form.id.clone(),
                    pos,
                    yaw,
                    parts,
                    mass: 3.0,
                    kind: if form.loose { Kind::Loose } else { Kind::Fixed },
                    ..Prop::default()
                });
                next.selected = Some(id);
            }
            Lamp => {
                next.lights.push(Light {
                    pos: hit.end + hit.normal * 0.24,
                    radius: 5.0,
                    power: 1.2,
                    color: 0xffd3a4,
                    group: 0,
                });
            }
            Power | LampTint => {
                let lamp = next
                    .lights
                    .iter_mut()
                    .min_by(|a, b| a.pos.distance(hit.end).total_cmp(&b.pos.distance(hit.end)))
                    .ok_or("No light")?;
                if matches!(op, Power) {
                    lamp.power = (lamp.power + step * 0.25).clamp(0.0, 8.0);
                } else {
                    cycle(SWATCHES, &mut lamp.color, direction);
                }
            }
            _ => {
                let sel = sim.selected.ok_or("Look at an object first")?;
                let p = next
                    .props
                    .iter()
                    .find(|p| p.id == sel)
                    .ok_or("Selection gone")?;
                let group = p.group;
                let pivot = p.pos;
                let together = self.grouped && group != 0;
                let active = |p: &Prop| p.id == sel || (together && p.group == group);
                if matches!(op, Copy) {
                    let mut copies = vec![];
                    for p in next.props.iter().filter(|p| active(p)) {
                        let mut q = p.clone();
                        q.id = id.checked_add(copies.len() as u32).ok_or("ID limit")?;
                        q.pos += hit.end - pivot + hit.normal * 0.42;
                        q.vel = Vec3::ZERO;
                        q.group = if together { id } else { 0 };
                        copies.push(q);
                    }
                    next.props.extend(copies);
                    next.selected = Some(id);
                } else if matches!(op, Remove) {
                    next.props.retain(|p| !active(p));
                    next.selected = None;
                } else {
                    for p in next.props.iter_mut().filter(|p| active(p)) {
                        match op {
                            Yaw => {
                                let a = step * std::f32::consts::PI / 12.0;
                                p.pos = pivot + Quat::from_rotation_y(-a) * (p.pos - pivot);
                                p.yaw += a;
                            }
                            Scale => {
                                let factor = 1.12_f32.powi(direction);
                                p.pos = pivot + (p.pos - pivot) * factor;
                                for b in &mut p.parts {
                                    b.center *= factor;
                                    b.half *= factor;
                                }
                            }
                            X => p.pos.x += step * 0.15,
                            Y => p.pos.y += step * 0.15,
                            Z => p.pos.z += step * 0.15,
                            Finish => {
                                for b in &mut p.parts {
                                    cycle(FINISH, &mut b.mat, direction);
                                }
                            }
                            Tint => {
                                for b in &mut p.parts {
                                    cycle(SWATCHES, &mut b.color, direction);
                                }
                            }
                            Mass => p.mass = (p.mass + step).clamp(0.1, 250.0),
                            Anchor => {
                                p.kind = if matches!(p.kind, Kind::Loose) {
                                    Kind::Fixed
                                } else {
                                    Kind::Loose
                                };
                                p.vel = Vec3::ZERO;
                            }
                            Group => {
                                p.group = (p.group as i64 + direction as i64).rem_euclid(10) as u32
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        self.commit(sim, next)
    }

    fn commit(&mut self, sim: &mut Sim, mut next: Layout) -> Result<(), String> {
        next.accessible(sim)?;
        let cost = next.props.iter().map(|p| p.parts.len()).sum::<usize>();
        let limit = (65000 / (cost + 1)).clamp(3, 40);
        while self.undo.len() >= limit {
            self.undo.remove(0);
        }
        self.undo.push(Layout::from(sim));
        self.redo.clear();
        next.install(sim);
        Ok(())
    }
}
