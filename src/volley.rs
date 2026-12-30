use super::*;

// Installed Trailmakers CannonBlockTweaks, seconds. Excludes automatic bursts.
pub const PROFILES: &str = include_str!("../Data/weapons.json");
const HZ: f64 = 60.;
#[derive(Deserialize)]
struct Profile {
    interval: f64,
    clip: u32,
    insert: f64,
    reload: f64,
    #[serde(default)]
    margin: f64,
}

impl Profile {
    fn cadence(&self) -> f64 {
        if self.clip == 1 {
            self.interval.max(self.reload + self.insert)
        } else {
            self.interval
        }
    }
}
impl Graph {
    pub fn volley(&self, v: &V) -> Result<V> {
        let ids: Vec<usize> = serde_json::from_value(v["ids"].clone())?;
        let n = ids.len();
        ensure!(
            n >= 2 && n <= self.nodes.len() && ids.iter().collect::<HashSet<_>>().len() == n,
            "Select at least two distinct weapons."
        );
        if v["pace"] == "hold" {
            ensure!(
                ids.iter()
                    .all(|&i| self.nodes.get(i).is_some_and(|b| b.root == i)),
                "Unknown weapon."
            );
            if matches!(v["spacing"].as_str(), Some("cycle" | "shot")) {
                let profiles: HashMap<String, Profile> = serde_json::from_str(PROFILES)?;
                let mut counts = HashMap::new();
                for &id in &ids {
                    *counts.entry(&self.nodes[id].g).or_insert(0usize) += 1;
                }
                let mut seen = HashMap::new();
                let mut phases = Vec::new();
                let mut gaps = Vec::new();
                let mut offsets = HashMap::new();
                for &id in &ids {
                    let g = &self.nodes[id].g;
                    let p = profiles
                        .get(g)
                        .context("No firing interval for this type. Choose manual spacing.")?;
                    let gap = p.cadence()
                        / if v["spacing"] == "cycle" {
                            counts[g] as f64
                        } else {
                            1.
                        };
                    // Offset the first gun of each type within its own first gap.
                    let rank = offsets.len();
                    let offset = *offsets
                        .entry(g)
                        .or_insert(rank as f64 / counts.len() as f64);
                    let index = seen.entry(g).or_insert(0usize);
                    let start = (*index as f64 + offset) * gap;
                    ensure!(
                        start <= 60.,
                        "Last start exceeds 60 seconds. Use one cycle or select fewer weapons."
                    );
                    phases.push(start);
                    gaps.push(gap);
                    *index += 1;
                }
                return Ok(json!({"phases":phases,"gaps":gaps,"hz":1,"active":0,"period":0}));
            }
            let gap = v["gap"]
                .as_f64()
                .filter(|x| *x > 0.)
                .context("Enter a positive gap in seconds.")?;
            ensure!(
                gap * (n - 1) as f64 <= 60.,
                "Last start exceeds 60 seconds. Reduce the gap."
            );
            // Preserve fractional seconds without quantizing to estimated game ticks.
            let phases: Vec<_> = (0..n).map(|i| i as f64 * gap).collect();
            return Ok(json!({"phases":phases,"hz":1,"active":0,"period":0}));
        }
        let first = self.nodes.get(ids[0]).context("Unknown weapon")?;
        ensure!(
            ids.iter().all(|&i| self
                .nodes
                .get(i)
                .is_some_and(|b| b.root == i && b.g == first.g)),
            "Select weapons of one type."
        );
        let profiles: HashMap<String, Profile> = serde_json::from_str(PROFILES)?;
        let p = profiles
            .get(&first.g)
            .context("No timing preset for this block.")?;
        let native = p.cadence();
        let target = match v["pace"].as_str() {
            Some("auto") => 0.,
            Some("double") => native / 2.,
            Some("custom") => v["gap"]
                .as_f64()
                .filter(|x| *x > 0. && *x <= 60.)
                .context("Enter a gap above 0 and up to 60 seconds.")?,
            _ => bail!("Choose a firing rate."),
        };
        // Leave the pulse off for the full recovery interval plus a configurable
        // allowance for weapons that drain when pulsed at the refill boundary.
        let margin = match v.get("margin") {
            None => p.margin,
            Some(x) => x
                .as_f64()
                .filter(|n| (0.0..=10.0).contains(n))
                .context("Extra recovery must be between 0 and 10 seconds.")?,
        };
        let recovery = p.interval.max(p.reload + p.insert) + margin;
        // One active tick, then enough idle time to replenish one round.
        // Use a shared period and round each phase independently to avoid cumulative drift.
        let minimum = ((recovery * HZ - 1e-8).ceil() as usize + 1).max(n);
        let requested = (target * HZ * n as f64 - 1e-8).ceil() as usize;
        let ticks = minimum.max(requested);
        ensure!(
            ticks <= 3600,
            "Loop exceeds 60 seconds. Choose a shorter gap."
        );
        let phases: Vec<_> = (0..n).map(|i| (i * ticks + n / 2) / n).collect();
        Ok(
            json!({"phases":phases,"period":ticks,"hz":HZ,"active":1,"limited":target>0. && requested<minimum}),
        )
    }
    pub(super) fn apply_volley(&mut self, v: &V, ids: &[usize]) -> Result<()> {
        let plan = self.volley(v)?;
        let seconds = |t: &V| t.as_f64().unwrap() as f32 / plan["hz"].as_f64().unwrap() as f32;
        let pulse = seconds(&plan["active"]);
        for (i, &id) in ids.iter().enumerate() {
            let b = &mut self.nodes[id];
            let mut s = b.msg.sub(6)?;
            s.real(7, seconds(&plan["phases"][i]));
            s.real(8, pulse);
            s.real(11, seconds(&plan["period"]) - pulse);
            b.msg.msg(6, &s);
        }
        Ok(())
    }
}

#[test]
fn staggered_blaster_recovery() -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let catalog = Catalog::load();
    let kind = catalog.map.values().find(|k| k.name == "Blaster").unwrap();
    let template = Msg::read(&STANDARD.decode(kind.template.as_ref().unwrap())?)?;
    let mut graph = Graph::parse(template)?;
    for i in 1..14 {
        let mut node = graph.nodes[0].clone();
        node.root = i;
        node.msg.num(5, i as i32);
        node.shift([i as i32 * 8, 0, 0], node.r)?;
        graph.nodes.push(node);
    }
    let ids: Vec<_> = (0..14).collect();
    graph.edit(&catalog, &json!({"op":"volley","ids":ids,"pace":"auto"}))?;
    let reopened = Graph::parse(graph.raw())?;
    for (i, node) in reopened.nodes.iter().enumerate() {
        let settings = node.msg.sub(6)?;
        for (key, ticks) in [(7, i * 2), (8, 1), (11, 27)] {
            assert!((settings.float(key).unwrap() * 60. - ticks as f32).abs() < 0.001);
        }
    }
    Ok(())
}
