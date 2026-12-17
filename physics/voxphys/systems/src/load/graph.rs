//! An owner's load graph (§9.2 of the design): cells of `n³` voxels;
//! stacks, the vertical runs of structural cells, each one unknown; links
//! between stacks side by side, each a conductance; and components, the
//! sets of stacks not grounded joined by links, each solved alone. Built a
//! cell column at a time, so an edit makes again only the columns it
//! touched and the components they were in.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use glam::{IVec2, IVec3};
use voxphys_matter::layer::unit;
use voxphys_matter::{Materials, Object, Voxel, Weakens};

/// No component (a grounded stack's).
pub(crate) const NONE: u32 = u32::MAX;
/// The stiffest a row is read as in the solve (Pa): a rigid row's infinite
/// modulus would make its links infinite (a diamond's is 1.2e12).
const STIFFEST_PA: f64 = 1e12;

/// What a row is to the load, per voxel `s` a side under gravity `g`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    /// Its voxel's weight (N).
    weight: f64,
    /// It carries (`shear_mpa > 0`); it joins (not a liquid).
    structural: bool,
    joins: bool,
    fill: f32,
    brittle: bool,
    section: f32,
    /// Cold strengths (Pa): crushed, pulled, sheared, bent (its modulus of
    /// rupture), and its modulus.
    crush: f64,
    pull: f64,
    shear: f64,
    bend: f64,
    modulus: f64,
    weakens: Weakens,
}

/// The rows of a table, read for the load.
pub(crate) struct Rows(Vec<Option<Row>>);

impl Rows {
    pub(crate) fn of(materials: &Materials, s: f32, g: f64) -> Self {
        let rows = (0..materials.len())
            .map(|i| {
                let m = materials.get(voxphys_matter::MaterialId(i as u8))?;
                let pa = |mpa: f32| f64::from(mpa) * 1e6;
                Some(Row {
                    weight: f64::from(m.voxel_density()) * f64::from(s).powi(3) * g,
                    structural: m.shear_mpa > 0.0,
                    joins: m.flows.is_none(),
                    fill: m.fill.clamp(0.0, 1.0),
                    brittle: m.brittle,
                    section: m.section.max(0.0),
                    crush: pa(m.crush_mpa),
                    pull: if m.brittle {
                        pa(m.bend_mpa) * 2.0 / 3.0
                    } else {
                        pa(m.crush_mpa)
                    },
                    shear: pa(m.shear_mpa),
                    bend: pa(m.bend_mpa),
                    modulus: pa(m.modulus_mpa).min(STIFFEST_PA),
                    weakens: m.weakens,
                })
            })
            .collect();
        Self(rows)
    }

    fn get(&self, v: Voxel) -> Option<&Row> {
        self.0
            .get(usize::from(v.material.0))
            .and_then(Option::as_ref)
    }
}

/// A voxel as the load reads it, at its temperature: its strengths times
/// `k_y,θ`, its modulus times `k_E,θ` (Pa); its area `A = f s²` (m²); its
/// own plastic moment (N·m) and own flexural stiffness (N·m²) as a smeared
/// section (§9.5).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fibre {
    pub(crate) area: f64,
    pub(crate) fill: f64,
    pub(crate) own_m: f64,
    pub(crate) own_ei: f64,
    pub(crate) brittle: bool,
    pub(crate) crush: f64,
    pub(crate) pull: f64,
    pub(crate) shear: f64,
    pub(crate) bend: f64,
    pub(crate) modulus: f64,
}

/// What a graph reads its owner's matter by.
pub(crate) struct Reader<'a> {
    pub(crate) object: &'a Object,
    pub(crate) rows: &'a Rows,
    pub(crate) ambient_c: f32,
    pub(crate) held: &'a dyn Fn(IVec3) -> bool,
}

impl Reader<'_> {
    fn row(&self, p: IVec3) -> Option<(Voxel, &Row)> {
        let v = self.object.get(p)?;
        Some((v, self.rows.get(v)?))
    }

    /// The hottest structural voxel of cell `cz` of cell column `col`
    /// (cells `n` voxels a side, °C; `f32::MIN` if it has none).
    fn hottest(&self, n: i32, (col, cz): (IVec2, i32)) -> f32 {
        let mut most = f32::MIN;
        for z in cz * n..(cz + 1) * n {
            for y in col.y * n..(col.y + 1) * n {
                for x in col.x * n..(col.x + 1) * n {
                    let p = IVec3::new(x, y, z);
                    if self.row(p).is_some_and(|(_, r)| r.structural) {
                        most = most.max(self.temperature(p));
                    }
                }
            }
        }
        most
    }

    fn temperature(&self, p: IVec3) -> f32 {
        let heat = &self.object.layers().heat;
        if heat.is_empty() {
            self.ambient_c
        } else {
            self.ambient_c + heat.get(p).theta
        }
    }

    /// Voxel `p` as a fibre at its temperature, if it is structural.
    pub(crate) fn fibre(&self, p: IVec3) -> Option<(Fibre, f32)> {
        let (_, row) = self.row(p)?;
        row.structural.then(|| {
            let t = self.temperature(p);
            (fibre(row, t, self.object.voxel_m()), t)
        })
    }

    fn structural(&self, p: IVec3) -> bool {
        self.row(p).is_some_and(|(_, r)| r.structural)
    }

    /// Whether `p` and `p + unit(axis)` are both structural and joined
    /// across an uncracked face.
    pub(crate) fn bonded(&self, p: IVec3, axis: u8) -> bool {
        let q = p + unit(axis);
        self.structural(p) && self.structural(q) && !self.object.cracked(p, axis)
    }
}

fn fibre(row: &Row, t_c: f32, s: f32) -> Fibre {
    let (k, ke) = (
        f64::from(row.weakens.strength(t_c)),
        f64::from(row.weakens.modulus(t_c)),
    );
    let (fill, s) = (f64::from(row.fill), f64::from(s));
    let area = fill * s * s;
    let (crush, pull, modulus) = (k * row.crush, k * row.pull, ke * row.modulus);
    // (A smeared voxel read as a thin square tube, a solid at fill 1: its
    // own plastic modulus `section · A s (0.25 + 0.125 (1 − f))`, its own
    // second moment `section · A s² (2 − f)/12`.)
    let section = f64::from(row.section);
    Fibre {
        area,
        fill,
        own_m: crush.min(pull) * section * area * s * (0.25 + 0.125 * (1.0 - fill)),
        own_ei: modulus * section * area * s * s * (2.0 - fill) / 12.0,
        brittle: row.brittle,
        crush,
        pull,
        shear: k * row.shear,
        bend: k * row.bend,
        modulus,
    }
}

/// A cell of a stack: what it weighs and what rests on it (N); what its
/// weakest horizontal slice takes crushed and pulled (N), the least
/// flexural stiffness of its slices about their weaker axis (`E I`, N·m²),
/// and of the slice it crushes at, the cold yield (Pa) and whether it is
/// all brittle (its buckling curve); the force through its bottom face (N,
/// compression positive), its utilisation and that in buckling, and the
/// cells of its segment between restraints (none: it is restrained) and
/// what the segment takes in buckling (N); the least plastic moment of its
/// slices bent by a pull along x and along y (N·m); its lowest structural
/// voxel and its hottest temperature (°C).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Cell {
    pub(crate) weight: f64,
    pub(crate) squash: f64,
    pub(crate) pull: f64,
    pub(crate) ei: f64,
    pub(crate) mp: [f64; 2],
    pub(crate) nb: f64,
    pub(crate) yield_pa: f64,
    pub(crate) brittle: bool,
    pub(crate) axial: f64,
    pub(crate) inflow: f64,
    pub(crate) u: f32,
    pub(crate) buckle: f32,
    pub(crate) segment: Option<(i32, i32)>,
    pub(crate) at: IVec3,
    pub(crate) hottest: f32,
}

