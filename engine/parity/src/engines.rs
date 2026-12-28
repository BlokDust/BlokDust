//! Two engines driven alike: whatever one is told the other is told, and everything either can say
//! is compared.
#![allow(unsafe_code)]
use crate::library::{Api, Host};
use blokdust_engine::BlockType;
use blokdust_engine::generated::MAX_PARAMS;

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub kind: i32,
    pub id: u32,
    pub block_type: i32,
    pub x: f64,
    pub y: f64,
    pub param: i32,
    pub value: f64,
    pub at: f64,
}

/// A sample both engines play, kept until the process ends.
#[derive(Clone, Copy)]
pub struct Clip {
    pub left: &'static [f32],
    pub right: Option<&'static [f32]>,
    pub rate: f64,
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let channels = if self.right.is_some() { 2 } else { 1 };
        write!(f, "{channels} × {} at {}", self.left.len(), self.rate)
    }
}

/// Everything an engine can be told.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    Push(Order),
    PushStage(u32, Order),
    Apply(Order),
    Attach(u32, u32, Option<Clip>),
    Preview(Option<Clip>),
    PreviewReady(u32, bool),
    View(u32),
    /// Frames, and where a test sine into the engine has got to.
    Render(i32, Option<i64>),
}

pub struct Pair {
    pub sides: [(Api, *mut Host); 2],
    rate: i32,
}

impl Drop for Pair {
    fn drop(&mut self) {
        for (api, host) in self.sides {
            // SAFETY: made in `new` and used no more.
            unsafe { (api.destroy)(host) };
        }
    }
}

fn same(name: &str, [a, b]: [Vec<f32>; 2]) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!("{name}: {} and {} values", a.len(), b.len()));
    }
    let equal = |x: f32, y: f32| x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan());
    match a.iter().zip(&b).position(|(&x, &y)| !equal(x, y)) {
        Some(at) => Err(format!("{name}[{at}]: {:?} and {:?}", a[at], b[at])),
        None => Ok(()),
    }
}

impl Pair {
    pub fn new(apis: [Api; 2], sample_rate: i32, seed: u64) -> Self {
        let make = |api: Api| {
            // SAFETY: any rate and seed make an engine.
            (api, unsafe { (api.create)(sample_rate, seed as u32, (seed >> 32) as u32) })
        };
        Self { sides: apis.map(make), rate: sample_rate }
    }

    /// Tells both, and compares what follows.
    pub fn take(&self, step: Step) -> Result<(), String> {
        match step {
            Step::Push(order) => return self.push(order),
            Step::PushStage(stage, order) => return self.push_stage(stage, order),
            Step::Apply(order) => self.apply(order),
            Step::Attach(stage, id, clip) => return self.attach(stage, id, clip),
            Step::Preview(clip) => self.play_preview(clip),
            Step::PreviewReady(frames, complete) => self.preview_ready(frames, complete),
            Step::View(stage) => self.view(stage),
            Step::Render(frames, input) => {
                return self.render(frames, input.map(|at| (at, self.rate)));
            }
        }
        Ok(())
    }

    /// Both answers, which must agree.
    pub fn both<T: PartialEq + std::fmt::Debug>(
        &self,
        name: &str,
        ask: impl Fn(&Api, *mut Host) -> T,
    ) -> Result<T, String> {
        let [a, b] = self.sides.map(|(api, host)| ask(&api, host));
        if a == b { Ok(a) } else { Err(format!("{name}: {a:?} and {b:?}")) }
    }

    pub fn push(&self, o: Order) -> Result<(), String> {
        // SAFETY: live hosts; `Order`s name real kinds and types.
        self.both("push", |api, host| unsafe {
            (api.push)(host, o.kind, o.id, o.block_type, o.x, o.y, o.param, o.value, o.at)
        })?;
        Ok(())
    }

    fn push_stage(&self, stage: u32, o: Order) -> Result<(), String> {
        // SAFETY: as `push`.
        self.both("push into a Stage", |api, host| unsafe {
            (api.push_stage)(
                host,
                stage,
                o.kind,
                o.id,
                o.block_type,
                o.x,
                o.y,
                o.param,
                o.value,
                o.at,
            )
        })?;
        Ok(())
    }

    fn apply(&self, o: Order) {
        for (api, host) in self.sides {
            // SAFETY: as `push`.
            unsafe {
                (api.apply_now)(host, o.kind, o.id, o.block_type, o.x, o.y, o.param, o.value);
            }
        }
    }

    fn attach(&self, stage: u32, id: u32, clip: Option<Clip>) -> Result<(), String> {
        let null = std::ptr::null();
        let (left, right, frames, rate) = clip.map_or((null, null, 0, 48000.0), |clip| {
            let right = clip.right.map_or(null, <[f32]>::as_ptr);
            (clip.left.as_ptr(), right, clip.left.len() as u32, clip.rate)
        });
        // SAFETY: clips live as long as the process.
        self.both("attach a sample", |api, host| unsafe {
            if stage == 0 {
                (api.attach_sample)(host, id, left, right, frames, rate)
            } else {
                (api.attach_sample_stage)(host, stage, id, left, right, frames, rate)
            }
        })?;
        Ok(())
    }

    fn play_preview(&self, clip: Option<Clip>) {
        for (api, host) in self.sides {
            // SAFETY: as `attach`.
            unsafe {
                match clip {
                    None => (api.preview_stop)(host),
                    Some(Clip { left, right, rate }) => {
                        let right = right.unwrap_or(left).as_ptr();
                        (api.preview_play)(host, left.as_ptr(), right, left.len() as u32, rate);
                    }
                }
            }
        }
    }

