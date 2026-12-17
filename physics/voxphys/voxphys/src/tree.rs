//! The joints' equality rows solved exactly, a tree at a time, in time
//! linear in its parts (Baraff 1996, "Linear-Time Dynamics using Lagrange
//! Multipliers"; `docs/engine.md` §5).
//!
//! Solved one row after another (Gauss-Seidel), a joint between a heavy
//! part and a light one converges at the light one's pace: a light foot
//! under a heavy body, or a light limb just stopped by the ground under a
//! heavy trunk, hands most of each pass's correction to the light part and
//! takes many passes to carry it to the heavy one. So each tree of parts
//! and joints (the joints' points, a hinge's axes, a universal's angle
//! between its axes, a fixed joint's turn) is solved at once, exactly: the
//! sparse system of the parts' masses and the joints' rows, factored once a
//! substep (`Forest::factor`) and solved in each pass (`Forest::solve`, and
//! the pseudo-velocity's carry, `Forest::carry`). Limits, muscles, dampers,
//! drives and contacts stay in the passes around it. A joint that would
//! close a loop (two hands on one gun) is solved row by row, as is a tree
//! held to what does not move at more than one place.

use glam::Vec3;

use crate::joint::{Equality, Row};
use crate::solver::State;

/// The island's joints, as the solver holds them.
pub(crate) type Joints<'a> = [(&'a mut Row, (usize, usize))];

/// A small dense block (at most six by six), in f64: a tree's blocks are
/// summed and inverted along chains of parts whose masses differ a
/// thousandfold.
#[derive(Debug, Clone, Copy)]
struct Block {
    rows: usize,
    cols: usize,
    m: [[f64; 6]; 6],
}

impl Block {
    fn zero(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            m: [[0.0; 6]; 6],
        }
    }

    fn set(&mut self, r: usize, c: usize, x: f64) {
        if let Some(v) = self.m.get_mut(r).and_then(|row| row.get_mut(c)) {
            *v = x;
        }
    }

    fn transpose(&self) -> Self {
        let mut t = Self::zero(self.cols, self.rows);
        for (r, row) in self.m.iter().enumerate() {
            for (c, x) in row.iter().enumerate() {
                if let Some(v) = t.m.get_mut(c).and_then(|tr| tr.get_mut(r)) {
                    *v = *x;
                }
            }
        }
        t
    }

    /// Its product with `o` (entries past either's size are nought).
    fn mul(&self, o: &Self) -> Self {
        let mut p = Self::zero(self.rows, o.cols);
        for (prow, arow) in p.m.iter_mut().zip(self.m.iter()).take(self.rows) {
            for (a, orow) in arow.iter().zip(o.m.iter()).take(self.cols) {
                if *a != 0.0 {
                    for (x, b) in prow.iter_mut().zip(orow.iter()) {
                        *x += a * b;
                    }
                }
            }
        }
        p
    }

    fn sub(&mut self, o: &Self) {
        for (a, b) in self.m.iter_mut().zip(o.m.iter()) {
            for (x, y) in a.iter_mut().zip(b.iter()) {
                *x -= y;
            }
        }
    }

    fn apply(&self, x: &[f64; 6]) -> [f64; 6] {
        let mut y = [0.0; 6];
        for (y, row) in y.iter_mut().zip(self.m.iter()).take(self.rows) {
            *y = row.iter().zip(x.iter()).map(|(a, b)| a * b).sum();
        }
        y
    }

    /// Its transpose applied to `x`.
    fn apply_t(&self, x: &[f64; 6]) -> [f64; 6] {
        let mut y = [0.0; 6];
        for (row, xr) in self.m.iter().zip(x.iter()).take(self.rows) {
            if *xr != 0.0 {
                for (y, a) in y.iter_mut().zip(row.iter()) {
                    *y += a * xr;
                }
            }
        }
        y
    }

    /// Its inverse, by Gauss-Jordan with partial pivoting; none if it is
    /// singular (a pivot under `1e-12` of its largest entry).
    fn inverse(&self) -> Option<Self> {
        let n = self.rows;
        let scale = self.m.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
        if n != self.cols || scale == 0.0 || !scale.is_finite() {
            return None;
        }
        let (mut a, mut inv) = (self.m, [[0.0f64; 6]; 6]);
        for (i, row) in inv.iter_mut().enumerate().take(n) {
            if let Some(x) = row.get_mut(i) {
                *x = 1.0;
            }
        }
        for col in 0..n {
            let pick = |r: &[f64; 6]| r.get(col).copied().unwrap_or(0.0).abs();
            let pivot = (col..n).max_by(|x, y| {
                let (rx, ry) = (a.get(*x).map_or(0.0, pick), a.get(*y).map_or(0.0, pick));
                rx.total_cmp(&ry)
            })?;
            a.swap(col, pivot);
            inv.swap(col, pivot);
            let (prow, pinv) = (*a.get(col)?, *inv.get(col)?);
            let p = *prow.get(col)?;
            if p.abs() <= 1e-12 * scale {
                return None;
            }
            let (prow, pinv) = (prow.map(|x| x / p), pinv.map(|x| x / p));
            for (r, (arow, irow)) in a.iter_mut().zip(inv.iter_mut()).enumerate().take(n) {
                if r == col {
                    (*arow, *irow) = (prow, pinv);
                    continue;
                }
                let f = arow.get(col).copied().unwrap_or(0.0);
                if f != 0.0 {
                    for (x, y) in arow.iter_mut().zip(prow) {
                        *x -= f * y;
                    }
                    for (x, y) in irow.iter_mut().zip(pinv) {
                        *x -= f * y;
                    }
                }
            }
        }
        Some(Self {
            rows: n,
            cols: n,
            m: inv,
        })
    }
}

