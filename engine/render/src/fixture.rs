//! `{"render": {"seconds", "sampleRate"}, "patch", "script", "midi", "samples", "input"}`, or a
//! patch alone.
use crate::wav;
use blokdust_engine::host_audio::HostAudio;
use blokdust_engine::stages::EngineTree;
use blokdust_engine::{EngineConfig, SampleBuffer, test_signal};
use blokdust_patch::{Loaded, json};
use serde_json::Value;

pub struct Fixture {
    pub root: Value,
    pub sample_rate: i32,
    pub seconds: f64,
    pub frames: usize,
}

impl Fixture {
    pub fn read(path: &str) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        let root: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let render = &root["render"];
        let sample_rate = json::integer_or(render, "sampleRate", 48000)? as i32;
        let seconds = json::number_or(render, "seconds", 5.0)?;
        let frames = (seconds * f64::from(sample_rate)).round() as usize;
        Ok(Self { root, sample_rate, seconds, frames })
    }

    pub fn load(&self) -> Result<(EngineTree, Loaded), String> {
        let mut loaded = blokdust_patch::load(self.root.get("patch").unwrap_or(&self.root))?;
        if let Some(script) = self.root.get("script") {
            blokdust_patch::load_script(script, &mut loaded)?;
        }
        let mut engines = EngineTree::new(EngineConfig {
            sample_rate: self.sample_rate,
            seed: loaded.seed,
            ..EngineConfig::default()
        })
        .map_err(|_| "out of memory")?;
        for &command in &loaded.commands {
            if !engines.sender().push(command) {
                return Err("command queue full".into());
            }
        }
        blokdust_patch::fill_stages(&mut engines, &loaded).map_err(|_| "out of memory")?;
        Ok((engines, loaded))
    }

    /// `samples`: `[{"block", "wav", "stage"?}]`, attached before the first block as a host does
    /// once it has a patch's files. With `stage`, the block is inside that Stage.
    pub fn attach_samples(&self, engines: &mut EngineTree, loaded: &Loaded) -> Result<(), String> {
        let Some(samples) = self.root.get("samples") else { return Ok(()) };
        engines.root().prime();
        for sample in samples.as_array().into_iter().flatten() {
            let path = json::text_or(sample, "wav", "")?;
            let file = std::fs::read(path).ok().and_then(|bytes| wav::read(&bytes));
            let file = file.ok_or_else(|| format!("cannot read {path}"))?;
            let stage = json::text_or(sample, "stage", "")?;
            let (engine, ids) = if stage.is_empty() {
                (engines.root(), &loaded.ids)
            } else {
                let id = loaded.ids.get(stage).copied().unwrap_or(0);
                let inner = loaded.stages.iter().find(|(block, _)| *block == id);
                inner
                    .and_then(|(_, inner)| Some((engines.stage(id).ok()??.0, &inner.ids)))
                    .ok_or_else(|| format!("no Stage {stage} with a world"))?
            };
            engine.prime();
            let name = json::text_or(sample, "block", "")?;
            let id = *ids.get(name).ok_or_else(|| format!("no block {name}"))?;
            let [left, right] = [file.left, file.right].map(lend);
            let buffer = SampleBuffer { left, right, sample_rate: file.rate };
            if !engine.attach_sample(id, &buffer) {
                return Err(format!("attach failed for {name}"));
            }
        }
        Ok(())
    }

    /// `input`: `{"type": "sine", "frequency", "gain"}`, for Audio In.
    pub fn input(&self) -> Result<Vec<f32>, String> {
        let Some(input) = self.root.get("input").filter(|input| input.is_object()) else {
            return Ok(Vec::new());
        };
        let frequency = json::number_or(input, "frequency", 440.0)?;
        let gain = json::number_or(input, "gain", 0.25)?;
        let sine = |i: usize| test_signal::sine(i as i64, self.sample_rate, frequency, gain);
        Ok((0..self.frames).map(sine).collect())
    }
}

/// For the rest of the run, which ends with the render.
#[allow(unsafe_code)]
fn lend(samples: Vec<f32>) -> HostAudio {
    if samples.is_empty() {
        return HostAudio::EMPTY;
    }
    let samples = samples.leak();
    // SAFETY: leaked, so they stay valid and unchanged.
    unsafe { HostAudio::new(samples.as_ptr(), samples.len()) }
}
