//! Render times of both engines on the same patches, taking turns so the machine treats them alike.
#![allow(unsafe_code)]
use crate::engines::{Order, Pair, Step, type_index};
use crate::library::{Api, Host};
use blokdust_engine::BlockType::{self, *};
use blokdust_engine::{CommandKind, param};
use std::time::Instant;

const RATE: i32 = 48000;
const SECONDS: i32 = 4;
const BLOCK: i32 = 128;
/// Blocks timed at a stretch.
const SLICE: i32 = 75;
const RUNS: usize = 9;

/// Blocks far enough apart that groups never meet.
struct Scene {
    name: String,
    orders: Vec<Order>,
    next_id: u32,
}

impl Scene {
    fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), orders: Vec::new(), next_id: 1 }
    }

    fn order(kind: CommandKind) -> Order {
        let kind = kind as i32;
        Order { kind, id: 0, block_type: 0, x: 0.0, y: 0.0, param: 0, value: 0.0, at: -1.0 }
    }

    fn add(&mut self, block_type: BlockType, x: f64, y: f64, params: &[(usize, f64)]) {
        let id = self.next_id;
        self.next_id += 1;
        let block_type = type_index(block_type);
        self.orders.push(Order { id, block_type, x, y, ..Self::order(CommandKind::AddBlock) });
        for &(index, value) in params {
            let param = index as i32;
            self.orders.push(Order { id, param, value, ..Self::order(CommandKind::SetParam) });
        }
    }

    fn groups(name: &str, count: usize, group: impl Fn(&mut Self, f64, f64)) -> Self {
        let mut scene = Self::new(format!("{name}-{count}"));
        let columns = (count as f64).sqrt().ceil() as usize;
        for i in 0..count {
            let (x, y) = ((i % columns) as f64 * 16.0, (i / columns) as f64 * 16.0);
            group(&mut scene, x, y);
        }
        scene
    }
}

const SAW: (usize, f64) = (param::source_tone::WAVEFORM, 3.0);

fn scenes() -> Vec<Scene> {
    let powered = |source: BlockType, params: &'static [(usize, f64)]| {
        move |scene: &mut Scene, x: f64, y: f64| {
            scene.add(PowerPower, x - 2.0, y, &[]);
            scene.add(source, x, y, params);
        }
    };
    let mut scenes = vec![
        Scene::new("empty"),
        Scene::groups("tone", 8, powered(SourceTone, &[SAW])),
        Scene::groups("tone", 64, powered(SourceTone, &[SAW])),
        Scene::groups("wavetable", 16, powered(SourceWavetable, &[])),
        Scene::groups("noise", 16, powered(SourceNoise, &[])),
        Scene::groups("idle-tone", 64, |scene, x, y| scene.add(SourceTone, x, y, &[])),
        Scene::groups("particles", 32, |scene, x, y| {
            use param::power_emitter::{RATE, SELF_POWERED_MODE};
            scene.add(PowerEmitter, x - 5.0, y, &[(SELF_POWERED_MODE, 1.0), (RATE, 2.0)]);
            scene.add(SourceTone, x, y, &[]);
        }),
        Scene::groups("lasers", 32, |scene, x, y| {
            use param::power_laser::{ROTATE, SELF_POWERED_MODE};
            scene.add(PowerLaser, x - 5.0, y, &[(SELF_POWERED_MODE, 1.0), (ROTATE, 50.0)]);
            scene.add(PowerPrism, x - 2.0, y, &[]);
            scene.add(SourceTone, x, y, &[]);
        }),
    ];
    let effects = BlockType::ALL.into_iter().filter(|effect| {
        effect.info().kind == blokdust_engine::BlockKind::PostEffect && *effect != FxEnvelope
    });
    for effect in effects.chain([FxVibrato]) {
        let name = effect.info().id;
        let count = if effect == FxConvolver { 4 } else { 8 };
        scenes.push(Scene::groups(name, count, move |scene, x, y| {
            scene.add(PowerPower, x - 2.0, y, &[]);
            scene.add(SourceTone, x, y, &[SAW]);
            scene.add(effect, x + 2.0, y, &[]);
        }));
    }
    scenes
}

fn seconds(api: &Api, host: *mut Host) -> f64 {
    let start = Instant::now();
    for _ in 0..SLICE {
        // SAFETY: a live host.
        unsafe {
            (api.process)(host, BLOCK);
            (api.clear_events)(host);
        }
    }
    start.elapsed().as_secs_f64()
}

/// Microseconds a block of audio takes each engine: the best time of every slice of the render, so
/// one interruption spoils one slice.
fn time(apis: [Api; 2], scene: &Scene) -> Result<[f64; 2], String> {
    let slices = (SECONDS * RATE / BLOCK / SLICE) as usize;
    let mut best = vec![[f64::INFINITY; 2]; slices];
    for _ in 0..RUNS {
        let pair = Pair::new(apis, RATE, 1);
        for &order in &scene.orders {
            pair.take(Step::Push(order))?;
        }
        for slice in &mut best {
            for (best, (api, host)) in slice.iter_mut().zip(pair.sides) {
                *best = best.min(seconds(&api, host));
            }
        }
    }
    let blocks = f64::from(SLICE) * slices as f64;
    Ok([0, 1].map(|side| best.iter().map(|slice| slice[side]).sum::<f64>() * 1e6 / blocks))
}

/// `only`: the scenes whose names contain it.
pub fn run(apis: [Api; 2], only: &str) -> Result<(), String> {
    let mut rows = Vec::new();
    let mut total = [0.0; 2];
    for scene in scenes().iter().filter(|scene| scene.name.contains(only)) {
        let [reference, candidate] = time(apis, scene)?;
        total[0] += reference;
        total[1] += candidate;
        let round = |x: f64| (x * 100.0).round() / 100.0;
        let ratio = round(candidate / reference);
        eprintln!("{:24} {reference:9.2} {candidate:9.2}  {ratio:.2}", scene.name);
        rows.push(serde_json::json!({
            "scene": scene.name,
            "referenceMicroseconds": round(reference),
            "candidateMicroseconds": round(candidate),
            "ratio": ratio,
        }));
    }
    let ratio = total[1] / total[0];
    println!("{}", serde_json::json!({ "block": BLOCK, "ratio": ratio, "scenes": rows }));
    Ok(())
}