/// What a node of a tree stands for: a part (its state) or a joint (its
/// place among the island's joints).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Of {
    Part(usize),
    Joint(usize),
}

/// A node of a tree, and what its substep's factoring keeps: the inverse
/// of its block of the factored system, its block toward its parent over
/// that (Baraff's J), and a joint's rows.
#[derive(Debug, Clone)]
struct Node {
    of: Of,
    parent: Option<usize>,
    children: Vec<usize>,
    inverse: Block,
    up: Block,
    rows: Equality,
    /// A joint's rows' blocks on its first part (`first`, its state) and on
    /// its second.
    on_a: Block,
    on_b: Block,
    first: usize,
    x: [f64; 6],
}

impl Node {
    fn dim(&self) -> usize {
        match self.of {
            Of::Part(_) => 6,
            Of::Joint(_) => self.rows.n,
        }
    }
}

/// One tree: its nodes, children before parents (the root last).
#[derive(Debug, Clone, Default)]
struct Tree {
    nodes: Vec<Node>,
    /// The right-hand side being solved for (kept from solve to solve).
    rhs: Vec<[f64; 6]>,
}

/// The island's trees of parts and joints, and each state's place among
/// them (its tree, its node).
#[derive(Debug, Clone, Default)]
pub(crate) struct Forest {
    trees: Vec<Tree>,
    places: Vec<Option<(usize, usize)>>,
}

/// What a unit impulse along a direction at a contact point does, where a
/// tree takes it (`Forest::responses`): the inverse of its effective mass
/// there along it, each part's change of velocity and turn, and each
/// joint's change of impulses.
#[derive(Debug, Clone, Default)]
pub(crate) struct Response {
    pub k: f32,
    parts: Vec<(usize, Vec3, Vec3)>,
    joints: Vec<(usize, [f32; 6])>,
}

/// Each contact's points' responses (`Forest::responses`), its trees' joints
/// soft and rigid; none for a contact that meets no tree.
#[derive(Debug, Clone, Default)]
pub(crate) struct Responses {
    pub soft: Vec<Option<Vec<[Response; 3]>>>,
    pub rigid: Vec<Option<Vec<[Response; 3]>>>,
}

impl Responses {
    /// Contact `k`'s, its trees' joints soft or rigid.
    pub(crate) fn of(&self, k: usize, soft: bool) -> Option<&[[Response; 3]]> {
        let all = if soft { &self.soft } else { &self.rigid };
        all.get(k).and_then(|r| r.as_deref())
    }
}

/// The share of two parts' free response below which their tree's
/// response along a direction is the factoring's rounding, not motion:
/// the tree holds them rigidly along it (`Response::held`).
const RIGID: f32 = 1e-5;

impl Response {
    /// Whether the tree holds the two rigidly along it: no impulse there
    /// moves them against each other, so a contact takes none.
    pub(crate) fn held(&self) -> bool {
        self.k == 0.0
    }

    /// A pseudo impulse `lambda` along it, given to the pseudo-velocities.
    pub(crate) fn apply_pseudo(&self, lambda: f32, states: &mut [State]) {
        for (i, dv, dw) in &self.parts {
            if let Some(s) = states.get_mut(*i) {
                s.pv += *dv * lambda;
                s.pw += *dw * lambda;
            }
        }
    }

