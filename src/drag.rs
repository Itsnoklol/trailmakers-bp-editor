#[path = "packing.rs"]
mod packing;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const DIR: [P; 6] = [
    [0, 0, 1],
    [0, 0, -1],
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
];
const DET: &str = "Detachable Block";
fn neg(p: P) -> P {
    p.map(|x| -x)
}
fn rotations() -> impl Iterator<Item = P> {
    (0..64).map(|i| [i / 16, i / 4 % 4, i % 4])
}
pub(super) fn cells((a, b): (P, P)) -> impl Iterator<Item = P> {
    (a[0]..=b[0])
        .flat_map(move |x| (a[1]..=b[1]).flat_map(move |y| (a[2]..=b[2]).map(move |z| [x, y, z])))
}
fn port(d: P) -> u8 {
    1 << DIR.iter().position(|&x| x == d).unwrap()
}
type Tree = BTreeMap<P, u8>;
struct Route {
    tree: Tree,
    covered: usize,
    base: usize,
    start: P,
    axis: P,
}
#[derive(Clone)]
struct Piece {
    kind: String,
    p: P,
    r: P,
}
fn route(
    occupied: &HashSet<P>,
    targets: &BTreeSet<P>,
    base: usize,
    start: P,
    axis: P,
    order: [P; 6],
    budget: usize,
) -> Route {
    let mid = add(start, axis);
    let tip = add(mid, axis);
    let low: P =
        std::array::from_fn(|i| targets.iter().map(|p| p[i]).min().unwrap().min(tip[i]) - 3);
    let high: P =
        std::array::from_fn(|i| targets.iter().map(|p| p[i]).max().unwrap().max(tip[i]) + 3);
    let mut left = targets.clone();
    left.remove(&start);
    left.remove(&mid);
    let mut prev = HashMap::from([(tip, mid)]);
    let mut tree = Tree::new();
    if order[0] == axis || order[0] == neg(axis) {
        // Grow the connected frame from the nearest uncovered patch. Reuse earlier
        // distance labels, relaxing only cells reached sooner by each new branch.
        let mut dist = HashMap::from([(tip, 0usize)]);
        let mut queue = std::collections::BinaryHeap::new();
        let mut seq = 0i32;
        queue.push(std::cmp::Reverse((0usize, 0, tip)));
        let mut visits = 0;
        while let Some(std::cmp::Reverse((cost, _, p))) = queue.pop() {
            visits += 1;
            if visits > budget * 3 {
                break;
            }
            if cost != dist[&p] {
                continue;
            }
            if left.remove(&p) {
                let mut x = p;
                while x != mid {
                    let y = prev[&x];
                    let joined = tree.contains_key(&y);
                    *tree.entry(x).or_default() |= port(sub(y, x));
                    dist.insert(x, 0);
                    if x != p {
                        seq += 1;
                        queue.push(std::cmp::Reverse((0, seq, x)));
                    }
                    if y != mid {
                        *tree.entry(y).or_default() |= port(sub(x, y));
                    }
                    if joined {
                        break;
                    }
                    x = y;
                }
                if left.is_empty() {
                    break;
                }
            }
            let cost = dist[&p] + 1;
            let straight = sub(p, prev[&p]);
            for d in order {
                let x = add(p, d);
                if (0..3).any(|i| x[i] < low[i] || x[i] > high[i])
                    || x == mid
                    || x == start
                    || occupied.contains(&x)
                {
                    continue;
                }
                if dist.get(&x).is_some_and(|&old| old <= cost) {
                    continue;
                }
                prev.insert(x, p);
                dist.insert(x, cost);
                seq += 1;
                let priority = if left.contains(&x) {
                    if d == straight { -10000000 - seq } else { -seq }
                } else {
                    seq
                };
                queue.push(std::cmp::Reverse((cost, priority, x)));
            }
        }
    } else {
        let mut q = VecDeque::from([tip]);
        // Prefer contiguous patches of exposed faces over extra support tubing.
        while let Some(p) = q.pop_front() {
            if left.remove(&p) {
                let mut x = p;
                while x != mid {
                    let y = prev[&x];
                    let joined = tree.contains_key(&y);
                    *tree.entry(x).or_default() |= port(sub(y, x));
                    if y != mid {
                        *tree.entry(y).or_default() |= port(sub(x, y));
                    }
                    if joined {
                        break;
                    }
                    x = y;
                }
                if left.is_empty() {
                    break;
                }
            }
            if prev.len() >= budget {
                continue;
            }
            for d in order {
                let x = add(p, d);
                if (0..3).any(|i| x[i] < low[i] || x[i] > high[i]) {
                    continue;
                }
                if x == mid || x == start || occupied.contains(&x) || prev.contains_key(&x) {
                    continue;
                }
                prev.insert(x, p);
                if left.contains(&x) {
                    q.push_front(x)
                } else {
                    q.push_back(x)
                }
            }
        }
    }
    Route {
        tree,
        covered: targets.len() - left.len(),
        base,
        start,
        axis,
    }
}
// Reconnect the same occupied cells with long straight runs instead of a
// separate branch for every cell on a wide face.
fn straighten(path: &Route, order: [P; 6]) -> Route {
    let mid = add(path.start, path.axis);
    let tip = add(mid, path.axis);
    let mut tree = Tree::new();
    let mut stack = vec![(mid, tip, path.axis)];
    while let Some((parent, p, dir)) = stack.pop() {
        if tree.contains_key(&p) || !path.tree.contains_key(&p) {
            continue;
        }
        tree.insert(p, port(neg(dir)));
        if parent != mid {
            *tree.get_mut(&parent).unwrap() |= port(dir)
        }
        let mut choices = vec![];
        for d in order {
            let mut x = add(p, d);
            let mut len = 0;
            while len < 8 && path.tree.contains_key(&x) && !tree.contains_key(&x) {
                len += 1;
                x = add(x, d)
            }
            if len > 0 {
                choices.push(((d == dir, len), d));
            }
        }
        choices.sort_by_key(|x| x.0);
        for (_, d) in choices {
            stack.push((p, add(p, d), d))
        }
    }
    Route { tree, ..*path }
}

