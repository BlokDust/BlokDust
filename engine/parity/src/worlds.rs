//! Random patches, edits, notes, samples and Stages on both engines.
use crate::dice::Dice;
use crate::engines::{Clip, Order, Pair, Step, type_index};
use crate::library::Api;
use crate::shrink::shrink;
use blokdust_engine::{BlockKind, BlockType, CommandKind, param};

#[derive(Clone, Copy, Debug)]
struct Placed {
    /// The Stage block it is inside, or 0.
    stage: u32,
    id: u32,
    block_type: BlockType,
}

struct World<'a> {
    pair: Pair,
    told: Vec<Step>,
    dice: Dice,
    clips: &'a [Clip],
    blocks: Vec<Placed>,
    next_id: u32,
    sample: i64,
    view: u32,
    input: bool,
}

const STEPS: usize = 160;
const CONTROLLERS: [BlockType; 3] =
    [BlockType::InputComputerKeyboard, BlockType::InputMidiController, BlockType::InputTouchpad];

fn order(kind: CommandKind) -> Order {
    let (kind, block_type) = (kind as i32, 0);
    Order { kind, id: 0, block_type, x: 0.0, y: 0.0, param: 0, value: 0.0, at: -1.0 }
}

impl World<'_> {
    fn take(&mut self, step: Step) -> Result<(), String> {
        self.told.push(step);
        self.pair.take(step)
    }

    fn tell(&mut self, stage: u32, order: Order) -> Result<(), String> {
        if stage != 0 {
            return self.take(Step::PushStage(stage, order));
        }
        if self.dice.chance(25) {
            return self.take(Step::Apply(order));
        }
        let later = self.dice.chance(15);
        let at = if later { self.sample + self.dice.below(3000) as i64 } else { -1 };
        self.take(Step::Push(Order { at: at as f64, ..order }))
    }

    fn place(&mut self) -> (f64, f64) {
        let spread = 9.0;
        let (x, y) = (self.dice.between(-spread, spread), self.dice.between(-spread, spread));
        if self.dice.chance(80) { (x.round(), y.round()) } else { (x, y) }
    }

    /// Half the time something that gives power or sound, so most patches do something.
    fn block_type(&mut self) -> BlockType {
        use BlockType::*;
        const LIVELY: [BlockType; 12] = [
            PowerPower,
            PowerPower,
            PowerEmitter,
            PowerEmitter,
            PowerLaser,
            PowerPrism,
            SourceTone,
            SourceTone,
            SourceWavetable,
            SourceSample,
            SourceGranular,
            InputMidiController,
        ];
        if self.dice.chance(50) { self.dice.pick(&LIVELY) } else { self.dice.pick(&BlockType::ALL) }
    }

    fn add(&mut self) -> Result<(), String> {
        let stages: Vec<u32> = self
            .blocks
            .iter()
            .filter(|b| b.block_type == BlockType::SourceStage && b.stage == 0)
            .map(|b| b.id)
            .collect();
        let inside = !stages.is_empty() && self.dice.chance(35);
        let stage = if inside { self.dice.pick(&stages) } else { 0 };
        let block_type = self.block_type();
        let id = self.next_id;
        self.next_id += 1;
        let (x, y) = self.place();
        let add =
            Order { id, block_type: type_index(block_type), x, y, ..order(CommandKind::AddBlock) };
        self.tell(stage, add)?;
        self.blocks.push(Placed { stage, id, block_type });
        for _ in 0..self.dice.below(6) {
            self.set_param(self.blocks.len() - 1)?;
        }
        let powers_itself = match block_type {
            BlockType::PowerEmitter => Some(param::power_emitter::SELF_POWERED_MODE),
            BlockType::PowerLaser => Some(param::power_laser::SELF_POWERED_MODE),
            _ => None,
        };
        if let Some(index) = powers_itself.filter(|_| self.dice.chance(60)) {
            let set = Order { id, param: index as i32, value: 1.0, ..order(CommandKind::SetParam) };
            self.tell(stage, set)?;
        }
        let plays_files = matches!(
            block_type,
            BlockType::SourceSample
                | BlockType::SourceRecorder
                | BlockType::SourceSampleGen
                | BlockType::SourceGranular
                | BlockType::FxConvolver
        );
        if plays_files && self.dice.chance(85) {
            self.attach(stage, id)?;
        }
        Ok(())
    }

    fn attach(&mut self, stage: u32, id: u32) -> Result<(), String> {
        let clip = if self.dice.chance(92) { Some(self.dice.pick(self.clips)) } else { None };
        self.take(Step::Attach(stage, id, clip))
    }

    fn set_param(&mut self, index: usize) -> Result<(), String> {
        let Placed { stage, id, block_type } = self.blocks[index];
        let params = block_type.info().params;
        if params.is_empty() {
            return Ok(());
        }
        let index = self.dice.below(params.len());
        let mut value = self.dice.param(&params[index]);
        if block_type == BlockType::FxLfo {
            match index {
                param::fx_lfo::TARGET_BLOCK => {
                    value = f64::from(self.dice.pick(&self.blocks).id);
                }
                param::fx_lfo::TARGET_PARAM => value = self.dice.below(15) as f64,
                _ => {}
            }
        }
        self.tell(stage, Order { id, param: index as i32, value, ..order(CommandKind::SetParam) })
    }

    fn note(&mut self) -> Result<(), String> {
        let stage_in = self.dice.chance(5);
        let controller =
            if stage_in { BlockType::InputStageIn } else { self.dice.pick(&CONTROLLERS) };
        let kinds = [
            CommandKind::NoteOn,
            CommandKind::NoteOn,
            CommandKind::NoteOff,
            CommandKind::NoteExpression,
        ];
        let kind = self.dice.pick(&kinds);
        let dimension = self.dice.below(3);
        let value = if kind == CommandKind::NoteExpression && dimension == 0 {
            self.dice.between(-12.0, 12.0)
        } else {
            self.dice.between(0.0, 1.0)
        };
        let targets = self.blocks.iter().filter(|b| b.block_type == controller && b.stage == 0);
        let target = targets.map(|b| b.id).next().filter(|_| self.dice.chance(30));
        let note = Order {
            id: target.unwrap_or(0),
            block_type: type_index(controller),
            x: self.dice.below(3) as f64,
            y: dimension as f64,
            param: 48 + self.dice.below(24) as i32,
            value,
            ..order(kind)
        };
        self.tell(0, note)
    }

    fn world_order(&mut self) -> Result<(), String> {
        let id = if self.blocks.is_empty() { 0 } else { self.dice.pick(&self.blocks).id };
        let other = if self.blocks.is_empty() { 0 } else { self.dice.pick(&self.blocks).id };
        let on = f64::from(u8::from(self.dice.chance(70)));
        let order = match self.dice.below(8) {
            0 => Order { value: self.dice.between(0.0, 1.2), ..order(CommandKind::SetMaster) },
            1 => {
                let beat = self.dice.pick(&[-1.0, 0.0, 4.0, 7.3]);
                let start = f64::from(u8::from(self.dice.chance(50)));
                let value = self.dice.between(40.0, 300.0);
                Order { value, x: beat, y: start, ..order(CommandKind::Tempo) }
            }
            2 => {
                let keep = f64::from(u8::from(self.dice.chance(30)));
                Order { value: on, x: keep, ..order(CommandKind::WorldPower) }
            }
            3 => Order { id, value: f64::from(other), ..order(CommandKind::Relink) },
            4 => {
                let id = if self.dice.chance(20) { 0 } else { id };
                Order { id, ..order(CommandKind::Reset) }
            }
            5 => Order { value: on, ..order(CommandKind::SafetyLimit) },
            _ => Order { id, value: on, ..order(CommandKind::Press) },
        };
        self.tell(0, order)
    }

    fn edit(&mut self) -> Result<(), String> {
        if self.blocks.is_empty() {
            return self.add();
        }
        let at = self.dice.below(self.blocks.len());
        let Placed { stage, id, block_type } = self.blocks[at];
        match self.dice.below(20) {
            0..=2 => self.add(),
            3..=6 => {
                let (x, y) = self.place();
                self.tell(stage, Order { id, x, y, ..order(CommandKind::MoveBlock) })
            }
            7 => {
                self.blocks.retain(|block| block.id != id && block.stage != id);
                self.tell(stage, Order { id, ..order(CommandKind::RemoveBlock) })
            }
            8..=12 => self.set_param(at),
            13..=16 => self.note(),
            17 if block_type.info().kind == BlockKind::AudioSource => self.attach(stage, id),
            _ => self.world_order(),
        }
    }

    fn look(&mut self) -> Result<(), String> {
        if self.dice.chance(10) {
            let stages =
                self.blocks.iter().find(|block| block.block_type == BlockType::SourceStage);
            self.view = if self.dice.chance(60) { stages.map_or(0, |block| block.id) } else { 0 };
            self.take(Step::View(self.view))?;
        }
        if self.dice.chance(4) {
            let clip = if self.dice.chance(80) { Some(self.dice.pick(self.clips)) } else { None };
            self.take(Step::Preview(clip))?;
            let frames = clip.map_or(0, |clip| clip.left.len());
            let ready = self.dice.below(frames + 1) as u32;
            let complete = self.dice.chance(50);
            self.take(Step::PreviewReady(ready, complete))?;
        }
        self.pair.compare_state(self.blocks.iter().map(|block| block.id))
    }

    fn step(&mut self) -> Result<(), String> {
        for _ in 0..self.dice.below(4) {
            self.edit()?;
        }
        let frames = self.dice.pick(&[1, 7, 64, 128, 128, 200, 333, 512, 1024, 1500, 4096]);
        self.take(Step::Render(frames, self.input.then_some(self.sample)))?;
        self.sample += i64::from(frames);
        self.look()
    }
}