    /// An impulse `lambda` along it, given.
    pub(crate) fn apply(&self, lambda: f32, states: &mut [State], joints: &mut Joints) {
        for (i, dv, dw) in &self.parts {
            if let Some(s) = states.get_mut(*i) {
                s.v += *dv * lambda;
                s.w += *dw * lambda;
            }
        }
        for (k, change) in &self.joints {
            if let Some((row, _)) = joints.get_mut(*k) {
                row.add_lambda(change, lambda);
            }
        }
    }
}

/// A joint row's own inverse mass: how fast its parts move apart along it
/// per unit of its impulse, each free of the rest of its tree.
fn own_inverse_mass(jac: &crate::joint::Jacobian, (a, b): (usize, usize), states: &[State]) -> f32 {
    [(a, jac.a), (b, jac.b)]
        .into_iter()
        .filter_map(|(s, [lin, ang])| states.get(s).map(|st| (st, lin, ang)))
        .map(|(st, lin, ang)| {
            lin.length_squared() * crate::solver::along(st.inv_mass, lin.normalize_or_zero())
                + ang.dot(st.inv_i * ang)
        })
        .sum()
}

/// A part's velocity (or pseudo-velocity) as a six-vector, its linear
/// first.
fn six(v: Vec3, w: Vec3) -> [f64; 6] {
    [v.x, v.y, v.z, w.x, w.y, w.z].map(f64::from)
}

/// A row's two axes `j` along the speeds `v`.
fn dot([lin, ang]: [Vec3; 2], v: &[f64; 6]) -> f64 {
    six(lin, ang).iter().zip(v).map(|(a, b)| a * b).sum()
}

/// A joint's rows' block on one of its parts (`first`: its first part).
fn jacobian(rows: &Equality, first: bool) -> Block {
    let mut j = Block::zero(rows.n, 6);
    for (r, row) in rows.rows.iter().enumerate().take(rows.n) {
        let [lin, ang] = if first { row.a } else { row.b };
        for (c, x) in [lin.x, lin.y, lin.z, ang.x, ang.y, ang.z]
            .into_iter()
            .enumerate()
        {
            j.set(r, c, f64::from(x));
        }
    }
    j
}

/// A part's mass block: its mass and its inertia (the world's axes);
/// none for a part with a locked axis (its mass there has no inverse:
/// its tree is solved row by row).
fn mass(s: &State) -> Option<Block> {
    let (det, m) = (s.inv_i.determinant(), 1.0 / s.inv_mass.x);
    let m3 = s.inv_mass;
    let free = m3.x > 0.0 && m3.x == m3.y && m3.y == m3.z;
    if !(free && m.is_finite() && det.is_finite() && det > 0.0) {
        return None;
    }
    let i = s.inv_i.inverse();
    let mut b = Block::zero(6, 6);
    for k in 0..3 {
        b.set(k, k, f64::from(m));
    }
    for (c, col) in [i.x_axis, i.y_axis, i.z_axis].into_iter().enumerate() {
        for (r, x) in [col.x, col.y, col.z].into_iter().enumerate() {
            b.set(3 + r, 3 + c, f64::from(x));
        }
    }
    Some(b)
}