fn pieces(route: &Route, kit: &HashMap<u8, (String, P)>) -> Result<Vec<Piece>> {
    let mut out = vec![Piece {
        kind: DET.into(),
        p: route.start,
        r: rotations()
            .find(|&r| apply(mat(r), DIR[0]) == route.axis)
            .unwrap(),
    }];
    let mut used = HashSet::new();
    for (&p, &mask) in &route.tree {
        if used.contains(&p) {
            continue;
        }
        // Merge straight interiors. Keep branch and end ports exact to avoid accidental welds.
        if let Some(&dir) = DIR
            .iter()
            .step_by(2)
            .find(|&&d| mask == (port(d) | port(neg(d))))
        {
            let mut len = 1;
            let mut next = add(p, dir);
            while len < 8 && route.tree.get(&next) == Some(&mask) {
                len += 1;
                next = add(next, dir)
            }
            let size = if len >= 8 {
                8
            } else if len == 6 {
                3
            } else if len >= 4 {
                4
            } else if len >= 3 {
                3
            } else {
                1
            };
            let r = rotations()
                .find(|&r| apply(mat(r), [0, 1, 0]) == dir)
                .unwrap();
            let mut x = p;
            for _ in 0..size {
                used.insert(x);
                x = add(x, dir)
            }
            out.push(Piece {
                kind: format!("Tube 1x{size}"),
                p: add(p, dir.map(|v| v * size / 2)),
                r,
            });
        } else {
            let (kind, r) = kit
                .get(&mask)
                .context("No exact connector for this junction")?;
            out.push(Piece {
                kind: kind.clone(),
                p,
                r: *r,
            });
        }
    }
    Ok(out)
}