impl Cell {
    /// Its capacities (and where it is, and how hot) read again from `a`.
    fn read(&mut self, a: &Acc) {
        let weakest = a
            .slices
            .iter()
            .filter(|l| l.squash > 0.0)
            .min_by(|p, q| p.squash.total_cmp(&q.squash));
        let least = |f: fn(&Slice) -> f64| {
            let v = a
                .slices
                .iter()
                .map(f)
                .filter(|x| *x > 0.0)
                .fold(f64::MAX, f64::min);
            if v == f64::MAX { 0.0 } else { v }
        };
        self.squash = weakest.map_or(0.0, |l| l.squash);
        self.pull = least(|l| l.pull);
        self.ei = least(Slice::ei);
        self.yield_pa = weakest.map_or(0.0, |l| l.cold / l.area.max(f64::MIN_POSITIVE));
        self.brittle = weakest.is_some_and(|l| !l.ductile);
        self.mp = [0, 1].map(|axis| a.plastic(axis));
        self.at = a.at.unwrap_or_default();
        self.hottest = a.hottest;
    }
}

/// A vertical run of structural cells (cell column `col`, from cell `z0`
/// up), one unknown `φ`; the contact force other owners press on its top
/// (N, held at its peak), the films' weight on it, and its load at its last
/// solve (N).
#[derive(Debug, Clone)]
pub(crate) struct Stack {
    pub(crate) col: IVec2,
    pub(crate) z0: i32,
    pub(crate) cells: Vec<Cell>,
    pub(crate) grounded: bool,
    pub(crate) links: Vec<u32>,
    pub(crate) comp: u32,
    pub(crate) phi: f64,
    pub(crate) moment: f64,
    pub(crate) contact: f64,
    /// The weight of the films lying on it (N).
    pub(crate) film: f64,
    pub(crate) solved: f64,
}

impl Stack {
    pub(crate) fn z1(&self) -> i32 {
        self.z0 + self.cells.len() as i32 - 1
    }

    pub(crate) fn load(&self) -> f64 {
        self.cells.iter().map(|c| c.weight).sum::<f64>() + self.contact + self.film
    }

    pub(crate) fn cell(&self, cz: i32) -> Option<&Cell> {
        usize::try_from(cz - self.z0)
            .ok()
            .and_then(|i| self.cells.get(i))
    }

    pub(crate) fn cell_mut(&mut self, cz: i32) -> Option<&mut Cell> {
        usize::try_from(cz - self.z0)
            .ok()
            .and_then(|i| self.cells.get_mut(i))
    }
}

/// A link between stacks `a` and `b` (`b`'s column is `a`'s plus one along
/// `axis`, 0 x or 1 y) over cells `z0..=z1`: its conductance `c = E I /
/// s_c³`, what it takes sheared, pulled along its axis (N) and bent (N·m),
/// whether it is all brittle; its shear (N, from `a` to `b`), moment (N·m)
/// and utilisation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Link {
    pub(crate) a: u32,
    pub(crate) b: u32,
    pub(crate) axis: u8,
    pub(crate) z0: i32,
    pub(crate) z1: i32,
    pub(crate) c: f64,
    pub(crate) shear: f64,
    pub(crate) pull: f64,
    pub(crate) bend: f64,
    pub(crate) brittle: bool,
    pub(crate) v: f64,
    pub(crate) m: f64,
    pub(crate) u: f32,
}

impl Link {
    pub(crate) fn other(&self, s: u32) -> u32 {
        if self.a == s { self.b } else { self.a }
    }
}

/// A component: its stacks (sorted), its solve's state, its load at its
/// last solve (N), and its worst utilisation then.
#[derive(Debug, Clone, Default)]
pub(crate) struct Comp {
    pub(crate) stacks: Vec<u32>,
    pub(crate) iterations: u32,
    pub(crate) grounded: bool,
    pub(crate) solved: f64,
    /// The most utilised of its stacks and links at its last check (none:
    /// not checked since it was found).
    pub(crate) worst: Option<f32>,
}

/// Slots by id, the lowest free one taken first.
#[derive(Debug, Clone)]
pub(crate) struct Slots<T> {
    items: Vec<Option<T>>,
    free: BTreeSet<u32>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            free: BTreeSet::new(),
        }
    }
}

impl<T> Slots<T> {
    pub(crate) fn insert(&mut self, t: T) -> u32 {
        if let Some(i) = self.free.pop_first()
            && let Some(slot) = self.items.get_mut(i as usize)
        {
            *slot = Some(t);
            return i;
        }
        self.items.push(Some(t));
        self.items.len() as u32 - 1
    }

    pub(crate) fn remove(&mut self, i: u32) -> Option<T> {
        let t = self.items.get_mut(i as usize)?.take();
        if t.is_some() {
            self.free.insert(i);
        }
        t
    }

    pub(crate) fn get(&self, i: u32) -> Option<&T> {
        self.items.get(i as usize).and_then(Option::as_ref)
    }

    pub(crate) fn get_mut(&mut self, i: u32) -> Option<&mut T> {
        self.items.get_mut(i as usize).and_then(Option::as_mut)
    }

    pub(crate) fn len(&self) -> usize {
        self.items.len() - self.free.len()
    }

    /// The slots taken or free: every id is under it.
    pub(crate) fn slots(&self) -> usize {
        self.items.len()
    }
}

/// What a rebuild changed: components to find again (`touched`, from
/// `seeds`) and components to solve again (`moved`: their links to the
/// ground came or went).
#[derive(Default)]
struct Ends {
    touched: BTreeSet<u32>,
    moved: BTreeSet<u32>,
    seeds: Vec<u32>,
    /// Stacks made anew (not written over in place).
    made: BTreeSet<u32>,
}

/// Links by their stacks and cells.
type Links = BTreeMap<(u32, u32, u8, i32, i32), Link>;

/// Cell columns to make again, each with the cells its edits touched
/// (`lo..=hi`): only links over those cells, or to stacks made anew, are
/// read again.
pub(crate) type Pending = BTreeMap<[i32; 2], (i32, i32)>;

/// An owner's load graph.
#[derive(Debug, Clone, Default)]
pub(crate) struct Graph {
    /// Voxels a cell side.
    pub(crate) n: i32,
    /// Read in a blow (`landing`): what is over gives at once.
    pub(crate) blow: bool,
    /// `Rates::plates_share`, as the last solve read it.
    pub(crate) plates_share: bool,
    pub(crate) stacks: Slots<Stack>,
    pub(crate) links: Slots<Link>,
    /// Each cell column's stacks, bottom up.
    pub(crate) columns: BTreeMap<[i32; 2], Vec<u32>>,
    pub(crate) comps: BTreeMap<u32, Comp>,
    pub(crate) next_comp: u32,
    /// Components to solve, and cell columns to make again.
    pub(crate) dirty: BTreeSet<u32>,
    pub(crate) pending: Pending,
    /// Components to check again on their last answer (their capacities
    /// read again), grounded stacks to check alone, and the stacks made
    /// again since last asked (their ids may be taken anew).
    pub(crate) recheck: BTreeSet<u32>,
    pub(crate) lone: BTreeSet<u32>,
    /// Stacks of components whose capacities alone were read again (what
    /// they carry is as it was): scored again, and their component checked
    /// only where one is now over (§9.6).
    pub(crate) warmed: BTreeSet<u32>,
    /// Components whose links' stiffness was read again since their last
    /// solve: solved again at the next `STIFF_TICKS`th heat swap.
    pub(crate) stiffer: BTreeSet<u32>,
    /// Stacks made again in place whose weight moved (`Graph::rebuild`):
    /// told to the triggers.
    pub(crate) reweighed: Vec<u32>,
    pub(crate) gone: Vec<u32>,
    /// Components whose links to the ground came or went (`rebuild`).
    pub(crate) moved: BTreeSet<u32>,
    /// Each component's span sagging (§9.7).
    pub(crate) sags: BTreeMap<u32, super::sag::Sagging>,
}

/// A horizontal slice of a cell, its fibres summed: what it takes crushed
/// and pulled (N), cold crushed (N) over its area (m²), whether any of it
/// is ductile, and its stiffness's moments about the cell's corner (`E A`,
/// `E A x`, `E A y`, `E A x²`, `E A y²`, and the fibres' own `E I`).
#[derive(Debug, Clone, Copy, Default)]
struct Slice {
    squash: f64,
    pull: f64,
    cold: f64,
    area: f64,
    ductile: bool,
    ea: f64,
    eax: f64,
    eay: f64,
    eaxx: f64,
    eayy: f64,
    own: f64,
}

