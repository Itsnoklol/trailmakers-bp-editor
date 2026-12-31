use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    block: String,
    position: P,
    #[serde(default)]
    rotation: P,
    primary: Option<usize>,
    secondary: Option<usize>,
}

impl Catalog {
    pub fn search(&self, query: &str, offset: usize) -> V {
        let q = query.to_lowercase();
        let mut matches: Vec<_> = self
            .map
            .values()
            .filter(|k| k.template.is_some() && (k.name.to_lowercase().contains(&q) || k.guid == q))
            .collect();
        matches.sort_by_key(|k| (k.name.to_lowercase() != q, &k.name, &k.guid));
        let results:Vec<_>=matches.iter().skip(offset).take(12).map(|k|json!({"block":k.name,"guid":k.guid,"min":k.grid_min,"max":k.grid_max,"complexity":k.complexity,"portsByPart":k.knobs})).collect();
        json!({"matches":matches.len(),"offset":offset,"results":results,"palette":self.palette})
    }

    pub fn assemble(&self, blocks: V) -> Result<(Graph, usize, Vec<u8>)> {
        let parts: Vec<Part> = serde_json::from_value(blocks)?;
        ensure!((1..=700).contains(&parts.len()), "Provide 1 to 700 blocks");
        let mut graph = Graph {
            top: Msg::default(),
            nodes: vec![],
            edges: vec![],
        };
        graph.top.num(7, 32);
        let mut cost = 0;
        let mut occupied = HashMap::new();
        let mut pixels = vec![];
        let mut owners = vec![];
        for (i, p) in parts.iter().enumerate() {
            ensure!(
                p.position.iter().all(|v| (-256..=256).contains(v))
                    && p.rotation.iter().all(|v| v % 90 == 0),
                "Block {i}: positions must be within ±256 and angles multiples of 90"
            );
            let mut kinds = self.map.values().filter(|k| {
                k.name.eq_ignore_ascii_case(&p.block) || k.guid.eq_ignore_ascii_case(&p.block)
            });
            let k = kinds
                .next()
                .with_context(|| format!("Block {i}: unknown type. Use search_blocks"))?;
            ensure!(
                kinds.next().is_none(),
                "Block {i}: ambiguous name, use GUID"
            );
            cost += usize::try_from(k.complexity)?;
            ensure!(cost <= 700, "Block {i}: complexity exceeds 700");
            let template = Graph::parse(Msg::read(
                &STANDARD.decode(k.template.as_ref().context("Missing template")?)?,
            )?)?;
            let start = graph.nodes.len();
            let m = mat(p.rotation.map(|v| v / 90));
            for mut n in template.nodes {
                let idx = graph.nodes.len();
                n.root = start;
                n.msg.num(4, if idx == start { -1 } else { start as i32 });
                n.msg.num(5, idx as i32);
                n.shift(add(p.position, apply(m, n.p)), angles(mul(m, mat(n.r))))?;
                for (field, color) in [(25, p.primary), (26, p.secondary)] {
                    if let Some(color) = color {
                        ensure!(
                            self.palette[color].is_string(),
                            "Block {i}: invalid paint index"
                        );
                        let mut setup = n.msg.sub(6)?;
                        let mut paint = Msg::default();
                        paint.num(1, color as i32 + 1);
                        setup.msg(field, &paint);
                        n.msg.msg(6, &setup);
                    }
                }
                if idx == start {
                    let paint = self.palette[p.primary.unwrap_or(0)]
                        .as_str()
                        .unwrap_or("#808080");
                    let rgb =
                        u32::from_str_radix(paint.trim_start_matches('#'), 16).unwrap_or(0x808080);
                    for cell in drag::cells(n.bounds(self)) {
                        if let Some(j) = occupied.insert(cell, i) {
                            bail!("Blocks {j} and {i} overlap at {cell:?}")
                        }
                        pixels.push((cell, rgb));
                    }
                }
                owners.push(i);
                graph.nodes.push(n);
            }
            graph.edges.extend(
                template
                    .edges
                    .into_iter()
                    .map(|(a, b)| (start + a, start + b)),
            );
        }
        // Match coincident, opposing ports. A moving subpart belongs to its parent assembly.
        let mut ports: HashMap<(P, P), Vec<usize>> = HashMap::new();
        let mut linked = HashSet::new();
        let mut adjacent = vec![vec![]; parts.len()];
        for (i, n) in graph.nodes.iter().enumerate() {
            for (pos, d) in n.knobs(self) {
                if let Some(js) = ports.get(&(pos, d.map(|x| -x))) {
                    for &j in js {
                        let (a, b) = (owners[i], owners[j]);
                        if a != b && linked.insert((j, i)) {
                            graph.edges.push((j, i));
                            adjacent[a].push(b);
                            adjacent[b].push(a);
                        }
                    }
                }
                ports.entry((pos, d)).or_default().push(i);
            }
        }
        let mut stack = vec![0];
        let mut seen = HashSet::new();
        while let Some(i) = stack.pop() {
            if seen.insert(i) {
                stack.extend(adjacent[i].iter().copied())
            }
        }
        let loose: Vec<_> = (0..parts.len())
            .filter(|i| !seen.contains(i))
            .take(15)
            .collect();
        ensure!(
            loose.is_empty(),
            "No attachment path to block 0 for indices {loose:?}. Align opposing ports."
        );
        graph.bounds(self);
        Ok((graph, cost, preview(pixels)))
    }
}

// Orthographic grid thumbnail. Keep a transparent border for the PNG payload.
fn preview(mut cells: Vec<(P, u32)>) -> Vec<u8> {
    cells.sort_by_key(|([x, y, z], _)| x + y + z);
    let project = |[x, y, z]: P| [2 * (x - z), x + z - 2 * y];
    let mut lo = [i32::MAX; 2];
    let mut hi = [i32::MIN; 2];
    for &(p, _) in &cells {
        let q = project(p);
        for i in 0..2 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i]);
        }
    }
    let scale = 420.0 / (0..2).map(|i| hi[i] - lo[i] + 4).max().unwrap() as f32;
    let r = (2.0 * scale).ceil() as i32;
    let mut image = vec![0; 512 * 512 * 4];
    for (p, rgb) in cells {
        let q = project(p);
        let [x, y] = std::array::from_fn(|i| {
            256 + ((q[i] as f32 - (lo[i] + hi[i]) as f32 / 2.) * scale).round() as i32
        });
        for u in -r..=r {
            let h = u.abs() / 2;
            for v in h - r..=r - h {
                let light = if v <= -h {
                    1.0
                } else if u < 0 {
                    0.78
                } else {
                    0.56
                };
                let idx = ((y + v) * 512 + x + u) as usize * 4;
                for (i, c) in rgb.to_be_bytes()[1..].iter().enumerate() {
                    image[idx + i] = (*c as f32 * light) as u8
                }
                image[idx + 3] = 255;
            }
        }
    }
    image
}
