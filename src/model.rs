#[path = "builder.rs"]
mod builder;
#[path = "drag.rs"]
mod drag;
#[path = "volley.rs"]
pub mod volley;
use crate::codec::Msg;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;
type P = [i32; 3];
type M = [i32; 9];
fn add(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: M, b: M) -> M {
    std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum())
}
fn apply(m: M, p: P) -> P {
    std::array::from_fn(|i| (0..3).map(|j| m[i * 3 + j] * p[j]).sum())
}
fn mat(r: P) -> M {
    let [(x, a), (y, b), (z, c)] =
        r.map(|t| [(1, 0), (0, 1), (-1, 0), (0, -1)][t.rem_euclid(4) as usize]);
    mul(
        [y, 0, b, 0, 1, 0, -b, 0, y],
        mul([1, 0, 0, 0, x, -a, 0, a, x], [z, -c, 0, c, z, 0, 0, 0, 1]),
    )
}
fn angles(m: M) -> P {
    (0..64)
        .map(|i| [i / 16, i / 4 % 4, i % 4])
        .find(|r| mat(*r) == m)
        .unwrap()
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Kind {
    guid: String,
    category: i32,
    complexity: i32,
    name: String,
    grid_min: P,
    grid_max: P,
    knobs: Vec<Vec<[i32; 6]>>,
    behaviour: Option<String>,
    sliders: Vec<V>,
    template: Option<String>,
}
pub struct Catalog {
    map: HashMap<String, Kind>,
    pub palette: V,
    pub actions: V,
}
impl Kind {
    fn weapon(&self) -> bool {
        self.category == 0
            || self
                .behaviour
                .as_deref()
                .is_some_and(|b| b.ends_with("CannonBlockBehaviour"))
            || matches!(
                self.name.as_str(),
                "Air-to-Surface Torpedo"
                    | "Depth Charge"
                    | "Flamethrower"
                    | "Land Mine"
                    | "Mine Dispenser"
                    | "Sea Mine"
                    | "Energy Dagger"
                    | "Energy Scythe"
                    | "Energy Sword"
            )
    }
}
impl Catalog {
    pub fn load() -> Self {
        let mut val: V = serde_json::from_str(include_str!("../Data/catalog.json")).unwrap();
        let kinds: Vec<Kind> = serde_json::from_value(val["blocks"].take()).unwrap();
        let map = kinds.into_iter().map(|k| (k.guid.clone(), k)).collect();
        Self {
            map,
            palette: val["palette"].take(),
            actions: val["actions"].take(),
        }
    }
}
#[derive(Clone)]
pub struct Node {
    msg: Msg,
    p: P,
    r: P,
    g: String,
    s: i32,
    root: usize,
}
impl Node {
    fn parse(msg: Msg) -> Result<Self> {
        let guid = msg.sub(7)?;
        let mut raw = [0; 16];
        for i in 0..2 {
            let f = guid.raw(i + 1);
            if f.len() == 8 {
                raw[i as usize * 8..i as usize * 8 + 8].copy_from_slice(f)
            }
        }
        let p = msg.vec(1)?;
        ensure!(
            p.iter().all(|n| i16::try_from(*n).is_ok()),
            "Coordinate outside blueprint grid"
        );
        Ok(Self {
            p,
            r: msg.vec(2)?,
            s: msg.int(3),
            g: Uuid::from_bytes_le(raw).to_string(),
            msg,
            root: 0,
        })
    }
    fn knobs(&self, cat: &Catalog) -> Vec<(P, P)> {
        let Some(ks) = cat
            .map
            .get(&self.g)
            .and_then(|k| k.knobs.get(self.s as usize))
        else {
            return vec![];
        };
        let m = mat(self.r);
        ks.iter()
            .map(|v| {
                (
                    add(add(self.p, self.p), apply(m, [v[0], v[1], v[2]])),
                    apply(m, [v[3], v[4], v[5]]),
                )
            })
            .collect()
    }
    fn bounds(&self, cat: &Catalog) -> (P, P) {
        let (a, b) = cat
            .map
            .get(&self.g)
            .map_or(([0; 3], [0; 3]), |k| (k.grid_min, k.grid_max));
        let m = mat(self.r);
        let x = add(self.p, apply(m, a));
        let y = add(self.p, apply(m, b));
        (
            std::array::from_fn(|i| x[i].min(y[i])),
            std::array::from_fn(|i| x[i].max(y[i])),
        )
    }
    fn shift(&mut self, p: P, r: P) -> Result<()> {
        ensure!(p.iter().all(|v| i16::try_from(*v).is_ok()), "Outside grid");
        self.p = p;
        self.msg.setvec(1, p);
        if self.r != r {
            self.r = r;
            self.msg.setvec(2, r)
        }
        Ok(())
    }
}
#[derive(Clone)]
pub struct Graph {
    top: Msg,
    nodes: Vec<Node>,
    edges: Vec<(usize, usize)>,
}
fn slots(k: Option<&Kind>) -> (u32, &'static [u32]) {
    if k.and_then(|t| t.behaviour.as_deref()) == Some("PowerConduitBlockBehaviour") {
        (19, &[1, 3])
    } else {
        (6, &[1, 2, 3, 4, 6])
    }
}
impl Graph {
    pub fn parse(mut top: Msg) -> Result<Self> {
        let mut nodes: Vec<_> = top
            .0
            .iter()
            .filter(|f| f.0 == 1)
            .map(|f| Node::parse(Msg::read(&f.2)?))
            .collect::<Result<_>>()?;
        ensure!(
            !nodes.is_empty() && nodes.len() <= 30000,
            "No editable build or too many parts"
        );
        for i in 0..nodes.len() {
            let mut j = i;
            for _ in 0..64 {
                let parent = nodes[j].msg.int(4) as usize;
                if j == parent || parent >= nodes.len() {
                    break;
                }
                j = parent
            }
            nodes[i].root = j;
        }
        ensure!(
            nodes.iter().all(|n| nodes[n.root].root == n.root),
            "Invalid part hierarchy"
        );
        let ints = top.nums(2)?;
        ensure!(
            ints.len() % 2 == 0 && ints.iter().all(|v| (*v as usize) < nodes.len()),
            "Invalid connections"
        );
        let edges = ints
            .chunks_exact(2)
            .map(|p| (p[0] as usize, p[1] as usize))
            .collect();
        top.del(1);
        top.del(2);
        Ok(Self { top, nodes, edges })
    }
    pub fn raw(&self) -> Msg {
        let mut m = Msg::default();
        for n in &self.nodes {
            m.0.push((1, 2, n.msg.bytes()))
        }
        for &(a, b) in &self.edges {
            m.push_num(2, a as i32);
            m.push_num(2, b as i32)
        }
        m.0.extend(self.top.0.clone());
        m
    }
    pub fn block_count(&self) -> usize {
        self.roots().count()
    }
    fn roots(&self) -> impl Iterator<Item = usize> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| *i == n.root)
            .map(|(i, _)| i)
    }
    fn weld_groups(&self, c: &Catalog) -> (Vec<usize>, bool) {
        let mut labels = vec![usize::MAX; self.nodes.len()];
        if let Ok(w) = self.top.sub(10) {
            let mut valid = false;
            for entry in w.0.iter().filter(|f| f.0 == 1) {
                let Ok(m) = Msg::read(&entry.2) else {
                    valid = false;
                    break;
                };
                let Ok(indices) = m.nums(2) else {
                    valid = false;
                    break;
                };
                if indices.is_empty()
                    || indices.iter().any(|&i| {
                        i < 0 || i as usize >= labels.len() || labels[i as usize] != usize::MAX
                    })
                    || m.int(1) < 0
                {
                    valid = false;
                    break;
                }
                for i in indices {
                    labels[i as usize] = m.int(1) as usize
                }
                valid = true;
            }
            if valid {
                // Singleton parts may be absent from the saved group dictionary.
                let first = labels
                    .iter()
                    .copied()
                    .filter(|&x| x != usize::MAX)
                    .max()
                    .unwrap_or(0)
                    + 1;
                for (i, v) in labels.iter_mut().enumerate() {
                    if *v == usize::MAX {
                        *v = first + i
                    }
                }
                return (labels, true);
            }
        }
        labels.fill(usize::MAX);
        let mut adj = vec![vec![]; labels.len()];
        let release: Vec<_> = self
            .nodes
            .iter()
            .map(|n| {
                c.map
                    .get(&n.g)
                    .is_some_and(|k| k.name == "Detachable Block")
            })
            .collect();
        for &(a, b) in &self.edges {
            if self.nodes[a].root == self.nodes[b].root || release[a] || release[b] {
                continue;
            }
            adj[a].push(b);
            adj[b].push(a);
        }
        let mut group = 0;
        for i in 0..labels.len() {
            if labels[i] != usize::MAX {
                continue;
            }
            let mut stack = vec![i];
            labels[i] = group;
            while let Some(x) = stack.pop() {
                for &j in &adj[x] {
                    if labels[j] == usize::MAX {
                        labels[j] = group;
                        stack.push(j)
                    }
                }
            }
            group += 1;
        }
        (labels, false)
    }
    pub fn view(&self, c: &Catalog) -> Result<V> {
        let (groups, saved_groups) = self.weld_groups(c);
        let mut parts = vec![vec![]; self.nodes.len()];
        let mut neighbors = vec![Vec::<usize>::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if i != n.root {
                parts[n.root].push(i)
            }
        }
        for &(x, y) in &self.edges {
            let (a, b) = (self.nodes[x].root, self.nodes[y].root);
            if a != b {
                neighbors[a].push(b);
                neighbors[b].push(a)
            }
        }
        let mut blocks = vec![];
        for i in self.roots() {
            let n = &self.nodes[i];
            let k = c.map.get(&n.g);
            let setup = n.msg.sub(6)?;
            let (container, fields) = slots(k);
            let sl = setup.sub(container)?;
            let behavior = k.and_then(|v| v.behaviour.as_deref()).unwrap_or("");
            let mut sliders = vec![];
            for (j, &tag) in fields.iter().enumerate() {
                let info = k.and_then(|a| a.sliders.iter().find(|v| v["index"] == j));
                let val = sl.float(tag);
                let aim = j == 0
                    && matches!(
                        behavior,
                        "AimingCannonBlockBehaviour" | "SimpleCannonBlockBehaviour"
                    );
                if !aim && val.is_none() && info.is_none() {
                    continue;
                }
                let mut spec = info
                    .cloned()
                    .unwrap_or(json!({"index":j,"label":format!("Slider {}",j+1)}));
                if aim {
                    spec = json!({"index":0,"label":"Auto aim","min":0,"max":1})
                }
                spec["value"] = json!(val);
                sliders.push(spec);
            }
            let color = |k| setup.sub(k).ok().filter(|x| x.has(1)).map(|x| x.int(1) - 1);
            let nodes: Vec<_> = std::iter::once(i)
                .chain(parts[i].iter().copied())
                .map(|j| {
                    let a = &self.nodes[j];
                    json!({"group":groups[j],"p":a.p,"s":a.s,"m":mat(a.r)})
                })
                .collect();
            let mut props = json!({});
            for t in [7, 8, 11] {
                props[t.to_string()] = json!(setup.float(t).unwrap_or_default())
            }
            for t in [9, 10, 14, 15, 16] {
                props[t.to_string()] = json!(setup.int(t))
            }
            blocks.push(json!({"id":i,"weapon":k.is_some_and(Kind::weapon),"g":n.g,"name":k.map_or("Unknown block",|x|x.name.as_str()),"r":n.r.map(|a|a*90),"nodes":nodes,"lo":k.map_or([0;3],|x|x.grid_min),"hi":k.map_or([0;3],|x|x.grid_max),"c":color(25),"d":color(26),"links":neighbors[i],"sliders":sliders,"props":props,"toggles":setup.nums(20)?}));
        }
        Ok(
            json!({"blocks":blocks,"edges":self.edges.len(),"weld":self.top.has(10),"savedGroups":saved_groups}),
        )
    }
    fn bounds(&mut self, c: &Catalog) {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        for i in self.roots() {
            let (a, b) = self.nodes[i].bounds(c);
            for j in 0..3 {
                lo[j] = lo[j].min(a[j]);
                hi[j] = hi[j].max(b[j])
            }
        }
        let (mut center, mut size, mut bounds) = (Msg::default(), Msg::default(), Msg::default());
        for j in 0..3 {
            center.real(j as u32 + 1, (lo[j] + hi[j]) as f32 * 0.125);
            size.real(j as u32 + 1, (hi[j] - lo[j] + 1) as f32 * 0.25)
        }
        bounds.msg(1, &center);
        bounds.msg(2, &size);
        self.top.msg(3, &bounds);
        self.top.real(4, (lo[1] as f32 - 0.5) * 0.25);
        self.top.msg(5, &center)
    }
    fn remove(&mut self, set: &HashSet<usize>) -> Result<()> {
        let mut map = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if !set.contains(&n.root) {
                map.insert(i, map.len());
            }
        }
        ensure!(!map.is_empty(), "Keep at least one block");
        let mut kept = vec![];
        for (i, mut n) in self.nodes.drain(..).enumerate() {
            let Some(&new) = map.get(&i) else { continue };
            n.root = map[&n.root];
            let parent = n.msg.int(4) as usize;
            if let Some(&j) = map.get(&parent) {
                n.msg.num(4, j as i32)
            }
            n.msg.num(5, new as i32);
            let mut s = n.msg.sub(6)?;
            let mut entries = vec![];
            for mut f in s.0 {
                if f.0 == 1 || f.0 == 2 {
                    let mut val = Msg::read(&f.2)?;
                    if val.has(1) {
                        let old = (i as i64 + val.int(1) as i64) as usize;
                        if let Some(&j) = map.get(&old) {
                            val.num(1, j as i32 - new as i32);
                            f.2 = val.bytes()
                        } else if old < map.len() + set.len() {
                            continue;
                        } else {
                            continue;
                        }
                    }
                }
                entries.push(f)
            }
            s.0 = entries;
            if n.msg.has(6) {
                n.msg.msg(6, &s)
            }
            kept.push(n)
        }
        self.nodes = kept;
        self.edges = self
            .edges
            .iter()
            .filter_map(|(a, b)| Some((*map.get(a)?, *map.get(b)?)))
            .collect();
        self.top.del(10);
        Ok(())
    }
    fn settings(&mut self, c: &Catalog, set: &HashSet<usize>, edits: &V) -> Result<()> {
        for (i, n) in self
            .nodes
            .iter_mut()
            .enumerate()
            .filter(|(_, n)| set.contains(&n.root))
        {
            let mut s = n.msg.sub(6)?;
            let k = c.map.get(&n.g);
            for (key, v) in edits.as_object().context("Missing settings")? {
                let a = v.as_f64().context("Enter a number")? as f32;
                ensure!(a.is_finite(), "Invalid value");
                if key == "c" || key == "d" {
                    ensure!(
                        a >= 0. && a < c.palette.as_array().unwrap().len() as f32,
                        "Invalid color"
                    );
                    let mut p = Msg::default();
                    p.num(1, a as i32 + 1);
                    s.msg(if key == "c" { 25 } else { 26 }, &p);
                    continue;
                }
                if n.root != i {
                    continue;
                }
                if let Some(j) = key.strip_prefix('s') {
                    let j = j.parse::<usize>()?;
                    let (cont, fields) = slots(k);
                    ensure!(
                        ![3, 6, 19].iter().any(|t| *t != cont && s.has(*t)),
                        "Incompatible slider"
                    );
                    let mut sl = s.sub(cont)?;
                    sl.real(*fields.get(j).context("Unknown slider")?, a);
                    s.msg(cont, &sl)
                } else if let Some(j) = key.strip_prefix('t') {
                    let mut vals = s.nums(20)?;
                    let j = j.parse::<usize>()?;
                    ensure!(j < 64, "Invalid option");
                    if vals.len() <= j {
                        vals.resize(j + 1, 0)
                    }
                    vals[j] = a as i32;
                    s.del(20);
                    for v in vals {
                        s.push_num(20, v)
                    }
                    s.0.sort_by_key(|f| f.0)
                } else {
                    let t = key.parse::<u32>()?;
                    match t {
                        7 | 8 | 11 => s.real(t, a),
                        9 | 10 | 14 | 15 | 16 => s.num(t, a as i32),
                        _ => bail!("Unknown setting"),
                    }
                }
            }
            n.msg.msg(6, &s)
        }
        Ok(())
    }
    pub fn edit(&mut self, c: &Catalog, v: &V) -> Result<()> {
        if v["op"] == "place" {
            c.place(self, v["blocks"].clone())?;
            return Ok(());
        }
        if v["op"] == "drag" {
            self.drag(c, v)?;
            return Ok(());
        }
        let ids: Vec<usize> = serde_json::from_value(v["ids"].clone())?;
        let set: HashSet<_> = ids.iter().copied().collect();
        ensure!(
            !set.is_empty()
                && set
                    .iter()
                    .all(|&i| self.nodes.get(i).is_some_and(|n| n.root == i)),
            "Select a block first"
        );
        let pivot = ids[0];
        let mode = v["op"].as_str().unwrap_or("");
        match mode {
            "volley" => return self.apply_volley(v, &ids),
            "remove" => {
                self.remove(&set)?;
                self.bounds(c);
                return Ok(());
            }
            "settings" => return self.settings(c, &set, &v["values"]),
            "link" => {
                let anchor = v["pin"].as_u64().context("Pin an anchor first")? as usize;
                ensure!(
                    anchor < self.nodes.len() && anchor != pivot,
                    "Choose another anchor"
                );
                let mut connected = HashSet::from([pivot]);
                loop {
                    let old = connected.len();
                    for &(a, b) in &self.edges {
                        if connected.contains(&a) {
                            connected.insert(b);
                        }
                        if connected.contains(&b) {
                            connected.insert(a);
                        }
                    }
                    if old == connected.len() {
                        break;
                    }
                }
                ensure!(!connected.contains(&anchor), "Already connected");
                self.edges.push((pivot, anchor));
                self.top.del(10);
                return Ok(());
            }
            "transform" | "truss" | "spread" => {}
            _ => bail!("Unknown edit"),
        }
        let center = self.nodes[pivot].p;
        if mode == "spread" {
            let factors: [f64; 3] = serde_json::from_value(v["scale"].clone())
                .context("Enter a multiplier for each axis")?;
            ensure!(
                factors.iter().all(|v| v.is_finite() && *v > 0.),
                "Spacing must be greater than zero."
            );
            let mut offsets = vec![[0; 3]; self.nodes.len()];
            let mut changed = false;
            for i in self.roots() {
                if v["selectionOnly"] == true && !set.contains(&i) {
                    continue;
                }
                let p = self.nodes[i].p;
                for axis in 0..3 {
                    let delta = p[axis] - center[axis];
                    let next = center[axis] as f64 + (delta as f64 * factors[axis]).round();
                    ensure!(
                        (-32768.0..=32767.0).contains(&next),
                        "Spacing exceeds the blueprint coordinate range."
                    );
                    offsets[i][axis] = next as i32 - p[axis];
                }
                changed |= offsets[i] != [0; 3];
            }
            ensure!(
                changed,
                "No block moved after grid rounding. Try a different multiplier."
            );
            // Translate each multi-part block as a unit. Retain the saved welds, bounds and links.
            for n in &mut self.nodes {
                let delta = offsets[n.root];
                if delta != [0; 3] {
                    n.shift(add(n.p, delta), n.r)?;
                }
            }
            return Ok(());
        }

        let r = self.nodes[pivot].r;
        let (dest, rotation): (P, P) = if mode == "transform" {
            (
                serde_json::from_value(v["p"].clone())?,
                serde_json::from_value(v["r"].clone())?,
            )
        } else {
            (center, r.map(|a| a * 90))
        };
        ensure!(
            rotation.iter().all(|x| x % 90 == 0) && dest.iter().all(|x| i16::try_from(*x).is_ok()),
            "Use whole cells and 90° turns"
        );
        let old = mat(r);
        let delta = mul(
            mat(rotation.map(|x| x / 90)),
            std::array::from_fn(|i| old[i % 3 * 3 + i / 3]),
        );
        let mut moved = HashSet::new();
        for n in &mut self.nodes {
            if set.contains(&n.root) {
                if mode == "truss" {
                    if !c.map.get(&n.g).is_some_and(|k| k.name.contains("Truss")) {
                        continue;
                    }
                    n.shift(add(n.p, [if n.p[0] > 0 { 8 } else { -8 }, 0, 0]), n.r)?
                } else {
                    let rot = if delta == mat([0; 3]) {
                        n.r
                    } else {
                        angles(mul(delta, mat(n.r)))
                    };
                    n.shift(add(dest, apply(delta, sub(n.p, center))), rot)?
                }
                moved.insert(n.root);
            }
        }

        ensure!(!moved.is_empty(), "Select a truss first");
        if v["overlap"] != true {
            let boxes: Vec<_> = self
                .roots()
                .filter(|i| !moved.contains(i))
                .map(|i| self.nodes[i].bounds(c))
                .collect();
            for i in &moved {
                let (a, b) = self.nodes[*i].bounds(c);
                ensure!(
                    !boxes
                        .iter()
                        .any(|(x, y)| (0..3).all(|j| a[j] <= y[j] && b[j] >= x[j])),
                    "Overlapping cells. Adjust position or allow overlap in the editor."
                )
            }
        }
        if mode == "transform" && v["float"] != true && moved.len() != self.roots().count() {
            let inside = |i: usize| moved.contains(&self.nodes[i].root);
            self.edges.retain(|&(a, b)| inside(a) == inside(b));
            let mut lookup = HashMap::<(P, P), Vec<usize>>::new();
            for (i, n) in self.nodes.iter().enumerate().filter(|(i, _)| !inside(*i)) {
                for k in n.knobs(c) {
                    lookup.entry(k).or_default().push(i)
                }
            }
            let mut seen = HashSet::new();
            for (i, n) in self.nodes.iter().enumerate().filter(|(i, _)| inside(*i)) {
                for (p, d) in n.knobs(c) {
                    if let Some(js) = lookup.get(&(p, d.map(|a| -a))) {
                        for &j in js {
                            if seen.insert((i, j)) {
                                self.edges.push((i, j))
                            }
                        }
                    }
                }
            }
            if v["loose"] != true {
                let mut reached: HashSet<_> = self.roots().filter(|i| !moved.contains(i)).collect();
                loop {
                    let count = reached.len();
                    for &(i, j) in &self.edges {
                        let (a, b) = (self.nodes[i].root, self.nodes[j].root);
                        if reached.contains(&a) {
                            reached.insert(b);
                        }
                        if reached.contains(&b) {
                            reached.insert(a);
                        }
                    }
                    if reached.len() == count {
                        break;
                    }
                }
                ensure!(
                    moved.is_subset(&reached),
                    "Move would detach blocks. Enable Float to preserve existing links."
                )
            }
            self.top.del(10)
        }
        self.bounds(c);
        Ok(())
    }
}
impl Graph {
    pub fn seat(&self, c: &Catalog, count: usize) -> Result<Self> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        ensure!(count <= 2, "Choose zero to two hinges");
        let mut graph = Self {
            top: self.top.clone(),
            nodes: vec![],
            edges: vec![],
        };
        graph.top.del(10);
        for i in 0..=count {
            let kind = c
                .map
                .values()
                .find(|k| k.name == if i == 0 { "Seat" } else { "Steering Hinge" })
                .context("Missing template")?;
            let raw =
                Msg::read(&STANDARD.decode(kind.template.as_ref().context("Missing template")?)?)?;
            let start = graph.nodes.len();
            for f in raw.0.iter().filter(|f| f.0 == 1) {
                let mut n = Node::parse(Msg::read(&f.2)?)?;
                let idx = graph.nodes.len();
                n.root = start;
                n.msg.num(4, if idx == start { -1 } else { start as i32 });
                n.msg.num(5, idx as i32);
                let r = if i == 2 { [0, 2, 0] } else { [0; 3] };
                n.shift(
                    add(n.p, [[0; 3], [2, 0, 0], [-1, 0, 0]][i]),
                    angles(mul(mat(r), mat(n.r))),
                )?;
                graph.nodes.push(n);
            }
            for pair in raw.nums(2)?.chunks_exact(2) {
                graph
                    .edges
                    .push((start + pair[0] as usize, start + pair[1] as usize))
            }
            if i != 0 {
                graph.edges.push((start, 0))
            }
        }
        graph.bounds(c);
        Ok(graph)
    }
}