impl Slice {
    /// Fibre `f` (cold crush `cold` Pa) at `(x, y)` (m) in it.
    fn add(&mut self, f: &Fibre, cold: f64, (x, y): (f64, f64)) {
        let ea = f.modulus * f.area;
        self.squash += f.crush * f.area;
        self.pull += f.pull * f.area;
        self.cold += cold * f.area;
        self.area += f.area;
        self.ductile |= !f.brittle;
        self.ea += ea;
        self.eax += ea * x;
        self.eay += ea * y;
        self.eaxx += ea * x * x;
        self.eayy += ea * y * y;
        self.own += f.own_ei;
    }

    /// Its flexural stiffness about its weaker axis through its centroid
    /// (N·m²): its fibres' own, plus their parallel-axis terms.
    fn ei(&self) -> f64 {
        if self.ea <= 0.0 {
            return 0.0;
        }
        let about = |m: f64, mm: f64| (mm - m * m / self.ea).max(0.0);
        self.own + about(self.eax, self.eaxx).min(about(self.eay, self.eayy))
    }
}

/// A cell's sums while it is read.
#[derive(Debug, Clone, Default)]
struct Acc {
    weight: f64,
    structural: bool,
    /// Joined to the cell below by a structural face.
    below: bool,
    slices: Vec<Slice>,
    /// Each structural voxel's slice, place in the cell (m) and fibre.
    fibres: Vec<(usize, (f64, f64), Fibre)>,
    at: Option<IVec3>,
    hottest: f32,
}

impl Acc {
    fn new(n: i32) -> Self {
        Self {
            slices: vec![Slice::default(); n as usize],
            hottest: f32::MIN,
            ..Self::default()
        }
    }

    /// Voxel `p` (of row `row`) of cell column `col`, read into it.
    fn add(&mut self, read: &Reader, (row, p): (&Row, IVec3), (n, col): (i32, IVec2)) {
        self.weight += row.weight;
        if !row.structural {
            return;
        }
        let s = read.object.voxel_m();
        let t = read.temperature(p);
        let f = fibre(row, t, s);
        self.structural = true;
        let (s, local) = (f64::from(s), p - (col * n).extend(p.z));
        let at = (
            (f64::from(local.x) + 0.5) * s,
            (f64::from(local.y) + 0.5) * s,
        );
        let slice = p.z.rem_euclid(n) as usize;
        if let Some(l) = self.slices.get_mut(slice) {
            l.add(&f, row.crush, at);
        }
        self.fibres.push((slice, at, f));
        self.hottest = self.hottest.max(t);
        let key = |q: IVec3| (q.z, q.y, q.x);
        self.at = Some(self.at.map_or(p, |q| if key(p) < key(q) { p } else { q }));
    }

    /// The least plastic moment of its slices (N·m) bent by a pull along
    /// `axis` (0 x, 1 y): each slice's fibres levered along it.
    fn plastic(&self, axis: usize) -> f64 {
        let mut least = f64::MAX;
        for k in 0..self.slices.len() {
            let mut fibres: Vec<(f64, Fibre, i32)> = self
                .fibres
                .iter()
                .filter(|(l, _, _)| *l == k)
                .map(|(_, (x, y), f)| (if axis == 0 { *x } else { *y }, *f, 0))
                .collect();
            if fibres.is_empty() {
                continue;
            }
            least = least.min(plastic_moment(&mut fibres));
        }
        if least == f64::MAX { 0.0 } else { least }
    }

    /// Cell `cz` of cell column `col`, read voxel by voxel.
    fn of_cell(read: &Reader, (n, col): (i32, IVec2), cz: i32) -> Self {
        let mut a = Self::new(n);
        for z in cz * n..(cz + 1) * n {
            for dy in 0..n {
                for dx in 0..n {
                    let p = IVec3::new(col.x * n + dx, col.y * n + dy, z);
                    if let Some((_, row)) = read.row(p).filter(|_| !(read.held)(p)) {
                        a.add(read, (row, p), (n, col));
                    }
                }
            }
        }
        a
    }
}

impl Graph {
    pub(crate) fn new(n: i32) -> Self {
        Self {
            n: n.max(1),
            ..Self::default()
        }
    }

    /// The cell column voxel `p` is in.
    pub(crate) fn column_of(&self, p: IVec3) -> [i32; 2] {
        [p.x.div_euclid(self.n), p.y.div_euclid(self.n)]
    }

    /// The stack holding voxel `p`'s cell.
    pub(crate) fn stack_at(&self, p: IVec3) -> Option<u32> {
        let cz = p.z.div_euclid(self.n);
        let ids = self.columns.get(&self.column_of(p))?;
        ids.iter().copied().find(|i| {
            self.stacks
                .get(*i)
                .is_some_and(|s| s.z0 <= cz && cz <= s.z1())
        })
    }

    /// Cells `lo..=hi` of cell column `col` were edited: it is made again,
    /// and its links over them read again.
    pub(crate) fn touch(&mut self, col: [i32; 2], (lo, hi): (i32, i32)) {
        let range = self.pending.entry(col).or_insert((lo, hi));
        *range = (range.0.min(lo), range.1.max(hi));
    }

    /// Every cell column holding matter of `object`, all its cells pending.
    pub(crate) fn all_columns(&self, object: &Object) -> Pending {
        let n = self.n;
        let mut out = Pending::new();
        for key in object.brick_keys() {
            let (x0, y0) = (key.x * voxphys_matter::BRICK, key.y * voxphys_matter::BRICK);
            let (x1, y1) = (
                x0 + voxphys_matter::BRICK - 1,
                y0 + voxphys_matter::BRICK - 1,
            );
            for cy in y0.div_euclid(n)..=y1.div_euclid(n) {
                for cx in x0.div_euclid(n)..=x1.div_euclid(n) {
                    out.insert([cx, cy], (i32::MIN, i32::MAX));
                }
            }
        }
        out
    }

    /// The pending columns made again from `read`, in place where they
    /// read as they were (a burn row stepping down, a weight-only voxel
    /// come or gone, a voxel crushed out of a cell that still holds): a
    /// stack with the extent it had (where it starts, how many cells,
    /// grounded or not) keeps its id, its component and its links, its
    /// cells' weights and capacities written over; a link joining the
    /// same stacks over the same cells is written over. What a component
    /// carries depends only on its loads and its links' stiffness, so a
    /// component is found again only where a stack of it or a link between
    /// two of its stacks came or went; solved again where a link to the
    /// ground came, went or stiffened; and otherwise scored again on its
    /// last answer where a capacity moved (`scored`), its loads told to the
    /// triggers (`reweighed`). Gives how many cells it read.
    pub(crate) fn rebuild(&mut self, read: &Reader) -> usize {
        let pending = std::mem::take(&mut self.pending);
        if pending.is_empty() {
            return 0;
        }
        let mut cells = 0;
        let mut ends = Ends::default();
        for (col, edited) in &pending {
            self.remake(read, (*col, *edited), (&mut cells, &mut ends));
        }
        self.relink(read, &pending, &mut ends);
        self.moved.extend(&ends.moved);
        for c in ends.moved.difference(&ends.touched) {
            // (Its sag was found on links that may be gone.)
            self.sags.remove(c);
            let grounded = self.comps.get(c).is_some_and(|comp| {
                comp.stacks
                    .iter()
                    .filter_map(|i| self.stacks.get(*i))
                    .any(|s| {
                        s.links.iter().filter_map(|l| self.links.get(*l)).any(|k| {
                            let ground = |i: u32| self.stacks.get(i).is_some_and(|t| t.grounded);
                            ground(k.a) || ground(k.b)
                        })
                    })
            });
            if let Some(comp) = self.comps.get_mut(c) {
                comp.grounded = grounded;
                self.dirty.insert(*c);
            }
        }
        // (The components touched found again by a search from where they
        // changed, not walked whole, where it can.)
        let live: BTreeSet<u32> = ends
            .touched
            .iter()
            .copied()
            .filter(|c| self.comps.contains_key(c))
            .collect();
        let split = self.split(&live, &ends.seeds);
        for c in &ends.touched {
            if split.is_some() {
                self.comps.remove(c);
            } else if let Some(comp) = self.comps.remove(c) {
                for i in &comp.stacks {
                    if let Some(s) = self.stacks.get_mut(*i) {
                        s.comp = NONE;
                    }
                }
                ends.seeds.extend(comp.stacks);
            }
            self.dirty.remove(c);
            self.recheck.remove(c);
            self.stiffer.remove(c);
            self.sags.remove(c);
        }
        match split {
            Some(pieces) => self.found_pieces(pieces),
            None => self.find_comps(ends.seeds),
        }
        cells
    }

