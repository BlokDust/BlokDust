//! Patch v2 JSON to engine commands (SPEC-PATCH-FORMAT-V2). web/src/patch/loadPatch.ts is the
//! website's; golden tests keep the two in step. Never on the audio thread.
pub mod json;
mod script;

pub use script::load_script;

use blokdust_engine::memory::OutOfMemory;
use blokdust_engine::stages::EngineTree;
use blokdust_engine::{BlockId, BlockType, Command, CommandKind};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Loaded {
    pub seed: u64,
    pub commands: Vec<Command>,
    /// Patch block id to engine id: 1 onwards, in patch order.
    pub ids: BTreeMap<String, BlockId>,
    /// Each Stage block and what is inside it (R7).
    pub stages: Vec<(BlockId, Self)>,
    /// What was dropped to load the rest (R3).
    pub warnings: Vec<String>,
    /// LFO targets, "<block id>:<param key>", until every block is known.
    targets: Vec<(BlockId, String)>,
}

impl Default for Loaded {
    fn default() -> Self {
        Self {
            seed: 1,
            commands: Vec::new(),
            ids: BTreeMap::new(),
            stages: Vec::new(),
            warnings: Vec::new(),
            targets: Vec::new(),
        }
    }
}

pub(crate) fn param_index(block_type: BlockType, key: &str) -> Option<usize> {
    block_type.info().params.iter().position(|param| param.key == key)
}

/// A param list's entries. Anything but an object is wrong; its parts are dropped by name.
fn entries(params: &Value) -> Vec<(String, &Value)> {
    match params {
        Value::Null => Vec::new(),
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
        Value::Array(list) => {
            list.iter().enumerate().map(|(i, value)| (i.to_string(), value)).collect()
        }
        other => vec![(String::new(), other)],
    }
}

impl Loaded {
    pub(crate) fn add_block(&mut self, block: &Value, at: i64) -> Result<(), String> {
        let (Some(key), Some(type_id)) = (block.get("id"), block.get("type")) else {
            return Err("block needs id and type".into());
        };
        let key = json::text(key)?;
        let block_type = BlockType::find(json::text(type_id)?)
            .ok_or_else(|| format!("unknown block type {type_id}"))?;
        if self.ids.contains_key(key) {
            return Err(format!("duplicate block id {key}"));
        }
        let id = self.ids.len() as BlockId + 1;
        self.ids.insert(key.into(), id);
        let (x, y) = (json::number_or(block, "x", 0.0)?, json::number_or(block, "y", 0.0)?);
        self.commands.push(Command::add(id, block_type, x, y).at(at));
        let Some(params) = block.get("params") else { return Ok(()) };
        for (name, value) in entries(params) {
            let Some(index) = param_index(block_type, &name) else {
                self.warnings.push(format!("unknown param {name} on {key}"));
                continue;
            };
            match name.as_str() {
                // This session's engine ids, never read from a file (AUDIO-0003).
                "targetBlock" | "targetParam" => {}
                "target" => self.targets.extend(value.as_str().map(|text| (id, text.into()))),
                _ => {
                    let value = json::param_value(value);
                    let set = value.map(|value| Command::set_param(id, index, value).at(at));
                    self.commands.extend(set);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn type_of(&self, id: BlockId) -> Option<BlockType> {
        let mut commands = self.commands.iter().rev();
        let added = commands.find(|c| c.kind == CommandKind::AddBlock && c.id == id);
        added.map(|command| command.block_type)
    }

    /// Unknown blocks and params are skipped: their LFO idles.
    fn resolve_targets(&mut self) {
        for (id, text) in std::mem::take(&mut self.targets) {
            let resolved = text.rsplit_once(':').and_then(|(block, param)| {
                let target = *self.ids.get(block)?;
                let own = self.type_of(id)?;
                let (block_param, param_param) =
                    (param_index(own, "targetBlock")?, param_index(own, "targetParam")?);
                let index = param_index(self.type_of(target)?, param)?;
                Some([
                    Command::set_param(id, block_param, target.into()),
                    Command::set_param(id, param_param, index as f64),
                ])
            });
            self.commands.extend(resolved.into_iter().flatten());
        }
    }

    /// R7: one level only (SCOPE-0006), so a Stage inside a Stage stays empty. Of a Stage's entries
    /// the first wins: a crafted file could otherwise ask for a world each.
    fn load_stages(&mut self, patch: &Value) -> Result<(), String> {
        for entry in patch.get("macros").and_then(Value::as_array).into_iter().flatten() {
            let block = entry.get("block").and_then(Value::as_str);
            let blocks = entry.get("blocks").filter(|blocks| blocks.is_array());
            let (Some(block), Some(blocks)) = (block, blocks) else { continue };
            let Some(&stage) = self.ids.get(block) else { continue };
            if self.stages.iter().any(|&(id, _)| id == stage) {
                continue;
            }
            let mut inner = Self::default();
            inner.load_blocks(blocks)?;
            inner.replay_connections(entry);
            self.stages.push((stage, inner));
        }
        Ok(())
    }

    fn load_blocks(&mut self, blocks: &Value) -> Result<(), String> {
        for block in blocks.as_array().into_iter().flatten() {
            self.add_block(block, -1)?;
        }
        self.resolve_targets();
        Ok(())
    }

    /// The order pairs connected in, oldest first (R4, R4a); by default, block order.
    fn replay_connections(&mut self, patch: &Value) {
        for pair in patch.get("connectionOrder").and_then(Value::as_array).into_iter().flatten() {
            let Some([a, b]) = pair.as_array().map(Vec::as_slice) else { continue };
            let known = |id: &Value| self.ids.get(id.as_str()?).copied();
            if let (Some(a), Some(b)) = (known(a), known(b)) {
                self.commands.push(Command::relink(a, b));
            }
        }
    }
}

/// The commands that build `patch`, or why it cannot be read.
pub fn load(patch: &Value) -> Result<Loaded, String> {
    let blocks = patch.get("blocks").filter(|blocks| blocks.is_array());
    let blocks = blocks.ok_or("patch needs a blocks array")?;
    if patch.get("version").is_some_and(|version| version.as_f64() != Some(2.0)) {
        return Err("unsupported patch version".into());
    }
    let mut loaded = Loaded::default();
    match patch.get("seed") {
        Some(Value::Number(seed)) => {
            let whole = seed.as_u64().or_else(|| seed.as_i64().map(|x| x as u64));
            loaded.seed = whole.or_else(|| seed.as_f64().map(|x| x as u64)).unwrap_or(1);
        }
        Some(_) => loaded.warnings.push("seed is not a number: the default is used".into()),
        None => {}
    }
    if let Some(tempo) = patch.get("tempo").and_then(Value::as_f64) {
        loaded.commands.push(Command::tempo(tempo));
    }
    loaded.load_blocks(blocks)?;
    loaded.load_stages(patch)?;
    loaded.replay_connections(patch);
    Ok(loaded)
}

/// Parses JSON as the format's other loaders do.
pub fn parse(text: &[u8]) -> Option<Value> {
    const BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];
    serde_json::from_slice(text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text)).ok()
}

/// Fills the worlds inside the patch's Stage blocks, once `tree`'s root has the patch's commands.
pub fn fill_stages(tree: &mut EngineTree, loaded: &Loaded) -> Result<(), OutOfMemory> {
    for (stage, inner) in &loaded.stages {
        if let Some((_, sender)) = tree.stage(*stage)? {
            for &command in &inner.commands {
                sender.push(command);
            }
        }
    }
    Ok(())
}