impl Forest {
    /// The trees of `joints` among `states` (`moves`: whether a state is
    /// a part the joints push): each joint that holds its points (all but
    /// a drive) joins its parts' tree unless it would close a loop, or hold
    /// a tree to what does not move a second time. Those joints are marked
    /// (`Row::tree`); the rest are solved row by row.
    pub(crate) fn new(joints: &mut Joints, moves: &impl Fn(usize) -> bool, n: usize) -> Self {
        let mut parent: Vec<usize> = (0..n).collect();
        let mut held_down = vec![false; n];
        let mut taken = Vec::new();
        for (k, (row, _)) in joints.iter_mut().enumerate() {
            row.tree = false;
            if !row.treeable() {
                continue;
            }
            let (a, b) = (row.a, row.b);
            match (moves(a), moves(b)) {
                (true, true) => {
                    let (ra, rb) = (
                        crate::island::root(&mut parent, a),
                        crate::island::root(&mut parent, b),
                    );
                    if ra == rb
                        || (held_down.get(ra) == Some(&true) && held_down.get(rb) == Some(&true))
                    {
                        continue;
                    }
                    let down = held_down.get(ra) == Some(&true) || held_down.get(rb) == Some(&true);
                    crate::island::join(&mut parent, a, b);
                    let r = crate::island::root(&mut parent, a);
                    if let Some(h) = held_down.get_mut(r) {
                        *h = down;
                    }
                }
                (true, false) | (false, true) => {
                    let part = if moves(a) { a } else { b };
                    let r = crate::island::root(&mut parent, part);
                    if held_down.get(r) == Some(&true) {
                        continue;
                    }
                    if let Some(h) = held_down.get_mut(r) {
                        *h = true;
                    }
                }
                (false, false) => continue,
            }
            taken.push(k);
        }
        // Each tree: its joints, and the parts they join; rooted at the
        // joint holding it to what does not move, if any, else at a part.
        let mut roots: Vec<usize> = Vec::new();
        let mut trees: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        for k in &taken {
            let Some((row, _)) = joints.get(*k) else {
                continue;
            };
            let part = if moves(row.a) { row.a } else { row.b };
            let r = crate::island::root(&mut parent, part);
            let t = match roots.iter().position(|x| *x == r) {
                Some(t) => t,
                None => {
                    roots.push(r);
                    trees.push((Vec::new(), Vec::new()));
                    trees.len() - 1
                }
            };
            if let Some((js, parts)) = trees.get_mut(t) {
                js.push(*k);
                for p in [row.a, row.b] {
                    if moves(p) && !parts.contains(&p) {
                        parts.push(p);
                    }
                }
            }
        }
        let mut forest = Self {
            trees: Vec::new(),
            places: vec![None; n],
        };
        for (js, parts) in trees {
            if let Some(tree) = Tree::new(joints, (&js, &parts), moves) {
                tree.claim(joints, true);
                forest.trees.push(tree);
            }
        }
        forest.place();
        forest
    }

    /// Each state's place among the trees, found again.
    fn place(&mut self) {
        self.places.fill(None);
        for (t, tree) in self.trees.iter().enumerate() {
            for (i, node) in tree.nodes.iter().enumerate() {
                if let Of::Part(s) = node.of
                    && let Some(p) = self.places.get_mut(s)
                {
                    *p = Some((t, i));
                }
            }
        }
    }

    /// Each contact's points' responses along its normal and its two
    /// tangents, where it meets a tree (`Response`; none where it does
    /// not): the tree's joints as soft as its soft pass solves them
    /// (`Tree::factor`), for the soft pass; and rigid, as the relax and the
    /// push out carry them. The trees are left factored rigid.
    pub(crate) fn responses(
        &mut self,
        constraints: &[(&mut crate::solver::Constraint, (usize, usize))],
        (states, joints): (&[State], &mut Joints),
        moves: &impl Fn(usize) -> bool,
    ) -> Responses {
        for tree in &mut self.trees {
            if !tree.factor(joints, states, true) {
                tree.factor(joints, states, false);
            }
        }
        let soft = self.responses_now(constraints, states, moves);
        for tree in &mut self.trees {
            tree.factor(joints, states, false);
        }
        let rigid = self.responses_now(constraints, states, moves);
        Responses { soft, rigid }
    }

    /// Each contact's points' responses, the trees as they are factored.
    fn responses_now(
        &mut self,
        constraints: &[(&mut crate::solver::Constraint, (usize, usize))],
        states: &[State],
        moves: &impl Fn(usize) -> bool,
    ) -> Vec<Option<Vec<[Response; 3]>>> {
        constraints
            .iter()
            .map(|(c, _)| {
                let (pa, pb) = (
                    self.places.get(c.a).copied().flatten(),
                    self.places.get(c.b).copied().flatten(),
                );
                if pa.is_none() && pb.is_none() {
                    return None;
                }
                let (t1, t2) = c.tangents;
                let points = c
                    .points
                    .iter()
                    .map(|p| {
                        [c.normal, t1, t2].map(|d| {
                            let pushes = [
                                (c.a, -d, -p.ra.cross(d), p.ra),
                                (c.b, d, p.rb.cross(d), p.rb),
                            ];
                            self.response(&pushes, states, moves)
                        })
                    })
                    .collect();
                Some(points)
            })
            .collect()
    }