impl Graph {
    // Drag is sampled before deployment. Project the requested direction
    // back onto the moving segment's local grid, including both input signs.
    fn deployed_faces(
        &self,
        c: &Catalog,
        axis: P,
        solid: &HashSet<P>,
    ) -> Result<(BTreeSet<P>, usize, usize)> {
        let (groups, _) = self.weld_groups(c);
        let mut sweep: HashMap<usize, HashSet<P>> = HashMap::new();
        let mut motors = HashSet::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if i == n.root || groups[i] == groups[n.root] {
                continue;
            }
            let motor = &self.nodes[n.root];
            let k = &c.map[&motor.g];
            let settings = motor.msg.sub(6)?.sub(6)?;
            let angle = match k.name.trim() {
                "Rotating Servo" | "Mechanical Joint" | "Steering Hinge" | "Large Hinge"
                | "Racing Hinge" | "Small Servo Joint" => settings.float(2).unwrap_or(0.).abs(),
                "Aiming Servo" => settings
                    .float(2)
                    .unwrap_or(0.)
                    .abs()
                    .max(settings.float(3).unwrap_or(0.).abs()),
                "Spinning Servo" => 360.,
                _ => continue,
            };
            if !angle.is_finite() || angle <= 0. {
                continue;
            }
            let [x, y, z] = apply(mat(motor.r), [0, 1, 0]);
            let [a, b, d] = axis;
            let side = [y * d - z * b, z * a - x * d, x * b - y * a];
            if side == [0; 3] {
                continue;
            }
            motors.insert(n.root);
            let dirs = sweep.entry(groups[i]).or_default();
            dirs.extend([side, neg(side)]);
            if angle > 90. {
                dirs.insert(neg(axis));
            }
        }
        let mut out = BTreeSet::new();
        for i in self.roots() {
            let Some(dirs) = sweep.get(&groups[i]) else {
                continue;
            };
            let n = &self.nodes[i];
            let k = &c.map[&n.g];
            if matches!(k.category, 8..=15 | 21 | 22)
                || k.name.starts_with("Flat Connector")
                || k.name == DET
            {
                continue;
            }
            let (lo, hi) = n.bounds(c);
            for p in cells((lo, hi)) {
                for &dir in dirs {
                    let q = add(p, dir);
                    if (0..3).any(|j| q[j] < lo[j] || q[j] > hi[j]) && !solid.contains(&q) {
                        out.insert(q);
                    }
                }
            }
        }
        Ok((out, motors.len(), sweep.len()))
    }
    pub fn drag(&mut self, c: &Catalog, v: &V) -> Result<V> {
        let kinds: HashMap<_, _> = c.map.values().map(|k| (k.name.as_str(), k)).collect();
        let mut kit = HashMap::new();
        for name in [
            "Corner Wedge 1x1x1",
            "Tube Elbow",
            "Tube Tee",
            "Tube Double Elbow",
            "Tube Cross",
            "Tube Double Tee",
            "Tube Tee Cross",
            "Tube Double Cross",
        ] {
            let k = kinds.get(name).context("Missing tube catalog")?;
            for r in rotations() {
                let mask = k.knobs[0]
                    .iter()
                    .fold(0, |mask, a| mask | port(apply(mat(r), [a[3], a[4], a[5]])));
                kit.entry(mask).or_insert((name.to_string(), r));
            }
        }
        let count = self.nodes.len();
        let roots: Vec<_> = self.roots().collect();
        let mut occupied = HashSet::new();
        let mut solid = HashSet::new();
        let mut faces = HashSet::new();
        let mut seats = vec![];
        let mut complex = 0;
        let mut detached = HashSet::new();
        let mut moving = 0;
        let mut conflicts = 0;
        let action = v["action"].as_i64().unwrap_or(66) as i32;
        ensure!(
            matches!(action, 20 | 65 | 66 | 22..=59),
            "Choose a release control"
        );
        let mut neighbors = vec![vec![]; count];
        for &(a, b) in &self.edges {
            neighbors[a].push(b);
            neighbors[b].push(a);
        }
        for &i in &roots {
            let n = &self.nodes[i];
            let k = c
                .map
                .get(&n.g)
                .context("Unknown block dimensions. Cannot check clearance.")?;
            if k.behaviour.as_deref() == Some("InputSeat") {
                seats.push(i);
            }
            if k.name == DET {
                detached.insert(i);
            }
            if k.knobs.len() > 1 {
                moving += 1
            }
            complex += k.complexity;
            let s = n.msg.sub(6)?;
            if s.int(15) == action || s.int(14) == action {
                conflicts += 1
            }
            let skip =
                matches!(k.category, 8..=15 | 21 | 22) || k.name.starts_with("Flat Connector");
            let pass = skip || k.name.trim().ends_with("Tailfin");
            for p in cells(n.bounds(c)) {
                occupied.insert(p);
                if !pass {
                    solid.insert(p);
                }
            }
            ensure!(occupied.len() < 250000, "Build too large for drag scan");
        }
        let axis = match v["direction"].as_u64().unwrap_or(6) {
            6 => seats
                .first()
                .map_or(DIR[0], |&i| apply(mat(self.nodes[i].r), DIR[0])),
            i => *DIR.get(i as usize).context("Choose direction")?,
        };

        for &i in &roots {
            let n = &self.nodes[i];
            let k = &c.map[&n.g];
            if matches!(k.category, 8..=15 | 21 | 22)
                || k.name.starts_with("Flat Connector")
                || k.name == DET
            {
                continue;
            }
            let (lo, hi) = n.bounds(c);
            for p in cells((lo, hi)) {
                let q = add(p, axis);
                if (0..3).any(|j| q[j] < lo[j] || q[j] > hi[j]) {
                    faces.insert(p);
                }
            }
        }
        let mut exposed: BTreeSet<_> = faces
            .iter()
            .map(|&p| add(p, axis))
            .filter(|p| !solid.contains(p))
            .collect();
        let (mut arm_cells, motors, arm_groups) = if v["arms"] == true {
            self.deployed_faces(c, axis, &solid)?
        } else {
            (BTreeSet::new(), 0, 0)
        };
        arm_cells.retain(|p| !exposed.contains(p));
        exposed.extend(arm_cells.iter().copied());
        let targets: BTreeSet<_> = exposed
            .iter()
            .filter(|p| !occupied.contains(*p))
            .copied()
            .collect();
        ensure!(
            !targets.is_empty(),
            "No open cells to cover in this direction."
        );
        ensure!(
            targets.len() <= 5000,
            "More than 5,000 exposed cells. Split the build before routing."
        );
        // Follow rigid links only. Do not anchor to an articulated child or across an existing release.
        let mut seen = detached.clone();
        let mut main = vec![];
        for &seed in seats.iter().chain(roots.iter()) {
            if !seen.insert(seed) {
                continue;
            }
            let mut group = vec![seed];
            let mut j = 0;
            while j < group.len() {
                for &x in &neighbors[group[j]] {
                    if self.nodes[x].root == x && seen.insert(x) {
                        group.push(x)
                    }
                }
                j += 1;
            }
            if group.len() > main.len() {
                main = group
            }
            if !seats.is_empty() {
                break;
            }
        }
        let mut ports: HashMap<(P, P), Vec<usize>> = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            for k in n.knobs(c) {
                ports.entry(k).or_default().push(i)
            }
        }
        let mut candidates = vec![];
        let center: P = std::array::from_fn(|i| {
            targets.iter().map(|p| p[i]).sum::<i32>() / targets.len() as i32
        });
        let pin = v["anchor"].as_u64().map(|v| v as usize);
        if pin.is_some_and(|p| !main.contains(&p)) {
            bail!(
                "Pinned anchor is outside the main rigid group. Use automatic mounting or pin a base block."
            )
        }
        for &i in &main {
            if pin.is_some_and(|x| x != i) {
                continue;
            }
            for (pos, d) in self.nodes[i].knobs(c) {
                if !DIR.contains(&d) || ports[&(pos, d)].len() != 1 {
                    continue;
                }
                let a = add(pos, d).map(|x| x / 2);
                let b = add(a, d);
                let tip = add(b, d);
                if [a, b, tip].iter().any(|p| occupied.contains(p)) {
                    continue;
                }
                let score = (
                    d == neg(axis),
                    d != axis,
                    !targets.contains(&a),
                    sub(a, center).map(i32::abs).iter().sum::<i32>(),
                );
                candidates.push((score, i, a, d));
            }
        }
        candidates.sort_unstable();
        ensure!(
            !candidates.is_empty(),
            "No clear mount on the base. Try a different direction or anchor."
        );
        let mut best = None;
        let mut best_score = (usize::MAX, usize::MAX);
        let mut tries = 0;
        for &(_, i, a, d) in candidates.iter().take(5) {
            for mut order in [DIR, [DIR[2], DIR[3], DIR[4], DIR[5], DIR[0], DIR[1]]] {
                if order == DIR {
                    order.sort_by_key(|x| *x == axis || *x == neg(axis));
                } else {
                    order.sort_by_key(|x| *x != axis && *x != neg(axis));
                }
                let path = route(&occupied, &targets, i, a, d, order, 160000);
                let mut parts = pieces(&path, &kit)?;
                let smoother = straighten(&path, order);
                let alternative = pieces(&smoother, &kit)?;
                if alternative.len() < parts.len() {
                    parts = alternative;
                }
                tries += 1;
                let score = (targets.len() - path.covered, parts.len());
                if score < best_score {
                    best_score = score;
                    best = Some((path, parts))
                }
            }
        }
        let (path, parts) = best.unwrap();
        ensure!(
            path.covered > 0,
            "Cannot reach exposed cells from the selected base."
        );

        let baseline = parts.len();
        let parts = if v["compact"] == false {
            parts
        } else {
            let raw = pieces(&path, &kit)?;
            let compact = packing::pack(parts, &kinds, &occupied, &ports);
            if raw.len() > baseline && raw.len() <= 2500 {
                let other = packing::pack(raw, &kinds, &occupied, &ports);
                if other.len() < compact.len() {
                    other
                } else {
                    compact
                }
            } else {
                compact
            }
        };
        ensure!(
            count + parts.len() <= 30000,
            "Frame exceeds the editor part limit"
        );
        let mut templates = HashMap::new();
        let mut extra = 0;
        let mut added = HashSet::new();
        let mut contacts = Vec::new();
        for part in &parts {
            let k = kinds[part.kind.as_str()];
            if !templates.contains_key(&part.kind) {
                let raw = Msg::read(
                    &STANDARD.decode(k.template.as_ref().context("Missing part template")?)?,
                )?;
                templates.insert(part.kind.clone(), Node::parse(raw.sub(1)?)?);
            }
            let mut n = templates[&part.kind].clone();
            let i = self.nodes.len();
            n.root = i;
            n.msg.num(4, -1);
            n.msg.num(5, i as i32);
            n.shift(part.p, part.r)?;
            let mut s = n.msg.sub(6)?;
            if i == count {
                s.num(15, action);
                s.num(16, 1);
            }
            for tag in [25, 26] {
                let mut paint = Msg::default();
                paint.num(1, if i == count { 16 } else { 7 });
                s.msg(tag, &paint);
            }
            n.msg.msg(6, &s);
            for p in cells(n.bounds(c)) {
                ensure!(
                    !occupied.contains(&p) && added.insert(p),
                    "Frame clearance check failed"
                );
            }

            let mut linked = HashSet::new();
            for (pos, d) in n.knobs(c) {
                if let Some(js) = ports.get(&(pos, neg(d))) {
                    for &j in js {
                        if j < count {
                            contacts.push((i, j))
                        }
                        if linked.insert(j) {
                            self.edges.push((i, j));
                        }
                    }
                }
                ports.entry((pos, d)).or_default().push(i);
            }
            extra += k.complexity;
            self.nodes.push(n);
        }
        ensure!(
            contacts == [(count, path.base)],
            "Frame would weld back to the original build."
        );
        let mut reached = HashSet::from([count]);
        let mut adj = vec![vec![]; parts.len()];
        for &(i, j) in &self.edges {
            if i >= count && j >= count {
                adj[i - count].push(j);
                adj[j - count].push(i)
            }
        }
        let mut stack = vec![count];
        while let Some(i) = stack.pop() {
            for &j in &adj[i - count] {
                if reached.insert(j) {
                    stack.push(j)
                }
            }
        }
        ensure!(
            reached.len() == parts.len(),
            "A frame segment is disconnected."
        );

        let mut full_cost = extra;
        let full_coverage = exposed.iter().filter(|p| added.contains(*p)).count();
        let limit = v["limit"].as_i64().unwrap_or(0);
        ensure!((0..=30000).contains(&limit), "Invalid complexity limit");
        if (limit > 0 && complex + extra > limit as i32) || baseline > parts.len() {
            ensure!(
                limit == 0 || limit as i32 > complex,
                "No room under this complexity limit. Raise it or remove blocks."
            );
            // Grow only connected branches, preferring the greatest exposed cell gain per part.
            let mut parent = vec![usize::MAX; parts.len()];
            parent[0] = 0;
            let mut order = vec![0];
            let mut k = 0;
            while k < order.len() {
                let i = order[k];
                k += 1;
                for &j in &adj[i] {
                    let x = j - count;
                    if parent[x] == usize::MAX {
                        parent[x] = i;
                        order.push(x);
                    }
                }
            }

            let weight: Vec<_> = (count..self.nodes.len())
                .map(|i| {
                    cells(self.nodes[i].bounds(c))
                        .filter(|p| exposed.contains(p))
                        .count()
                })
                .collect();
            // Merged panels can create shortcuts. Trace only paths to useful cells.
            let mut useful: Vec<_> = weight.iter().map(|&w| w > 0).collect();
            for &i in order.iter().rev() {
                if useful[i] {
                    useful[parent[i]] = true
                }
            }
            useful[0] = true;

            full_cost = useful.iter().filter(|x| **x).count() as i32;
            let mut keep = vec![false; parts.len()];
            keep[0] = true;

            let mut room = if limit == 0 || complex + full_cost <= limit as i32 {
                keep = useful;
                0
            } else {
                (limit as i32 - complex - 1) as usize
            };
            let mut dist = vec![0; parts.len()];
            let mut gain = dist.clone();
            while room > 0 {
                let mut best = None;
                let mut ratio = 0.;
                for &i in &order {
                    if keep[i] {
                        dist[i] = 0;
                        gain[i] = 0;
                        continue;
                    }
                    dist[i] = dist[parent[i]] + 1;
                    gain[i] = gain[parent[i]] + weight[i];
                    let r = gain[i] as f64 / dist[i] as f64;
                    if dist[i] <= room && r > ratio {
                        ratio = r;
                        best = Some(i)
                    }
                }
                let Some(mut i) = best else { break };
                while !keep[i] {
                    keep[i] = true;
                    room -= 1;
                    i = parent[i];
                }
            }
            let mut map = vec![None; self.nodes.len()];
            let tail = self.nodes.split_off(count);
            added.clear();
            extra = 0;
            for (j, mut n) in tail.into_iter().enumerate() {
                if !keep[j] {
                    continue;
                }
                let i = self.nodes.len();
                map[count + j] = Some(i);
                n.root = i;
                n.msg.num(5, i as i32);
                extra += c.map[&n.g].complexity;
                added.extend(cells(n.bounds(c)));
                self.nodes.push(n);
            }
            let remap = |i: usize| if i < count { Some(i) } else { map[i] };
            self.edges = self
                .edges
                .iter()
                .filter_map(|&(a, b)| Some((remap(a)?, remap(b)?)))
                .collect();
            ensure!(
                limit == 0 || complex + extra <= limit as i32,
                "Frame exceeds complexity limit."
            );
        }
        if self.nodes.len() > count + 1 {
            self.check_release(c, count, path.base)?;
        }
        let covered = exposed.iter().filter(|p| added.contains(*p)).count();
        ensure!(covered > 0, "No exposed faces reachable under this limit.");
        self.top.del(10);
        self.bounds(c);
        Ok(
            json!({"motors":motors,"armGroups":arm_groups,"armTotal":arm_cells.len(),"armCovered":arm_cells.iter().filter(|p|added.contains(*p)).count(),"base":path.base,"at":path.start,"direction":DIR.iter().position(|d|*d==axis),"total":exposed.len(),"covered":covered,"added":self.nodes.len()-count,"saved":baseline.saturating_sub(full_cost as usize),"fullCost":full_cost,"fullCoverage":full_coverage,"blocked":exposed.len()-targets.len(),"cost":extra,"complexity":complex+extra,"moving":moving,"existing":detached.len(),"conflicts":conflicts,"tries":tries,"first":count,"group":main.len(),"fallback":seats.is_empty()&&v["direction"]==6}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seat_mount() -> Result<()> {
        let c = Catalog::load();
        let empty = Graph {
            nodes: vec![],
            top: Msg::default(),
            edges: vec![],
        };
        let g = empty.seat(&c, 0)?;
        for direction in 0..6 {
            let mut frame = g.clone();
            let req = json!({"op":"drag","anchor":0,"direction":direction,"action":20,"limit":700});
            let plan = frame.drag(&c, &req)?;
            assert_eq!(plan["covered"], plan["total"]);
            assert_eq!(plan["base"], 0);
            assert_eq!(frame.nodes[1].msg.sub(6)?.int(15), 20);
            assert_eq!(frame.nodes[1].msg.sub(6)?.int(16), 1);
            assert!(frame.edges.len() + 1 >= frame.nodes.len());
            assert_eq!(Graph::parse(frame.raw())?.raw(), frame.raw());
        }
        assert!(g.clone().drag(&c, &json!({"anchor":99})).is_err());
        Ok(())
    }
}
impl Graph {
    pub fn check_release(&self, c: &Catalog, release: usize, base: usize) -> Result<()> {
        let n = &self.nodes[release];
        let axis = apply(mat(n.r), DIR[0]);
        let mut links = vec![vec![]; self.nodes.len()];
        for &(a, b) in &self.edges {
            links[a].push(b);
            links[b].push(a);
        }
        ensure!(
            links[release].len() == 2,
            "Expected two physical release contacts"
        );
        let hub = *links[release]
            .iter()
            .find(|&&j| j > release)
            .context("No removable mount")?;
        for &(a, b) in &self.edges {
            if a < release && b < release {
                continue;
            }
            let sockets = self.nodes[b].knobs(c);
            ensure!(
                self.nodes[a]
                    .knobs(c)
                    .iter()
                    .any(|&(p, d)| sockets.contains(&(p, neg(d)))),
                "Non-contact edge in physical frame"
            );
        }
        ensure!(links[release].contains(&base), "No base mount");
        for (other, dir) in [(base, neg(axis)), (hub, axis)] {
            let pos = n
                .knobs(c)
                .into_iter()
                .find(|&(_, d)| d == dir)
                .context("Missing release port")?
                .0;
            ensure!(
                self.nodes[other].knobs(c).contains(&(pos, neg(dir))),
                "Release has a virtual contact"
            );
        }
        // Simulate removing the detachable node. No cover may reach the original build.
        let mut todo = vec![hub];
        let mut visited = HashSet::from([hub]);
        while let Some(i) = todo.pop() {
            for &j in &links[i] {
                ensure!(j >= release, "Frame still linked to the base after release");
                if j != release && visited.insert(j) {
                    todo.push(j);
                }
            }
        }
        ensure!(
            visited.len() == self.nodes.len() - release - 1,
            "Loose cover outside the release group"
        );
        Ok(())
    }
}
