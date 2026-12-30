use super::*;
type Ports = HashMap<(P, P), Vec<usize>>;
struct Shape {
    name: String,
    r: P,
    low: P,
    span: P,
    sockets: Vec<(P, P)>,
}
fn bounds(k: &Kind, r: P) -> (P, P) {
    let m = mat(r);
    let a = apply(m, k.grid_min);
    let b = apply(m, k.grid_max);
    (
        std::array::from_fn(|i| a[i].min(b[i])),
        std::array::from_fn(|i| a[i].max(b[i])),
    )
}
fn sockets(k: &Kind, r: P, origin: P) -> Vec<(P, P)> {
    let m = mat(r);
    k.knobs[0]
        .iter()
        .map(|a| {
            let d = apply(m, [a[3], a[4], a[5]]);
            let cell = sub(apply(m, [a[0], a[1], a[2]]), d).map(|x| x / 2);
            (add(origin, cell), d)
        })
        .collect()
}
fn shapes(kinds: &HashMap<&str, &Kind>) -> BTreeMap<P, Vec<Shape>> {
    let mut shapes: BTreeMap<P, Vec<Shape>> = BTreeMap::new();
    for name in [
        "Block 1x2",
        "Block 1x3",
        "Block 1x4",
        "Block 2x2",
        "Block 2x4",
        "Block 4x4",
        "Block 4x8",
        "Block 6x2",
        "Block 2x2x2",
        "Square Panel 6x6",
        "Panel 2x2",
        "Panel 2x3",
        "Panel 2x4",
        "Panel 1x4",
        "Grid Block 1x4",
        "Short Truss Block",
        "Long Truss Block",
        "Wedge 2x4",
        "Wedge 4x4",
        "Wedge 2x4x2",
        "Wedge 3x4",
        "Wedge 2x2",
        "Wedge 2x1",
        "Wedge 4x1",
        "Wedge 3x1",
    ] {
        let Some(k) = kinds.get(name) else { continue };
        if k.complexity != 1 || k.template.is_none() || k.knobs.len() != 1 {
            continue;
        }
        for r in rotations() {
            let (low, high) = bounds(k, r);
            let span = sub(high, low);
            let mut sockets = sockets(k, r, neg(low));
            sockets.sort_unstable();
            let variants = shapes.entry(span).or_default();
            if !variants.iter().any(|s| s.sockets == sockets) {
                variants.push(Shape {
                    name: name.into(),
                    r,
                    low,
                    span,
                    sockets,
                });
            }
        }
    }
    shapes
}
fn inside(p: P, low: P, high: P) -> bool {
    (0..3).all(|i| low[i] <= p[i] && p[i] <= high[i])
}
struct Merge<'a> {
    shape: &'a Shape,
    low: P,
    indices: Vec<usize>,
    slack: usize,
}

// Replace complete pieces only. Every connector crossing the replacement
// boundary must still exist and no new connector may mate with the vehicle.
pub(super) fn pack(
    parts: Vec<Piece>,
    kinds: &HashMap<&str, &Kind>,
    occupied: &HashSet<P>,
    ports: &Ports,
) -> Vec<Piece> {
    if parts.len() < 3 || parts.len() > 6000 {
        return parts;
    }
    let shapes = shapes(kinds);
    let mut owners = HashMap::new();
    let mut endpoints = vec![];
    let mut limits = vec![];
    for (i, p) in parts.iter().enumerate() {
        let k = kinds[p.kind.as_str()];
        let (a, b) = bounds(k, p.r);
        let pair = (add(p.p, a), add(p.p, b));
        for x in cells(pair) {
            owners.insert(x, i);
        }
        limits.push(pair);
        endpoints.push(sockets(k, p.r, p.p));
    }
    let mut choices = vec![];
    for (&span, variants) in &shapes {
        let volume = span.iter().map(|x| (*x + 1) as usize).product::<usize>();
        let mut starts = BTreeSet::new();
        for &(lo, hi) in &limits[1..] {
            if (0..3).any(|i| hi[i] - lo[i] > span[i]) {
                continue;
            }
            for bits in 0..8 {
                starts.insert(std::array::from_fn(|j| {
                    if bits & (1 << j) == 0 {
                        lo[j]
                    } else {
                        hi[j] - span[j]
                    }
                }));
            }
        }
        'placement: for low in starts {
            let high = add(low, span);
            let mut indices = vec![];
            let mut used = 0;
            for x in cells((low, high)) {
                if occupied.contains(&x) {
                    continue 'placement;
                }
                if let Some(&j) = owners.get(&x) {
                    if j == 0 || !inside(limits[j].0, low, high) || !inside(limits[j].1, low, high)
                    {
                        continue 'placement;
                    }
                    if x == limits[j].0 {
                        indices.push(j)
                    }
                    used += 1;
                }
            }
            if indices.len() < 2 || volume > used * 3 {
                continue;
            }
            let mut required = vec![];
            for &j in &indices {
                for &(cell, d) in &endpoints[j] {
                    let neighbor = add(cell, d);
                    if !inside(neighbor, low, high) && owners.contains_key(&neighbor) {
                        required.push((sub(cell, low), d));
                    }
                }
            }
            'variant: for shape in variants {
                if required
                    .iter()
                    .any(|s| shape.sockets.binary_search(s).is_err())
                {
                    continue;
                }
                for &(x, d) in &shape.sockets {
                    let p = add(x, low);
                    if ports.contains_key(&(add(add(p, p), d), neg(d))) {
                        continue 'variant;
                    }
                }
                choices.push(Merge {
                    shape,
                    low,
                    indices,
                    slack: volume - used,
                });
                break;
            }
        }
    }
    choices.sort_by_key(|m| {
        (
            std::cmp::Reverse(m.indices.len()),
            m.slack,
            m.shape.sockets.len(),
        )
    });
    let mut taken = HashSet::new();
    let mut removed = vec![false; parts.len()];
    let mut out = vec![parts[0].clone()];
    for m in choices {
        let area = (m.low, add(m.low, m.shape.span));
        if m.indices.iter().any(|&i| removed[i]) || cells(area).any(|x| taken.contains(&x)) {
            continue;
        }
        for i in m.indices {
            removed[i] = true
        }
        taken.extend(cells(area));
        out.push(Piece {
            kind: m.shape.name.clone(),
            r: m.shape.r,
            p: sub(m.low, m.shape.low),
        });
    }
    out.extend(
        parts
            .into_iter()
            .enumerate()
            .skip(1)
            .filter(|(i, _)| !removed[*i])
            .map(|(_, p)| p),
    );
    out
}
