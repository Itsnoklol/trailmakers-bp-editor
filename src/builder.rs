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

impl Kind {
    fn warning(&self) -> Option<&'static str> {
        (self.name=="VIP Seat").then_some("The standalone VIP Seat can prevent a blueprint from appearing in Trailmakers. Use Seat instead.")
    }
}
impl Catalog {
    pub fn placement_warning(&self, blocks: &[V]) -> Option<&'static str> {
        blocks
            .iter()
            .filter_map(|b| b["block"].as_str())
            .find_map(|name| {
                self.map
                    .values()
                    .find(|k| {
                        k.name.eq_ignore_ascii_case(name) || k.guid.eq_ignore_ascii_case(name)
                    })
                    .and_then(Kind::warning)
            })
    }
    pub fn search(&self, query: &str, offset: usize) -> V {
        let q = query.to_lowercase();
        let mut matches: Vec<_> = self
            .map
            .values()
            .filter(|k| k.template.is_some() && (k.name.to_lowercase().contains(&q) || k.guid == q))
            .collect();
        matches.sort_by_key(|k| (k.name.to_lowercase() != q, &k.name, &k.guid));
        let results:Vec<_>=matches.iter().skip(offset).take(12).map(|k|json!({"block":k.name,"guid":k.guid,"min":k.grid_min,"max":k.grid_max,"complexity":k.complexity,"portsByPart":k.knobs,"warning":k.warning()})).collect();
        json!({"matches":matches.len(),"offset":offset,"results":results,"palette":self.palette})
    }

    pub fn assemble(&self, blocks: V) -> Result<(Graph, usize, Vec<u8>)> {
        let mut graph = Graph {
            top: Msg::default(),
            nodes: vec![],
            edges: vec![],
        };
        graph.top.num(7, 32);

        let cost = self.place(&mut graph, blocks)?;
        let pixels = self.thumbnail(&graph)?;
        Ok((graph, cost, pixels))
    }

    pub fn placement_preview(&self, graph: &Graph, req: &V) -> Result<V> {
        let mut part: Part = serde_json::from_value(req["part"].clone())?;
        let kind = self.map.get(&part.block).context("Choose a block")?;
        ensure!(
            part.rotation.iter().all(|v| v % 90 == 0),
            "Use 90 degree increments"
        );
        let m = mat(part.rotation.map(|v| v / 90));
        let template = Graph::parse(Msg::read(
            &STANDARD.decode(kind.template.as_ref().context("Missing template")?)?,
        )?)?;
        let mut root = template.nodes[0].clone();
        root.shift(apply(m, root.p), angles(mul(m, mat(root.r))))?;
        let (lo, hi) = root.bounds(self);
        if let Some(id) = req["anchor"].as_u64() {
            let anchor = graph.nodes.get(id as usize).context("Select a block")?;
            let point: [f64; 3] =
                serde_json::from_value(req["point"].clone()).unwrap_or(anchor.p.map(f64::from));
            let ports: Vec<_> = template
                .nodes
                .iter()
                .flat_map(|n| n.knobs(self))
                .map(|(p, d)| (apply(m, p), apply(m, d)))
                .collect();
            let occupied: HashSet<_> = graph
                .roots()
                .flat_map(|i| drag::cells(graph.nodes[i].bounds(self)))
                .collect();
            let mut candidates = HashMap::<P, f64>::new();
            for node in graph.nodes.iter().filter(|n| n.root == anchor.root) {
                for (p, d) in node.knobs(self) {
                    let distance = (0..3)
                        .map(|i| (p[i] as f64 / 2. - point[i]).powi(2))
                        .sum::<f64>();
                    for &(q, e) in &ports {
                        if add(d, e) != [0; 3] {
                            continue;
                        }
                        let diff = sub(p, q);
                        if diff.iter().any(|v| v % 2 != 0) {
                            continue;
                        }
                        let pos = diff.map(|v| v / 2);
                        if pos.iter().any(|v| !(-256..=256).contains(v)) {
                            continue;
                        }
                        let center = (0..3)
                            .map(|i| {
                                ((pos[i] as f64 + (lo[i] + hi[i]) as f64 / 2.) - point[i]).powi(2)
                            })
                            .sum::<f64>();
                        let score = distance + center * 0.05;
                        candidates
                            .entry(pos)
                            .and_modify(|s| *s = s.min(score))
                            .or_insert(score);
                    }
                }
            }
            let mut options: Vec<_> = candidates.into_iter().collect();
            options.sort_by(|(p, a), (q, b)| a.total_cmp(b).then(p.cmp(q)));
            part.position = options
                .into_iter()
                .map(|(p, _)| p)
                .find(|p| drag::cells((add(*p, lo), add(*p, hi))).all(|c| !occupied.contains(&c)))
                .context("No free matching ports. Rotate or choose another block.")?;
        }
        let mut spec = req["part"].clone();
        spec["position"] = json!(part.position);
        let mut copy = graph.clone();
        let error = self
            .place(&mut copy, json!([spec]))
            .err()
            .map(|e| e.to_string());
        Ok(
            json!({"position":part.position,"lo":add(part.position,lo),"hi":add(part.position,hi),"error":error}),
        )
    }

    pub fn inspect(&self, graph: &Graph, offset: usize) -> V {
        let rows:Vec<_>=graph.roots().skip(offset).take(50).map(|i|{
            let n=&graph.nodes[i];
            json!({"id":i,"block":self.map.get(&n.g).map(|k|&k.name),"guid":n.g,"position":n.p,"rotation":n.r.map(|v|v*90),"bounds":n.bounds(self)})
        }).collect();
        json!({"total":graph.roots().count(),"offset":offset,"blocks":rows})
    }

    pub fn choices(&self) -> V {
        let mut list: Vec<_> = self.map.values().filter(|k| k.template.is_some()).collect();
        list.sort_by_key(|k| (&k.name, &k.guid));
        V::Array(
            list.into_iter()
                .map(|k| json!({"id":k.guid,"name":k.name,"cost":k.complexity,"warning":k.warning()}))
                .collect(),
        )
    }

    pub fn thumbnail(&self, graph: &Graph) -> Result<Vec<u8>> {
        let mut pixels = vec![];
        for i in graph.roots() {
            let n = &graph.nodes[i];
            let color = n.msg.sub(6)?.sub(25)?.int(1);
            let paint = self
                .palette
                .get(color.saturating_sub(1) as usize)
                .and_then(V::as_str)
                .unwrap_or("#999999");
            let rgb = u32::from_str_radix(paint.trim_start_matches('#'), 16).unwrap_or(0x808080);
            pixels.extend(drag::cells(n.bounds(self)).map(|cell| (cell, rgb)));
        }
        Ok(preview(pixels))
    }

    // Work on a private graph so a failed multi-block request cannot modify the document.
    pub fn place(&self, graph: &mut Graph, blocks: V) -> Result<usize> {
        let parts: Vec<Part> = serde_json::from_value(blocks)?;
        ensure!((1..=700).contains(&parts.len()), "Provide 1 to 700 blocks");
        let old = graph.nodes.len();
        let base = graph.roots().count();
        let mut cost = 0;
        let mut occupied = HashMap::new();

        let mut owners = vec![0; old];
        for (i, root) in graph.roots().enumerate() {
            let n = &graph.nodes[root];
            cost += self
                .map
                .get(&n.g)
                .map_or(1, |k| k.complexity.max(0) as usize);
            for cell in drag::cells(n.bounds(self)) {
                occupied.insert(cell, i);
            }
            owners[root] = i;
        }
        for (i, n) in graph.nodes.iter().enumerate() {
            owners[i] = owners[n.root];
        }
        let mut next = graph.clone();
        for (i, p) in parts.iter().enumerate() {
            let i = base + i;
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
            let start = next.nodes.len();
            let m = mat(p.rotation.map(|v| v / 90));
            for mut n in template.nodes {
                let idx = next.nodes.len();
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
                    for cell in drag::cells(n.bounds(self)) {
                        if let Some(j) = occupied.insert(cell, i) {
                            bail!("Blocks {j} and {i} overlap at {cell:?}")
                        }
                    }
                }
                owners.push(i);
                next.nodes.push(n);
            }
            next.edges.extend(
                template
                    .edges
                    .into_iter()
                    .map(|(a, b)| (start + a, start + b)),
            );
        }
        // Match coincident, opposing ports. A moving subpart belongs to its parent assembly.
        let mut ports: HashMap<(P, P), Vec<usize>> = HashMap::new();
        let mut linked = HashSet::new();
        let mut adjacent = vec![vec![]; base + parts.len()];
        for (i, n) in next.nodes.iter().enumerate() {
            for (pos, d) in n.knobs(self) {
                if i >= old
                    && let Some(js) = ports.get(&(pos, d.map(|x| -x)))
                {
                    for &j in js {
                        let (a, b) = (owners[i], owners[j]);
                        if a != b && linked.insert((j, i)) {
                            next.edges.push((j, i));
                            adjacent[a].push(b);
                            adjacent[b].push(a);
                        }
                    }
                }
                ports.entry((pos, d)).or_default().push(i);
            }
        }
        let mut stack: Vec<_> = (0..base.max(1)).collect();
        let mut seen = HashSet::new();
        while let Some(i) = stack.pop() {
            if seen.insert(i) {
                stack.extend(adjacent[i].iter().copied())
            }
        }
        let loose: Vec<_> = (base..base + parts.len())
            .filter(|i| !seen.contains(i))
            .take(15)
            .collect();
        ensure!(
            loose.is_empty(),
            "No attachment path to the build for indices {loose:?}. Align opposing ports."
        );
        next.bounds(self);
        next.top.del(10);
        *graph = next;
        Ok(cost)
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