    fn preview_ready(&self, frames: u32, complete: bool) {
        for (api, host) in self.sides {
            // SAFETY: a live host; the clip was whole before it played.
            unsafe { (api.preview_ready)(host, frames, complete.into()) };
        }
    }

    fn view(&self, stage: u32) {
        for (api, host) in self.sides {
            // SAFETY: a live host.
            unsafe { (api.view)(host, stage) };
        }
    }

    /// Renders and compares the audio and the events.
    fn render(&self, frames: i32, input: Option<(i64, i32)>) -> Result<(), String> {
        for (api, host) in self.sides {
            // SAFETY: a live host.
            unsafe {
                if let Some((at, rate)) = input {
                    (api.fill_test_sine)(host, at as f64, frames, rate, 440.0, 0.25);
                    (api.process_input)(host, frames);
                } else {
                    (api.process)(host, frames);
                }
                (api.preview_mix)(host, frames);
            }
        }
        self.floats("left", |_, _| frames, |api| api.left, 1)?;
        self.floats("right", |_, _| frames, |api| api.right, 1)?;
        // SAFETY: a live host.
        let count = self.both("events", |api, host| unsafe { (api.event_count)(host) })?;
        for index in 0..count {
            self.both(&format!("event {index}"), |api, host| {
                // SAFETY: `index` is below the count.
                [0, 1, 2, 3, 4].map(|field| unsafe { (api.event_field)(host, index, field) })
            })?;
        }
        for (api, host) in self.sides {
            // SAFETY: a live host.
            unsafe { (api.clear_events)(host) };
        }
        Ok(())
    }

    fn floats(
        &self,
        name: &str,
        count: impl Fn(&Api, *mut Host) -> i32,
        buffer: impl Fn(&Api) -> unsafe extern "C" fn(*mut Host) -> *const f32,
        width: usize,
    ) -> Result<(), String> {
        same(
            name,
            self.sides.map(|(api, host)| {
                let length = count(&api, host) as usize * width;
                // SAFETY: the engine just said its buffer holds that many entries.
                unsafe { std::slice::from_raw_parts(buffer(&api)(host), length) }.to_vec()
            }),
        )
    }

    fn ids(
        &self,
        name: &str,
        count: impl Fn(&Api, *mut Host) -> i32,
        buffer: impl Fn(&Api) -> unsafe extern "C" fn(*mut Host) -> *const u32,
        width: usize,
    ) -> Result<(), String> {
        self.both(name, |api, host| {
            let length = count(api, host) as usize * width;
            // SAFETY: as `floats`.
            unsafe { std::slice::from_raw_parts(buffer(api)(host), length) }.to_vec()
        })?;
        Ok(())
    }

    /// Everything the UI draws, and every param of `blocks`.
    pub fn compare_state(&self, blocks: impl Iterator<Item = u32>) -> Result<(), String> {
        // SAFETY: live hosts, throughout.
        unsafe {
            self.floats("particles", |api, h| (api.pack_particles)(h), |api| api.particles, 3)?;
            self.floats("beams", |api, h| (api.pack_beams)(h), |api| api.beams, 4)?;
            self.floats("playheads", |api, h| (api.pack_playheads)(h), |api| api.playheads, 2)?;
            self.floats("monitors", |api, h| (api.pack_monitors)(h), |api| api.monitors, 5)?;
            self.ids("connections", |api, h| (api.pack_connections)(h), |api| api.pairs, 2)?;
            self.ids("powered", |api, h| (api.pack_powered)(h), |api| api.powered, 1)?;
            self.both("preview", |api, h| {
                ((api.preview_state)(h), (api.preview_seconds)(h).to_bits())
            })?;
            for id in blocks {
                self.both(&format!("gate of {id}"), |api, h| (api.block_gate)(h, id))?;
                self.both(&format!("params of {id}"), |api, h| {
                    std::array::from_fn::<_, MAX_PARAMS, _>(|i| {
                        (api.block_param)(h, id, i as i32).to_bits()
                    })
                })?;
            }
        }
        Ok(())
    }
}

/// The pictures of built-in sounds, which need no engine.
pub fn compare_pictures(apis: [Api; 2]) -> Result<(), String> {
    const POINTS: usize = 2048;
    let tables = blokdust_engine::dsp::TableBank::names().len() as i32;
    for rate in [22050, 44100, 48000, 96000] {
        let responses = apis.map(|api| {
            let mut channels = [vec![0.0; rate], vec![0.0; rate]];
            let [left, right] = &mut channels;
            // SAFETY: both hold `rate` frames.
            unsafe {
                (api.default_impulse)(
                    left.as_mut_ptr(),
                    right.as_mut_ptr(),
                    rate as i32,
                    rate as i32,
                );
            }
            channels.concat()
        });
        same("the built-in impulse", responses)?;
    }
    for table in 0..tables {
        for step in 0..=8 {
            let position = f64::from(step) / 8.0;
            let pictures = apis.map(|api| {
                let mut out = vec![0.0; POINTS];
                // SAFETY: `out` holds `POINTS`.
                unsafe {
                    (api.table_picture)(out.as_mut_ptr(), table, position, POINTS as i32, 2.0);
                    out.push((api.table_period)(table) as f32);
                }
                out
            });
            same(&format!("table {table} at {position}"), pictures)?;
        }
    }
    Ok(())
}

/// By their place in the catalogue.
pub fn type_index(block_type: BlockType) -> i32 {
    block_type as i32
}