    /// Cell column `col` read again where its cells `edited` (`lo..=hi`)
    /// may have changed it: its stacks there with the extent they had
    /// written over in place, the others gone or made (the cells read
    /// counted in `cells`, what changed in `ends`). It is read from the
    /// bottom of the highest stack starting under `lo` (what an edit at
    /// `lo` may join, and what weight-only cells over it weigh on) up to
    /// under the first stack starting over `hi + 1` (what may join the
    /// edit from above): the stacks outside start, end and weigh as they
    /// did. Read lower while what is read starts with weight-only cells
    /// (they weigh on the stack under), and higher while the stack over
    /// it is grounded otherwise now (its run down to what holds may pass
    /// through it).
    fn remake(
        &mut self,
        read: &Reader,
        (col, (lo, hi)): ([i32; 2], (i32, i32)),
        (cells, ends): (&mut usize, &mut Ends),
    ) {
        let old = self.columns.remove(&col).unwrap_or_default();
        let z0 = |k: usize| {
            old.get(k)
                .and_then(|i| self.stacks.get(*i))
                .map_or(i32::MAX, |s| s.z0)
        };
        let starts = |z: i32| {
            old.iter()
                .take_while(|i| self.stacks.get(**i).is_some_and(|s| s.z0 <= z))
                .count()
        };
        // (Old stacks `first..last` are read again, over cells `a..=b`.)
        let mut first = starts(lo.saturating_sub(1)).saturating_sub(1);
        let mut last = starts(hi.saturating_add(1)).max(first);
        let made = loop {
            let a = if first == 0 { i32::MIN } else { z0(first) };
            let b = if last >= old.len() {
                i32::MAX
            } else {
                z0(last) - 1
            };
            let (made, spilled) = self.read_column(read, IVec2::from_array(col), (a, b));
            if spilled && first > 0 {
                first -= 1;
                continue;
            }
            let over = old.get(last).and_then(|i| self.stacks.get(*i));
            if over.is_some_and(|s| self.grounded(read, s) != s.grounded) {
                last += 1;
                continue;
            }
            break made;
        };
        *cells += made.iter().map(|s| s.cells.len()).sum::<usize>();
        let mut was: BTreeMap<(i32, usize, bool), u32> = BTreeMap::new();
        for id in old.get(first..last).unwrap_or_default() {
            if let Some(s) = self.stacks.get(*id) {
                was.insert((s.z0, s.cells.len(), s.grounded), *id);
            }
        }
        let mut ids: Vec<u32> = old.get(..first).unwrap_or_default().to_vec();
        for new in made {
            let Some(id) = was.remove(&(new.z0, new.cells.len(), new.grounded)) else {
                let grounded = new.grounded;
                let id = self.stacks.insert(new);
                if grounded {
                    self.lone.insert(id);
                }
                ends.seeds.push(id);
                ends.made.insert(id);
                ids.push(id);
                continue;
            };
            let Some(st) = self.stacks.get_mut(id) else {
                continue;
            };
            let (mut weaker, mut heavier) = (false, false);
            for (c, n) in st.cells.iter_mut().zip(new.cells) {
                weaker |= (c.squash, c.pull, c.ei, c.mp, c.yield_pa, c.brittle)
                    != (n.squash, n.pull, n.ei, n.mp, n.yield_pa, n.brittle);
                heavier |= c.weight != n.weight;
                *c = Cell {
                    axial: c.axial,
                    inflow: c.inflow,
                    u: c.u,
                    buckle: c.buckle,
                    segment: c.segment,
                    nb: c.nb,
                    ..n
                };
            }
            if weaker {
                self.scored(id);
            }
            if heavier {
                self.reweighed.push(id);
            }
            ids.push(id);
        }
        for id in was.into_values() {
            self.drop_stack(id, ends);
        }
        ids.extend(old.get(last..).unwrap_or_default());
        self.columns.insert(col, ids);
    }

    /// The links the `pending` columns are joined by now, against those
    /// they had: each written over, gone or made (what changed in `ends`).
    /// A link reads only the voxels of its own cells on either side of its
    /// face, so one between two stacks written over in place, over cells
    /// no edit touched in either column, reads as it did: it is kept
    /// unread (its capacities as last read, as `refresh` keeps those of a
    /// column not edited).
    fn relink(&mut self, read: &Reader, pending: &Pending, ends: &mut Ends) {
        let mut want: Links = BTreeMap::new();
        let mut again: BTreeSet<u32> = BTreeSet::new();
        let mut join = |g: &Self, cols: ([i32; 2], [i32; 2]), axis: u8| {
            g.join_columns(
                read,
                (cols, axis),
                (pending, &ends.made),
                (&mut want, &mut again),
            );
        };
        for col in pending.keys() {
            for axis in 0..2u8 {
                let next = [col[0] + i32::from(axis == 0), col[1] + i32::from(axis == 1)];
                let last = [col[0] - i32::from(axis == 0), col[1] - i32::from(axis == 1)];
                join(self, (*col, next), axis);
                if !pending.contains_key(&last) {
                    join(self, (last, *col), axis);
                }
            }
        }
        for l in again {
            let Some(k) = self.links.get(l).copied() else {
                continue;
            };
            let Some(again) = want.remove(&(k.a, k.b, k.axis, k.z0, k.z1)) else {
                self.links.remove(l);
                for i in [k.a, k.b] {
                    if let Some(s) = self.stacks.get_mut(i) {
                        s.links.retain(|x| *x != l);
                    }
                }
                self.joined((k.a, k.b), ends);
                continue;
            };
            let stiffer = k.c != again.c;
            let weaker = (k.shear, k.pull, k.bend, k.brittle)
                != (again.shear, again.pull, again.bend, again.brittle);
            if let Some(k) = self.links.get_mut(l) {
                (k.c, k.shear, k.pull, k.bend, k.brittle) =
                    (again.c, again.shear, again.pull, again.bend, again.brittle);
            }
            for i in [k.a, k.b] {
                match self.stacks.get(i).map(|s| s.comp) {
                    Some(c) if stiffer && c != NONE => {
                        self.dirty.insert(c);
                    }
                    Some(_) if stiffer || weaker => self.scored(i),
                    _ => {}
                }
            }
        }
        for link in want.into_values() {
            let (i, j) = (link.a, link.b);
            let id = self.links.insert(link);
            for s in [i, j] {
                if let Some(s) = self.stacks.get_mut(s) {
                    s.links.push(id);
                }
            }
            self.joined((i, j), ends);
        }
    }

    /// Stack `id` is gone, with its links.
    fn drop_stack(&mut self, id: u32, ends: &mut Ends) {
        let Some(stack) = self.stacks.remove(id) else {
            return;
        };
        self.gone.push(id);
        self.lone.remove(&id);
        self.warmed.remove(&id);
        ends.touched.insert(stack.comp);
        for l in stack.links {
            let Some(k) = self.links.remove(l) else {
                continue;
            };
            let other = k.other(id);
            let Some(o) = self.stacks.get_mut(other) else {
                continue;
            };
            o.links.retain(|x| *x != l);
            if stack.grounded {
                ends.moved.insert(o.comp);
            } else {
                ends.touched.insert(o.comp);
                ends.seeds.push(other);
            }
        }
    }