/// The same steps again on new engines.
fn replay(apis: [Api; 2], rate: i32, seed: u64, steps: &[Step]) -> Result<(), String> {
    let pair = Pair::new(apis, rate, seed);
    let mut ids = Vec::new();
    for &step in steps {
        pair.take(step)?;
        match step {
            Step::Push(order) | Step::PushStage(_, order) | Step::Apply(order)
                if order.kind == CommandKind::AddBlock as i32 =>
            {
                ids.push(order.id);
            }
            Step::Render(..) => pair.compare_state(ids.iter().copied())?,
            _ => {}
        }
    }
    Ok(())
}

/// One random world. Fails with the first difference and the fewest steps that lead to one.
pub fn run(apis: [Api; 2], clips: &[Clip], seed: u64) -> Result<(), String> {
    let mut dice = Dice::new(seed);
    let rate = dice.pick(&[48000, 48000, 44100, 96000, 22050]);
    let input = dice.chance(30);
    let engine_seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut world = World {
        pair: Pair::new(apis, rate, engine_seed),
        told: Vec::new(),
        dice,
        clips,
        blocks: Vec::new(),
        next_id: 1,
        sample: 0,
        view: 0,
        input,
    };
    let start = 4 + world.dice.below(28);
    let mut result = (0..start).try_for_each(|_| world.add());
    for _ in 0..STEPS {
        result = result.and_then(|()| world.step());
    }
    let Err(difference) = result else { return Ok(()) };
    let fails = |steps: &[Step]| replay(apis, rate, engine_seed, steps).is_err();
    let mut report = format!("world {seed} at {rate} Hz: {difference}");
    if fails(&world.told) {
        let fewest = shrink(world.told, fails);
        let after = replay(apis, rate, engine_seed, &fewest);
        for step in fewest {
            report += &format!("\n  {step:?}");
        }
        report += &format!("\n  {after:?}");
    }
    Err(report)
}