    /// The response to unit impulses `pushes` (each: its state, its
    /// linear and angular impulse, and the arm it is measured at along the
    /// first).
    fn response(
        &mut self,
        pushes: &[(usize, Vec3, Vec3, Vec3); 2],
        states: &[State],
        moves: &impl Fn(usize) -> bool,
    ) -> Response {
        let mut r = Response::default();
        let mut solved: Vec<usize> = Vec::new();
        for &(s, lin, ang, _) in pushes {
            match self.places.get(s).copied().flatten() {
                Some((t, _)) if !solved.contains(&t) => {
                    solved.push(t);
                    let Some(tree) = self.trees.get_mut(t) else {
                        continue;
                    };
                    let mut rhs = vec![[0.0f64; 6]; tree.nodes.len()];
                    for &(s2, l2, a2, _) in pushes {
                        if let Some(Some((t2, i2))) = self.places.get(s2).copied()
                            && t2 == t
                            && let Some(x) = rhs.get_mut(i2)
                        {
                            for (x, y) in x.iter_mut().zip(six(l2, a2)) {
                                *x += y;
                            }
                        }
                    }
                    tree.system(&rhs);
                    for n in &tree.nodes {
                        let f = |i: usize| n.x.get(i).copied().unwrap_or(0.0) as f32;
                        match n.of {
                            Of::Part(p) => r.parts.push((
                                p,
                                Vec3::new(f(0), f(1), f(2)),
                                Vec3::new(f(3), f(4), f(5)),
                            )),
                            Of::Joint(k) => r.joints.push((k, [0, 1, 2, 3, 4, 5].map(|i| -f(i)))),
                        }
                    }
                }
                Some(_) => {}
                None if moves(s) => {
                    if let Some(st) = states.get(s) {
                        r.parts.push((s, lin * st.inv_mass, st.inv_i * ang));
                    }
                }
                None => {}
            }
        }
        // Its effective mass's inverse: how fast the two close along it
        // per unit of impulse.
        let speed = |s: usize, arm: Vec3| {
            r.parts
                .iter()
                .filter(|(p, _, _)| *p == s)
                .map(|(_, dv, dw)| *dv + dw.cross(arm))
                .fold(Vec3::ZERO, |a, b| a + b)
        };
        let [(a, da, _, ra), (b, db, _, rb)] = *pushes;
        let k = speed(b, rb).dot(db) + speed(a, ra).dot(da);
        // Two parts the tree holds rigidly together (fixed joints between
        // them, or each fixed to what does not move) cannot close or part
        // along it: their response is rounding noise, a share of the two
        // parts' free response far below the factoring's precision. Read
        // as a mass, 1/k was billions of kg, and the contact flung the pair
        // at km/s. Held: the contact takes no impulse (`Response::held`);
        // the joints keep the two apart.
        let free = pushes
            .iter()
            .filter(|(s, ..)| self.places.get(*s).is_some_and(|p| p.is_some()) || moves(*s))
            .filter_map(|(s, lin, ang, _)| states.get(*s).map(|st| (lin, ang, st)))
            .map(|(lin, ang, st)| {
                lin.length_squared() * crate::solver::along(st.inv_mass, lin.normalize_or_zero())
                    + ang.dot(st.inv_i * *ang)
            })
            .sum::<f32>();
        if k <= RIGID * free {
            // (An empty response, `k` nought, is the held marker.)
            return Response::default();
        }
        r.k = k;
        r
    }

    /// Each tree factored as its parts stand now; a tree that will not
    /// factor (its rows not independent) is given back to the row-by-row
    /// passes for the rest of the step.
    pub(crate) fn factor(&mut self, joints: &mut Joints, states: &[State]) {
        self.trees.retain_mut(|tree| {
            let ok = tree.factor(joints, states, false);
            if !ok {
                tree.claim(joints, false);
            }
            ok
        });
        self.place();
    }

    /// Each tree's rows solved at once (`bias`: the biased pass, softly,
    /// what has come apart sprung back; else rigid), each joint's impulses
    /// kept within what it holds.
    pub(crate) fn solve(
        &mut self,
        joints: &mut Joints,
        states: &mut [State],
        (h, bias): (f32, bool),
    ) {
        for tree in &mut self.trees {
            tree.solve(joints, states, (h, bias));
        }
    }

    /// Each tree's parts' pseudo-velocities carried together at its joints
    /// (`Row::carry`): the most a joint's carry changed how fast its parts
    /// move apart there (m over the substep `h`).
    pub(crate) fn carry(&mut self, joints: &mut Joints, states: &mut [State], h: f32) -> f32 {
        self.trees
            .iter_mut()
            .map(|t| t.carry(joints, states, h))
            .fold(0.0, f32::max)
    }
}