    /// A link between stacks `a` and `b` came or went: the component
    /// they join is found again; one joined to the ground, solved again.
    fn joined(&self, (a, b): (u32, u32), ends: &mut Ends) {
        let (Some(s), Some(t)) = (self.stacks.get(a), self.stacks.get(b)) else {
            return;
        };
        match (s.grounded, t.grounded) {
            (false, false) => {
                ends.touched.extend([s.comp, t.comp]);
                ends.seeds.extend([a, b]);
            }
            (true, false) => {
                ends.moved.insert(t.comp);
            }
            (false, true) => {
                ends.moved.insert(s.comp);
            }
            (true, true) => {}
        }
    }

    /// Stack `i`'s capacities moved: scored again on its component's last
    /// answer, or checked alone if it is grounded.
    fn scored(&mut self, i: u32) {
        match self.stacks.get(i) {
            Some(s) if s.grounded => {
                self.lone.insert(i);
            }
            Some(s) if s.comp != NONE => {
                self.warmed.insert(i);
            }
            _ => {}
        }
    }

    /// The capacities of the cells `cz0..=cz1` of cell column `col`, and of
    /// the links of its stacks there, read again from `read` (their
    /// temperatures changed), and with `stiff`, the links' conductances
    /// too. Gives the stacks it touched (each end of a link read again).
    pub(crate) fn refresh(
        &mut self,
        read: &Reader,
        (col, cz0, cz1): (IVec2, i32, i32),
        stiff: bool,
    ) -> Vec<u32> {
        let n = self.n;
        let ids = self
            .columns
            .get(&col.to_array())
            .cloned()
            .unwrap_or_default();
        let mut touched = Vec::new();
        for id in ids {
            let Some(stack) = self.stacks.get_mut(id) else {
                continue;
            };
            let (lo, hi) = (stack.z0.max(cz0), stack.z1().min(cz1));
            if lo > hi {
                continue;
            }
            // (Only the cells whose own hottest structural voxel moved
            // `REFRESH_K` since they were read, unless stiffness is read.)
            let mut read_again = Vec::new();
            for cz in lo..=hi {
                let Some(c) = stack.cell_mut(cz) else {
                    continue;
                };
                if !stiff && (read.hottest(n, (col, cz)) - c.hottest).abs() < super::REFRESH_K {
                    continue;
                }
                let a = Acc::of_cell(read, (n, col), cz);
                if a.structural {
                    c.read(&a);
                }
                read_again.push(cz);
            }
            if read_again.is_empty() {
                continue;
            }
            touched.push(id);
            let links = stack.links.clone();
            for l in links {
                let Some(k) = self.links.get(l).copied() else {
                    continue;
                };
                if !read_again.iter().any(|z| (k.z0..=k.z1).contains(z)) {
                    continue;
                }
                let Some(from) = self.stacks.get(k.a).map(|s| s.col) else {
                    continue;
                };
                let Some(again) = link(read, (n, from), k.axis, (k.z0, k.z1)) else {
                    continue;
                };
                if let Some(k) = self.links.get_mut(l) {
                    (k.shear, k.pull, k.bend, k.brittle) =
                        (again.shear, again.pull, again.bend, again.brittle);
                    if stiff {
                        k.c = again.c;
                    }
                }
                touched.push(k.other(id));
            }
        }
        touched.sort_unstable();
        touched.dedup();
        touched
    }

    /// The stacks of cell column `col` over its cells `a..=b`, read from
    /// its voxels, and whether weight-only cells there have no stack under
    /// them there.
    fn read_column(&self, read: &Reader, col: IVec2, (a, b): (i32, i32)) -> (Vec<Stack>, bool) {
        let n = self.n;
        let mut acc: BTreeMap<i32, Acc> = BTreeMap::new();
        // (From the voxel under the cells, for what joins from below.)
        let zs = (
            a.saturating_mul(n).saturating_sub(1),
            b.saturating_add(1).saturating_mul(n).saturating_sub(1),
        );
        for dy in 0..n {
            for dx in 0..n {
                let (x, y) = (col.x * n + dx, col.y * n + dy);
                let mut prev: Option<(i32, bool)> = None;
                for (z, v) in read.object.column_within(x, y, zs) {
                    let p = IVec3::new(x, y, z);
                    // (What is held is the ground: it carries itself.)
                    let Some(row) = read.rows.get(v).filter(|_| !(read.held)(p)) else {
                        prev = None;
                        continue;
                    };
                    let cz = z.div_euclid(n);
                    if cz < a {
                        prev = Some((z, row.structural));
                        continue;
                    }
                    let a = acc.entry(cz).or_insert_with(|| Acc::new(n));
                    a.add(read, (row, p), (n, col));
                    let crossed = (z - 1).div_euclid(n) != cz;
                    if row.structural
                        && crossed
                        && prev == Some((z - 1, true))
                        && !read.object.cracked(p - IVec3::Z, 2)
                    {
                        a.below = true;
                    }
                    prev = Some((z, row.structural));
                }
            }
        }
        let mut stacks: Vec<Stack> = Vec::new();
        let mut spilled = false;
        for (cz, a) in acc {
            if !a.structural {
                // (Weight only: onto the structural cell under it in its
                // column, or the ground.)
                match stacks.last_mut().and_then(|s| s.cells.last_mut()) {
                    Some(c) => c.weight += a.weight,
                    None => spilled = true,
                }
                continue;
            }
            let mut cell = Cell {
                weight: a.weight,
                ..Cell::default()
            };
            cell.read(&a);
            match stacks.last_mut() {
                Some(s) if a.below && s.z1() == cz - 1 => s.cells.push(cell),
                _ => stacks.push(Stack {
                    col,
                    z0: cz,
                    cells: vec![cell],
                    grounded: false,
                    links: Vec::new(),
                    comp: NONE,
                    phi: 0.0,
                    moment: 0.0,
                    contact: 0.0,
                    film: 0.0,
                    solved: 0.0,
                }),
            }
        }
        for s in &mut stacks {
            s.grounded = self.grounded(read, s);
        }
        (stacks, spilled)
    }

    /// Whether the run of matter under stack `s`'s bottom reaches a voxel
    /// its owner holds: from each lowest structural voxel of its bottom
    /// cell, down through what joins and carries nothing (weight only: a
    /// structural voxel below is another stack's, which it rests on) to
    /// matter held (the ground, which is in no stack).
    fn grounded(&self, read: &Reader, s: &Stack) -> bool {
        let n = self.n;
        for dy in 0..n {
            for dx in 0..n {
                let (x, y) = (s.col.x * n + dx, s.col.y * n + dy);
                let lowest = (s.z0 * n..(s.z0 + 1) * n)
                    .map(|z| IVec3::new(x, y, z))
                    .find(|p| read.row(*p).is_some_and(|(_, r)| r.structural));
                let Some(mut p) = lowest else { continue };
                loop {
                    let q = p - IVec3::Z;
                    if (read.held)(p) || ((read.held)(q) && read.row(q).is_some()) {
                        return true;
                    }
                    let Some((_, row)) = read.row(q) else { break };
                    if row.structural || !row.joins || read.object.cracked(q, 2) {
                        break;
                    }
                    p = q;
                }
            }
        }
        false
    }

    /// The links between the stacks of cell columns `a` and `b` (`b` one
    /// further along `axis`) read again, put in `out` by their stacks and
    /// cells, and the links they had there in `again`; but not between two
    /// stacks not `made` anew over cells no edit touched in either column
    /// (`pending`): such a link, or none, reads as it did. A column's
    /// stacks are bottom up and apart, so each meets the next column's
    /// that overlap it in one sweep.
    fn join_columns(
        &self,
        read: &Reader,
        ((a, b), axis): (([i32; 2], [i32; 2]), u8),
        (pending, made): (&Pending, &BTreeSet<u32>),
        (out, again): (&mut Links, &mut BTreeSet<u32>),
    ) {
        let (Some(left), Some(right)) = (self.columns.get(&a), self.columns.get(&b)) else {
            return;
        };
        let edited = |c: &[i32; 2], (z0, z1): (i32, i32)| {
            pending
                .get(c)
                .is_some_and(|(lo, hi)| z0 <= *hi && *lo <= z1)
        };
        let (mut li, mut ri) = (0, 0);
        while let (Some(i), Some(j)) = (left.get(li), right.get(ri)) {
            let (Some(s), Some(t)) = (self.stacks.get(*i), self.stacks.get(*j)) else {
                // (Not met: every id in a column is a stack.)
                li += 1;
                continue;
            };
            let (z0, z1) = (s.z0.max(t.z0), s.z1().min(t.z1()));
            if s.z1() <= t.z1() {
                li += 1;
            } else {
                ri += 1;
            }
            if z0 > z1 || (s.grounded && t.grounded) {
                continue;
            }
            if !made.contains(i)
                && !made.contains(j)
                && !edited(&a, (z0, z1))
                && !edited(&b, (z0, z1))
            {
                continue;
            }
            let key = (*i, *j, axis, z0, z1);
            let had = s.links.iter().copied().find(|l| {
                self.links
                    .get(*l)
                    .is_some_and(|k| (k.a, k.b, k.axis, k.z0, k.z1) == key)
            });
            again.extend(had);
            if let Some(link) = link(read, (self.n, IVec2::from_array(a)), axis, (z0, z1)) {
                out.insert(
                    key,
                    Link {
                        a: *i,
                        b: *j,
                        ..link
                    },
                );
            }
        }
    }

    /// The pieces the components `touched` are in now that they changed
    /// where `seeds` are (each stack of them next to a link or stack come
    /// or gone, and the stacks made anew), each its stacks in order: one
    /// search from each seed, taken a stack at a time in turn, those that
    /// meet joined, each knowing the components it has reached. A search
    /// that runs out has found a whole piece. Every piece holding a stack
    /// of a component touched holds a seed of it, and two of them meet
    /// only through what is that component's or what came (whose ends are
    /// seeds, joined first); so once the searches not run out have each
    /// reached a component, and no two the same, each one's piece is what
    /// it reached and what no search reached of its components. The
    /// pieces are those a walk of the whole would find (`find_comps`),
    /// found in about the size of all but the largest of each component.
    /// None where the seeds reach a stack of a component not touched, or
    /// the searches pass as many stacks as were touched: then those are walked
    /// whole.
    fn split(&self, touched: &BTreeSet<u32>, seeds: &[u32]) -> Option<Vec<Vec<u32>>> {
        let size: usize = touched
            .iter()
            .filter_map(|c| self.comps.get(c))
            .map(|c| c.stacks.len())
            .sum();
        // (Whether stack `i` is searched: of a component touched or none;
        // not grounded. None: another component's.)
        let ours = |i: u32| match self.stacks.get(i) {
            Some(s) if s.grounded => Some(None),
            Some(s) if s.comp == NONE || touched.contains(&s.comp) => Some(Some(s.comp)),
            Some(_) => None,
            None => Some(None),
        };
        let mut search = Search {
            parent: Vec::new(),
            queue: Vec::new(),
            reached: Vec::new(),
            label: HashMap::new(),
        };
        let mut sorted = seeds.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        for i in sorted {
            let Some(comp) = ours(i)? else { continue };
            if search.label.contains_key(&i) {
                continue;
            }
            let g = search.parent.len();
            search.parent.push(g);
            search.queue.push(VecDeque::new());
            search.reached.push(BTreeSet::new());
            search.add(i, comp, g);
        }
        // (Each stack taken: its unreached neighbours its search's, a
        // neighbour another's joining them.)
        let take = |search: &mut Search, i: u32, g: usize| -> Option<()> {
            for l in self
                .stacks
                .get(i)
                .map(|s| s.links.as_slice())
                .unwrap_or_default()
            {
                let Some(j) = self.links.get(*l).map(|k| k.other(i)) else {
                    continue;
                };
                let Some(comp) = ours(j)? else { continue };
                match search.label.get(&j).copied() {
                    None => search.add(j, comp, root(&search.parent, g)),
                    Some(h) => search.join(g, h),
                }
            }
            Some(())
        };
        // (The seeds first: what came joins its searches at once.)
        for g in 0..search.parent.len() {
            let r = root(&search.parent, g);
            let Some(i) = search.queue.get_mut(r).and_then(VecDeque::pop_front) else {
                continue;
            };
            take(&mut search, i, r)?;
        }
        loop {
            let now = search.open();
            let mut seen: BTreeSet<u32> = BTreeSet::new();
            let apart = now.iter().all(|g| {
                search
                    .reached
                    .get(*g)
                    .is_some_and(|r| !r.is_empty() && r.iter().all(|c| seen.insert(*c)))
            });
            if apart {
                break;
            }
            if search.label.len() > size {
                return None;
            }
            for g in now {
                let g = root(&search.parent, g);
                let Some(i) = search.queue.get_mut(g).and_then(VecDeque::pop_front) else {
                    continue;
                };
                take(&mut search, i, g)?;
            }
        }
        self.pieces_of(&search, touched)
    }

    /// The pieces `search` found of the components `touched` (`split`).
    fn pieces_of(&self, search: &Search, touched: &BTreeSet<u32>) -> Option<Vec<Vec<u32>>> {
        let mut pieces: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for (i, g) in &search.label {
            pieces.entry(root(&search.parent, *g)).or_default().push(*i);
        }
        let mut owner: BTreeMap<u32, usize> = BTreeMap::new();
        for g in search.open() {
            for c in search.reached.get(g).into_iter().flatten() {
                owner.insert(*c, g);
            }
        }
        for c in touched {
            let Some(comp) = self.comps.get(c) else {
                continue;
            };
            let mut unreached = comp.stacks.iter().copied().filter(|i| {
                !search.label.contains_key(i)
                    && self
                        .stacks
                        .get(*i)
                        .is_some_and(|s| s.comp == *c && !s.grounded)
            });
            match owner.get(c) {
                Some(g) => pieces.entry(*g).or_default().extend(unreached),
                // (Not met: a piece of it unreached holds a seed of it.)
                None if unreached.next().is_some() => return None,
                None => {}
            }
        }
        Some(
            pieces
                .into_values()
                .map(|mut p| {
                    p.sort_unstable();
                    p
                })
                .collect(),
        )
    }

    /// Components made of `pieces` (each its stacks in order), numbered in
    /// order of their least stack, as `find_comps` numbers them; each new,
    /// and marked to solve.
    fn found_pieces(&mut self, mut pieces: Vec<Vec<u32>>) {
        pieces.sort_unstable_by_key(|p| p.first().copied());
        for stacks in pieces {
            let id = self.next_comp;
            self.next_comp += 1;
            let mut grounded = false;
            for i in &stacks {
                let Some(st) = self.stacks.get(*i) else {
                    continue;
                };
                grounded |= st
                    .links
                    .iter()
                    .filter_map(|l| self.links.get(*l))
                    .any(|k| self.stacks.get(k.other(*i)).is_some_and(|o| o.grounded));
            }
            for i in &stacks {
                if let Some(st) = self.stacks.get_mut(*i) {
                    st.comp = id;
                }
            }
            self.comps.insert(
                id,
                Comp {
                    stacks,
                    grounded,
                    ..Comp::default()
                },
            );
            self.dirty.insert(id);
        }
    }

    /// The components of the stacks not grounded reached from `seeds`
    /// through links, each new and marked to solve.
    fn find_comps(&mut self, mut seeds: Vec<u32>) {
        seeds.sort_unstable();
        seeds.dedup();
        for seed in seeds {
            match self.stacks.get(seed) {
                Some(s) if !s.grounded && s.comp == NONE => {}
                _ => continue,
            }
            let id = self.next_comp;
            self.next_comp += 1;
            let mut comp = Comp::default();
            let mut todo = vec![seed];
            if let Some(s) = self.stacks.get_mut(seed) {
                s.comp = id;
            }
            while let Some(i) = todo.pop() {
                comp.stacks.push(i);
                let links = self
                    .stacks
                    .get(i)
                    .map(|s| s.links.clone())
                    .unwrap_or_default();
                for l in links {
                    let Some(other) = self.links.get(l).map(|k| k.other(i)) else {
                        continue;
                    };
                    match self.stacks.get_mut(other) {
                        Some(o) if o.grounded => comp.grounded = true,
                        Some(o) if o.comp == NONE => {
                            o.comp = id;
                            todo.push(other);
                        }
                        _ => {}
                    }
                }
            }
            comp.stacks.sort_unstable();
            self.comps.insert(id, comp);
            self.dirty.insert(id);
        }
    }
}