impl Tree {
    /// Whether its joints' rows are solved with it (`Row::tree`), noted.
    fn claim(&self, joints: &mut Joints, with: bool) {
        for n in &self.nodes {
            if let Of::Joint(k) = n.of
                && let Some((row, _)) = joints.get_mut(k)
            {
                row.tree = with;
            }
        }
    }

    /// The tree of joints `js` and parts `parts`, its nodes ordered
    /// children first. None if it is empty.
    fn new(
        joints: &Joints,
        (js, parts): (&[usize], &[usize]),
        moves: &impl Fn(usize) -> bool,
    ) -> Option<Self> {
        let mut nodes: Vec<Node> = Vec::new();
        let node = |of| Node {
            of,
            parent: None,
            children: Vec::new(),
            inverse: Block::zero(0, 0),
            up: Block::zero(0, 0),
            rows: Equality::default(),
            on_a: Block::zero(0, 0),
            on_b: Block::zero(0, 0),
            first: usize::MAX,
            x: [0.0; 6],
        };
        nodes.extend(parts.iter().map(|p| node(Of::Part(*p))));
        nodes.extend(js.iter().map(|k| node(Of::Joint(*k))));
        let place = |of: Of, nodes: &[Node]| nodes.iter().position(|n| n.of == of);
        // Each node's neighbours: a joint's moving parts.
        let mut edges: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut root = None;
        for k in js {
            let (row, _) = joints.get(*k)?;
            let jn = place(Of::Joint(*k), &nodes)?;
            let ends: Vec<usize> = [row.a, row.b].into_iter().filter(|p| moves(*p)).collect();
            if ends.len() == 1 {
                root = Some(jn);
            }
            for p in ends {
                let pn = place(Of::Part(p), &nodes)?;
                edges.get_mut(jn)?.push(pn);
                edges.get_mut(pn)?.push(jn);
            }
        }
        let root = root.or(if nodes.is_empty() { None } else { Some(0) })?;
        // Breadth first from the root; the order reversed puts children
        // before their parents.
        let mut seen = vec![false; nodes.len()];
        let mut order = vec![root];
        *seen.get_mut(root)? = true;
        let mut at = 0;
        while let Some(&n) = order.get(at) {
            at += 1;
            for &m in edges.get(n)?.clone().iter() {
                if !seen.get(m).copied().unwrap_or(true) {
                    *seen.get_mut(m)? = true;
                    nodes.get_mut(m)?.parent = Some(n);
                    nodes.get_mut(n)?.children.push(m);
                    order.push(m);
                }
            }
        }
        order.reverse();
        // Renumbered in that order.
        let mut new_place = vec![0; nodes.len()];
        for (i, n) in order.iter().enumerate() {
            *new_place.get_mut(*n)? = i;
        }
        let mut sorted = Vec::with_capacity(order.len());
        for n in &order {
            let mut x = nodes.get(*n)?.clone();
            x.parent = x.parent.and_then(|p| new_place.get(p).copied());
            x.children = x
                .children
                .iter()
                .filter_map(|c| new_place.get(*c).copied())
                .collect();
            sorted.push(x);
        }
        let rhs = vec![[0.0; 6]; sorted.len()];
        Some(Self { nodes: sorted, rhs })
    }

    /// The block between node `i` and its parent `p` of the full system
    /// (a joint's rows on a part, or their transpose).
    fn coupling(&self, i: usize, p: usize, joints: &Joints) -> Option<Block> {
        let (ni, np) = (self.nodes.get(i)?, self.nodes.get(p)?);
        let _ = joints;
        let rows_on = |joint: &Node, part: usize| -> Option<Block> {
            Some(if joint.first == part {
                joint.on_a
            } else {
                joint.on_b
            })
        };
        match (ni.of, np.of) {
            (Of::Joint(_), Of::Part(part)) => rows_on(ni, part),
            (Of::Part(part), Of::Joint(_)) => Some(rows_on(np, part)?.transpose()),
            _ => None,
        }
    }