/// The link across the face between cell column `col` and the next along
/// `axis`, over cells `z0..=z1`: its fibres are the structural voxel pairs
/// across it joined by an uncracked face, each the weaker side's; none if
/// it has none.
fn link(read: &Reader, (n, col): (i32, IVec2), axis: u8, (z0, z1): (i32, i32)) -> Option<Link> {
    let s = f64::from(read.object.voxel_m());
    let mut fibres: Vec<(f64, Fibre, i32)> = Vec::new();
    for z in z0 * n..(z1 + 1) * n {
        for j in 0..n {
            let p = if axis == 0 {
                IVec3::new(col.x * n + n - 1, col.y * n + j, z)
            } else {
                IVec3::new(col.x * n + j, col.y * n + n - 1, z)
            };
            if !read.bonded(p, axis) {
                continue;
            }
            let (Some((f, _)), Some((g, _))) = (read.fibre(p), read.fibre(p + unit(axis))) else {
                continue;
            };
            fibres.push(((f64::from(z) + 0.5) * s, weaker(&f, &g), j));
        }
    }
    if fibres.is_empty() {
        return None;
    }
    let sc = f64::from(n) * s;
    let area: f64 = fibres.iter().map(|(_, f, _)| f.area).sum();
    let mid = fibres.iter().map(|(z, f, _)| z * f.area).sum::<f64>() / area.max(f64::MIN_POSITIVE);
    let ei: f64 = fibres
        .iter()
        .map(|(z, f, _)| f.own_ei + f.modulus * f.area * (z - mid).powi(2))
        .sum();
    let brittle = fibres.iter().all(|(_, f, _)| f.brittle);
    let bend = if brittle {
        elastic_moment(&fibres, (n, s))
    } else {
        plastic_moment(&mut fibres)
    };
    Some(Link {
        a: NONE,
        b: NONE,
        axis,
        z0,
        z1,
        c: ei / sc.powi(3),
        shear: fibres.iter().map(|(_, f, _)| f.shear * f.area).sum(),
        pull: fibres.iter().map(|(_, f, _)| f.pull * f.area).sum(),
        bend,
        brittle,
        v: 0.0,
        m: 0.0,
        u: 0.0,
    })
}

/// The fibre a joint between `f` and `g` is: it carries what the weaker
/// member carries, mode by mode, whichever is `f`. Its area and fill are
/// the slenderer member's, each stress set so that its area times it is the
/// lesser of the two members' forces (crushed, pulled, sheared; bent, all
/// brittle, by `bend · fill²`, as its strip's elastic moment goes); its own
/// plastic moment is the lesser of theirs. Its stiffness is the two
/// members' half voxels in series, `E A` and its own `E I` alike. Two like
/// voxels give either.
fn weaker(f: &Fibre, g: &Fibre) -> Fibre {
    let (a, b) = if g.area < f.area { (g, f) } else { (f, g) };
    // (Equal areas are equal fills: which is `a` then changes nothing.)
    let per = |by: f64, x: f64, y: f64, bx: f64| {
        if by > 0.0 {
            (x * by).min(y * bx) / by
        } else {
            0.0
        }
    };
    let force = |x: f64, y: f64| per(a.area, x, y, b.area);
    let series = |x: f64, y: f64| {
        if x > 0.0 && y > 0.0 {
            2.0 / (1.0 / x + 1.0 / y)
        } else {
            0.0
        }
    };
    Fibre {
        area: a.area,
        fill: a.fill,
        own_m: a.own_m.min(b.own_m),
        own_ei: series(a.own_ei, b.own_ei),
        brittle: a.brittle || b.brittle,
        crush: force(a.crush, b.crush),
        pull: force(a.pull, b.pull),
        shear: force(a.shear, b.shear),
        bend: per(a.fill.powi(2), a.bend, b.bend, b.fill.powi(2)),
        modulus: if a.area > 0.0 {
            series(a.modulus * a.area, b.modulus * b.area) / a.area
        } else {
            0.0
        },
    }
}

/// An all-brittle section's moment (the engine's elastic rule): over each
/// strip a voxel wide across it, `bend · s t²/6` with `t = Σ fill · s`.
fn elastic_moment(fibres: &[(f64, Fibre, i32)], (n, s): (i32, f64)) -> f64 {
    (0..n)
        .map(|j| {
            let strip = fibres.iter().filter(|(_, _, k)| *k == j);
            let t: f64 = strip.clone().map(|(_, f, _)| f.fill * s).sum();
            let bend = strip.map(|(_, f, _)| f.bend).fold(f64::MAX, f64::min);
            if bend == f64::MAX {
                0.0
            } else {
                bend * s * t * t / 6.0
            }
        })
        .sum()
}

/// A section's plastic moment (sagging): about the axis where what its
/// fibres above take crushed balances what those below take pulled, each
/// fibre's force times its distance from it, plus each fibre's own
/// plastic moment `f Z_own`.
fn plastic_moment(fibres: &mut [(f64, Fibre, i32)]) -> f64 {
    fibres.sort_by(|a, b| b.0.total_cmp(&a.0));
    let pulled: f64 = fibres.iter().map(|(_, f, _)| f.pull * f.area).sum();
    // (Down from the top: the fibre where the crushed above reaches the
    // pulled below holds the axis.)
    let (mut above, mut below) = (0.0, pulled);
    let mut axis = fibres.first().map_or(0.0, |f| f.0);
    for (z, f, _) in fibres.iter() {
        let (c, t) = (f.crush * f.area, f.pull * f.area);
        if above + c >= below - t {
            axis = *z;
            break;
        }
        above += c;
        below -= t;
    }
    fibres
        .iter()
        .map(|(z, f, _)| {
            let lever = if *z > axis {
                f.crush * f.area * (z - axis)
            } else {
                f.pull * f.area * (axis - z)
            };
            lever + f.own_m
        })
        .sum()
}