    /// Factored as its parts stand now; `soft`: each joint's rows as soft
    /// as its soft pass solves them (`Row::soft`), else rigid.
    ///
    /// A soft row (Box2D v3's soft step, `solver::Soft`) answers a change
    /// of speed with the impulse a rigid one would, times its mass scale,
    /// less its impulse scale times what it holds: as a compliance on its
    /// diagonal, its own inverse mass times the impulse scale over the mass
    /// scale. Taken by a rigid tree, a contact near a hinge's plane, which
    /// the hinge all but stops, met a mass a hundred thousand times the
    /// part's, pushed with impulses to match, and those warm started at a
    /// point the next step a little off it flung the part at kilometres a
    /// second; the soft joint itself never holds that hard.
    fn factor(&mut self, joints: &mut Joints, states: &[State], soft: bool) -> bool {
        for n in &mut self.nodes {
            if let Of::Joint(k) = n.of {
                let Some((row, _)) = joints.get_mut(k) else {
                    return false;
                };
                let Some(rows) = row.equality(states) else {
                    return false;
                };
                n.rows = rows;
            }
        }
        for n in &mut self.nodes {
            if let Of::Joint(k) = n.of {
                let Some((row, _)) = joints.get(k) else {
                    return false;
                };
                (n.on_a, n.on_b, n.first) =
                    (jacobian(&n.rows, true), jacobian(&n.rows, false), row.a);
            }
        }
        for i in 0..self.nodes.len() {
            let Some(node) = self.nodes.get(i) else {
                return false;
            };
            let mut d = match node.of {
                Of::Part(s) => match states.get(s).and_then(mass) {
                    Some(m) => m,
                    None => return false,
                },
                Of::Joint(k) => {
                    let mut d = Block::zero(node.dim(), node.dim());
                    if soft && let Some((row, _)) = joints.get(k) {
                        let (_, mass_scale, impulse_scale) = row.soft.terms();
                        for (r, jac) in node.rows.rows.iter().enumerate().take(node.rows.n) {
                            let k = own_inverse_mass(jac, (row.a, row.b), states);
                            if mass_scale > 0.0 {
                                d.set(r, r, -f64::from(k * impulse_scale / mass_scale));
                            }
                        }
                    }
                    d
                }
            };
            for k in 0..node.children.len() {
                let Some(c) = self.nodes.get(i).and_then(|n| n.children.get(k)).copied() else {
                    return false;
                };
                let (Some(h), Some(child)) = (self.coupling(c, i, joints), self.nodes.get(c))
                else {
                    return false;
                };
                d.sub(&h.transpose().mul(&child.up));
            }
            let Some(inverse) = d.inverse() else {
                return false;
            };
            let up = match node.parent {
                Some(p) => match self.coupling(i, p, joints) {
                    Some(h) => inverse.mul(&h),
                    None => return false,
                },
                None => Block::zero(0, 0),
            };
            if let Some(n) = self.nodes.get_mut(i) {
                (n.inverse, n.up) = (inverse, up);
            }
        }
        true
    }

    /// The factored system solved for `rhs` on each node (a part's: an
    /// impulse on it; a joint's: the speed its rows are to change by): a
    /// part's change of velocity, and the negative of a joint's impulses
    /// (Lagrange's multipliers).
    fn system(&mut self, rhs: &[[f64; 6]]) {
        for i in 0..self.nodes.len() {
            let Some(n) = self.nodes.get(i) else { return };
            let mut x = rhs.get(i).copied().unwrap_or([0.0; 6]);
            for &c in &n.children {
                if let Some(child) = self.nodes.get(c) {
                    let y = child.up.apply_t(&child.x);
                    for (a, b) in x.iter_mut().zip(y) {
                        *a -= b;
                    }
                }
            }
            if let Some(n) = self.nodes.get_mut(i) {
                n.x = x;
            }
        }
        for i in (0..self.nodes.len()).rev() {
            let Some(n) = self.nodes.get(i) else { return };
            let mut x = n.inverse.apply(&n.x);
            if let Some(p) = n.parent.and_then(|p| self.nodes.get(p)) {
                let y = n.up.apply(&p.x);
                for (a, b) in x.iter_mut().zip(y) {
                    *a -= b;
                }
            }
            if let Some(n) = self.nodes.get_mut(i) {
                n.x = x;
            }
        }
    }