/// The root of search `g` among those joined (`parent`).
fn root(parent: &[usize], mut g: usize) -> usize {
    while let Some(&p) = parent.get(g) {
        if p == g {
            break;
        }
        g = p;
    }
    g
}
/// The searches of `Graph::split`: each one's parent once joined, its
/// stacks still to take, the components it has reached; and each stack's
/// search.
struct Search {
    parent: Vec<usize>,
    queue: Vec<VecDeque<u32>>,
    reached: Vec<BTreeSet<u32>>,
    label: HashMap<u32, usize>,
}
impl Search {
    fn add(&mut self, i: u32, comp: u32, g: usize) {
        self.label.insert(i, g);
        if let Some(q) = self.queue.get_mut(g) {
            q.push_back(i);
        }
        if let Some(r) = self.reached.get_mut(g)
            && comp != NONE
        {
            r.insert(comp);
        }
    }
    /// Its searches still going: each a root with stacks yet to take.
    fn open(&self) -> Vec<usize> {
        (0..self.parent.len())
            .filter(|g| {
                self.parent.get(*g) == Some(g) && self.queue.get(*g).is_some_and(|q| !q.is_empty())
            })
            .collect()
    }
    fn join(&mut self, g: usize, h: usize) {
        let (g, h) = (root(&self.parent, g), root(&self.parent, h));
        if g == h {
            return;
        }
        let q = self
            .queue
            .get_mut(h)
            .map(std::mem::take)
            .unwrap_or_default();
        let r = self
            .reached
            .get_mut(h)
            .map(std::mem::take)
            .unwrap_or_default();
        if let Some(x) = self.queue.get_mut(g) {
            x.extend(q);
        }
        if let Some(x) = self.reached.get_mut(g) {
            x.extend(r);
        }
        if let Some(x) = self.parent.get_mut(h) {
            *x = g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 12 × 12 grid of one-cell stacks joined to their neighbours, its
    /// left edge grounded, its components found whole.
    fn grid() -> Graph {
        let mut g = Graph::new(1);
        let mut at = BTreeMap::new();
        for y in 0..12 {
            for x in 0..12 {
                let id = g.stacks.insert(Stack {
                    col: IVec2::new(x, y),
                    z0: 0,
                    cells: vec![Cell::default()],
                    grounded: x == 0,
                    links: Vec::new(),
                    comp: NONE,
                    phi: 0.0,
                    moment: 0.0,
                    contact: 0.0,
                    film: 0.0,
                    solved: 0.0,
                });
                at.insert((x, y), id);
            }
        }
        for ((x, y), a) in at.clone() {
            for (axis, (nx, ny)) in [(0u8, (x + 1, y)), (1, (x, y + 1))] {
                let Some(b) = at.get(&(nx, ny)).copied() else {
                    continue;
                };
                let l = g.links.insert(Link {
                    a,
                    b,
                    axis,
                    z0: 0,
                    z1: 0,
                    c: 1.0,
                    shear: 1.0,
                    pull: 1.0,
                    bend: 1.0,
                    brittle: false,
                    v: 0.0,
                    m: 0.0,
                    u: 0.0,
                });
                for s in [a, b] {
                    if let Some(s) = g.stacks.get_mut(s) {
                        s.links.push(l);
                    }
                }
            }
        }
        let seeds: Vec<u32> = at.values().copied().collect();
        g.find_comps(seeds);
        g
    }

    /// The stacks of each component, as sets.
    fn pieces(g: &Graph) -> BTreeSet<Vec<u32>> {
        g.comps.values().map(|c| c.stacks.clone()).collect()
    }

    /// Links cut along a line split the grid's component as a walk of the
    /// whole would, from the cut's ends alone, numbered alike.
    #[test]
    fn a_component_cut_splits_as_a_walk_of_the_whole_finds() {
        for cut_x in [3, 6, 10] {
            let mut g = grid();
            let mut seeds = Vec::new();
            let mut touched = BTreeSet::new();
            let cut: Vec<u32> = (0..g.links.items.len() as u32)
                .filter(|l| {
                    g.links.get(*l).is_some_and(|k| {
                        k.axis == 0 && g.stacks.get(k.a).is_some_and(|s| s.col.x == cut_x)
                    })
                })
                .collect();
            for l in cut {
                let Some(k) = g.links.remove(l) else { continue };
                for i in [k.a, k.b] {
                    if let Some(s) = g.stacks.get_mut(i) {
                        s.links.retain(|x| *x != l);
                        touched.insert(s.comp);
                    }
                    seeds.push(i);
                }
            }
            let before: Vec<u32> = touched.iter().copied().collect();
            let Some(split) = g.split(&touched, &seeds) else {
                panic!("cut at {cut_x}: walked whole")
            };
            let mut walked = g.clone();
            for c in &before {
                if let Some(comp) = walked.comps.remove(c) {
                    for i in &comp.stacks {
                        if let Some(s) = walked.stacks.get_mut(*i) {
                            s.comp = NONE;
                        }
                    }
                    walked.find_comps(comp.stacks);
                }
            }
            for c in &before {
                g.comps.remove(c);
            }
            g.found_pieces(split);
            assert_eq!(pieces(&g), pieces(&walked), "cut at {cut_x}");
            let ids = |g: &Graph| g.comps.keys().copied().collect::<Vec<u32>>();
            assert_eq!(
                ids(&g),
                ids(&walked),
                "cut at {cut_x}: numbered as found whole"
            );
        }
    }

    /// The link across the face between voxels of rows `a` (at the origin)
    /// and `b` (on along x), 0.5 m voxels, one cell each.
    fn joint(m: &Materials, a: voxphys_matter::MaterialId, b: voxphys_matter::MaterialId) -> Link {
        let s = 0.5f32;
        let mut o = Object::new(s);
        o.set(IVec3::ZERO, Some(Voxel::new(a, 0)));
        o.set(IVec3::X, Some(Voxel::new(b, 0)));
        let rows = Rows::of(m, s, 9.81);
        let read = Reader {
            object: &o,
            rows: &rows,
            ambient_c: 20.0,
            held: &|_| false,
        };
        link(&read, (1, IVec2::ZERO), 0, (0, 0)).unwrap()
    }

    /// Whether two links take the same in every mode, and are as stiff.
    fn alike(k: &Link, l: &Link) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
        near(k.shear, l.shear) && near(k.pull, l.pull) && near(k.bend, l.bend) && near(k.c, l.c)
    }

    /// A joint carries what the weaker of its two members carries, mode by
    /// mode, whichever comes first: a steel strut (275 MPa crushed and
    /// pulled, 159 sheared) of `fill` beside a full concrete voxel (30 MPa,
    /// 6 sheared, ductile so pulled as crushed), both 0.5 m voxels (0.25 m²
    /// a face). Bent, one fibre is its own plastic moment (engine §14),
    /// `f_y · A s (0.25 + 0.125 (1 − f))`: the concrete's 30 MPa · 0.25 m² ·
    /// 0.5 m · 0.25 = 0.9375 MN·m. At fill 0.02 (0.005 m²) the steel is the
    /// weaker: 795 kN sheared, 1.375 MN pulled, 275 MPa · 0.005 · 0.5 ·
    /// 0.3725 = 0.2561 MN·m bent, against the concrete's 1.5 MN, 7.5 MN and
    /// 0.9375 MN·m. At fill 0.2 (0.05 m²: 7.95 MN, 13.75 MN, 2.406 MN·m) the
    /// concrete is, in every mode.
    #[test]
    fn a_joint_carries_what_the_weaker_of_its_two_members_carries() {
        use voxphys_matter::Material;
        for (fill, shear, pull, bend) in [
            (0.02, 795e3, 1.375e6, 256_093.75),
            (0.2, 1.5e6, 7.5e6, 937_500.0),
        ] {
            let mut m = Materials::default();
            let steel = m
                .add(Material {
                    crush_mpa: 275.0,
                    shear_mpa: 159.0,
                    modulus_mpa: 210_000.0,
                    fill,
                    ..Material::solid("steel", 7850.0)
                })
                .unwrap();
            let concrete = m
                .add(Material {
                    crush_mpa: 30.0,
                    shear_mpa: 6.0,
                    modulus_mpa: 30_000.0,
                    ..Material::solid("concrete", 2400.0)
                })
                .unwrap();
            let k = joint(&m, steel, concrete);
            let near = |got: f64, want: f64| (got - want).abs() <= 1e-6 * want;
            assert!(
                near(k.shear, shear),
                "fill {fill}: sheared {} against {shear}",
                k.shear
            );
            assert!(
                near(k.pull, pull),
                "fill {fill}: pulled {} against {pull}",
                k.pull
            );
            assert!(
                near(k.bend, bend),
                "fill {fill}: bent {} against {bend}",
                k.bend
            );
            let swapped = joint(&m, concrete, steel);
            assert!(
                alike(&k, &swapped),
                "fill {fill}: {k:?} swapped {swapped:?}"
            );
        }
    }

    /// Two full steel voxels alike but for their section (1 and 0.1 of a
    /// solid's): the joint bends at the slighter one's own plastic moment,
    /// 275 MPa · 0.1 · 0.25 m² · 0.5 m · 0.25 = 0.8594 MN·m, whichever
    /// comes first.
    #[test]
    fn a_joint_of_two_sections_bends_as_the_slighter_whichever_comes_first() {
        use voxphys_matter::Material;
        let mut m = Materials::default();
        let mut steel = |section: f32| {
            m.add(Material {
                crush_mpa: 275.0,
                shear_mpa: 159.0,
                modulus_mpa: 210_000.0,
                section,
                ..Material::solid("steel", 7850.0)
            })
            .unwrap()
        };
        let (solid, slight) = (steel(1.0), steel(0.1));
        let (k, l) = (joint(&m, solid, slight), joint(&m, slight, solid));
        let want = 859_375.0;
        for (order, bend) in [("solid first", k.bend), ("slight first", l.bend)] {
            assert!(
                (bend - want).abs() <= 1e-6 * want,
                "{order}: bent {bend} against {want}"
            );
        }
        assert!(alike(&k, &l), "{k:?} swapped {l:?}");
    }
}