    fn solve(&mut self, joints: &mut Joints, states: &mut [State], (h, bias): (f32, bool)) {
        let speeds = |rows: &Equality, k: usize, states: &[State]| -> [f64; 6] {
            let Some((row, _)) = joints.get(k) else {
                return [0.0; 6];
            };
            let (Some(sa), Some(sb)) = (states.get(row.a), states.get(row.b)) else {
                return [0.0; 6];
            };
            let (bias_rate, _, _) = if bias {
                row.soft.terms()
            } else {
                (0.0, 1.0, 0.0)
            };
            let (va, vb) = (six(sa.v, sa.w), six(sb.v, sb.w));
            let mut r = [0.0; 6];
            for (k, (row, r)) in rows.rows.iter().zip(r.iter_mut()).enumerate().take(rows.n) {
                let off = f64::from(rows.off.get(k).copied().unwrap_or(0.0));
                *r = -(dot(row.a, &va) + dot(row.b, &vb) + f64::from(bias_rate) * off);
            }
            r
        };
        let mut rhs = std::mem::take(&mut self.rhs);
        for (r, n) in rhs.iter_mut().zip(&self.nodes) {
            *r = match n.of {
                Of::Joint(k) => speeds(&n.rows, k, states),
                Of::Part(_) => [0.0; 6],
            };
        }
        self.system(&rhs);
        self.rhs = rhs;
        for n in &self.nodes {
            let Of::Joint(k) = n.of else { continue };
            let Some((row, _)) = joints.get_mut(k) else {
                continue;
            };
            let (_, mass_scale, impulse_scale) = if bias {
                row.soft.terms()
            } else {
                (0.0, 1.0, 0.0)
            };
            // (Its softness lets go of its own impulses, not of what it
            // bears for the contacts, `Row::borne`.)
            let (held, borne) = (row.lambda(), row.borne);
            let mut new = [0.0f32; 6];
            for (i, nw) in new.iter_mut().enumerate().take(n.rows.n) {
                let rigid = -n.x.get(i).copied().unwrap_or(0.0) as f32;
                let was = held.get(i).copied().unwrap_or(0.0);
                let own = was - borne.get(i).copied().unwrap_or(0.0);
                *nw = was + mass_scale * rigid - impulse_scale * own;
            }
            let new = row.capped(new, states, h);
            let mut change = [0.0f32; 6];
            for ((c, a), b) in change.iter_mut().zip(new).zip(held) {
                *c = a - b;
            }
            row.set_lambda(new);
            apply(&n.rows, (row.a, row.b), &change, states, false);
        }
    }

    fn carry(&mut self, joints: &mut Joints, states: &mut [State], h: f32) -> f32 {
        let mut rhs = std::mem::take(&mut self.rhs);
        for (r, n) in rhs.iter_mut().zip(&self.nodes) {
            *r = (|| {
                let Of::Joint(k) = n.of else { return [0.0; 6] };
                let Some((row, _)) = joints.get(k) else {
                    return [0.0; 6];
                };
                let (Some(sa), Some(sb)) = (states.get(row.a), states.get(row.b)) else {
                    return [0.0; 6];
                };
                let (va, vb) = (six(sa.pv, sa.pw), six(sb.pv, sb.pw));
                let mut r = [0.0; 6];
                for (row, r) in n.rows.rows.iter().zip(r.iter_mut()).take(n.rows.n) {
                    *r = -(dot(row.a, &va) + dot(row.b, &vb));
                }
                r
            })();
        }
        let most = rhs
            .iter()
            .flat_map(|w| w.iter())
            .fold(0.0f64, |a, b| a.max(b.abs())) as f32
            * h;
        self.system(&rhs);
        self.rhs = rhs;
        for n in &self.nodes {
            let Of::Joint(k) = n.of else { continue };
            let Some((row, _)) = joints.get(k) else {
                continue;
            };
            let change = n.x.map(|x| -x as f32);
            apply(&n.rows, (row.a, row.b), &change, states, true);
        }
        most
    }
}

/// A joint's impulse `change` along its rows on its parts `a` and `b`,
/// to their velocities (or, `pseudo`, their pseudo-velocities).
fn apply(
    rows: &Equality,
    (a, b): (usize, usize),
    change: &[f32],
    states: &mut [State],
    pseudo: bool,
) {
    for (part, first) in [(a, true), (b, false)] {
        let Some(s) = states.get_mut(part) else {
            continue;
        };
        let (mut lin, mut ang) = (Vec3::ZERO, Vec3::ZERO);
        for (row, c) in rows.rows.iter().zip(change).take(rows.n) {
            let [l, w] = if first { row.a } else { row.b };
            lin += l * *c;
            ang += w * *c;
        }
        let (dv, dw) = (lin * s.inv_mass, s.inv_i * ang);
        if pseudo {
            (s.pv, s.pw) = (s.pv + dv, s.pw + dw);
        } else {
            (s.v, s.w) = (s.v + dv, s.w + dw);
        }
    }
}
