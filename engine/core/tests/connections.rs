//! SPEC-CONNECTIONS-PROXIMITY, on the graph and the chains themselves.
use blokdust_engine::connections::ConnectionGraph;
use blokdust_engine::generated::BLOCKS;
use blokdust_engine::param::source_wavetable;
use blokdust_engine::rng::Pcg32;
use blokdust_engine::{
    Block, BlockId, BlockInfo, BlockKind, BlockType, Command, CommandSender, Engine, EngineConfig,
};

struct World {
    engine: Box<Engine>,
    commands: CommandSender,
}

impl World {
    fn new() -> Self {
        let (engine, commands) = Engine::new(&EngineConfig::default()).expect("memory");
        Self { engine, commands }
    }

    fn push(&mut self, command: Command) {
        assert!(self.commands.push(command));
    }

    fn tick(&mut self) {
        let (mut left, mut right) = ([0.0; 200], [0.0; 200]);
        self.engine.process([&[], &[]], &mut left, &mut right);
    }

    fn agrees_with_a_rebuild(&self) -> bool {
        ConnectionGraph::rebuilt(self.engine.blocks())
            .expect("memory")
            .same_connections(self.engine.graph())
    }

    /// The chain that starts at `first`, as ids.
    fn chain_of(&self, first: BlockId) -> Vec<BlockId> {
        let chains = self.engine.chains();
        let ids = |chain| -> Vec<BlockId> {
            let slots = chains.members(chain).iter();
            slots.map(|&slot| self.engine.blocks()[usize::from(slot)].id).collect()
        };
        (0..chains.len()).map(ids).find(|ids| ids.first() == Some(&first)).unwrap_or_default()
    }

    fn in_a_chain(&self, id: BlockId) -> bool {
        self.engine.slot_of(id).is_some_and(|slot| self.engine.chains().chain_of(slot).is_some())
    }
}

#[test]
fn r2_r3_kinds_that_may_connect() {
    use BlockKind::*;
    let may = BlockKind::may_connect;
    for effect in [PostEffect, PreEffect, PowerEffect, Controller, Listener] {
        assert!(may(AudioSource, effect), "{effect:?}");
    }
    for effect in [PowerEffect, Logic, Controller] {
        assert!(may(PowerSource, effect), "{effect:?}");
    }
    for (a, b) in [
        (PowerSource, PostEffect),
        (PowerSource, Listener),
        (AudioSource, AudioSource),
        (PostEffect, PostEffect),
        (Void, PostEffect),
    ] {
        assert!(!may(a, b), "{a:?} {b:?}");
    }
}

#[test]
fn only_effect_side_blocks_have_a_catchment() {
    use BlockKind::*;
    let reach = |info: &BlockInfo| match info.kind {
        AudioSource | PowerSource | Void | Gate => Some(false),
        PostEffect | PreEffect | PowerEffect | Logic | Controller | Modulator | Listener => {
            Some(true)
        }
        Path => None,
    };
    for info in &BLOCKS {
        if let Some(reaches) = reach(info) {
            assert_eq!(info.catchment > 0.0, reaches, "{}", info.id);
        }
        assert!(info.outline.len() >= 3, "{}", info.id);
    }
}

#[test]
fn every_wavetable_has_a_place_on_the_table_slider() {
    let info = BlockType::SourceWavetable.info();
    let last = info.params[source_wavetable::TABLE].ui_max;
    assert_eq!(blokdust_engine::dsp::TableBank::names().len(), last as usize + 1);
}

#[test]
fn r5_updating_one_block_equals_a_full_rebuild() {
    const BLOCK_COUNT: u32 = 80;
    let mut world = World::new();
    let mut rng = Pcg32::seeded(7);
    let coordinate = |rng: &mut Pcg32| f64::from((rng.next_f32() * 30.0).floor()) - 15.0;
    for id in 1..=BLOCK_COUNT {
        let kind = BlockType::from_index(i64::from(rng.next_u32()) % BLOCKS.len() as i64).unwrap();
        let (x, y) = (coordinate(&mut rng), coordinate(&mut rng));
        world.push(Command::add(id, kind, x, y));
    }
    world.tick();
    for step in 0..400 {
        let id = 1 + rng.next_u32() % BLOCK_COUNT;
        let (x, y) = (coordinate(&mut rng), coordinate(&mut rng));
        world.push(Command::move_to(id, x, y));
        match step % 50 {
            0 => world.push(Command::remove(id)),
            1 => {
                let (x, y) = (coordinate(&mut rng), coordinate(&mut rng));
                world.push(Command::add(id, BlockType::SourceTone, x, y));
            }
            _ => {}
        }
        world.tick();
        assert!(world.agrees_with_a_rebuild(), "step {step}");
    }
}

#[test]
fn removing_a_block_removes_its_connections() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::SourceTone, 0.0, 0.0));
    world.push(Command::add(2, BlockType::FxFilter, 2.0, 0.0));
    world.push(Command::add(3, BlockType::FxReverb, -2.0, 0.0));
    world.tick();
    world.push(Command::remove(1));
    world.tick();
    assert!(world.engine.block(1).is_none());
    assert!(world.agrees_with_a_rebuild());
    let alive = |block: &&Block| block.alive;
    assert_eq!(world.engine.blocks().iter().filter(alive).count(), 2);
}

#[test]
fn r4_chains_are_connected_components_without_power_effects() {
    let mut world = World::new();
    for (id, kind, x, y) in [
        (1, BlockType::SourceTone, 0.0, 0.0),
        (2, BlockType::FxFilter, 4.0, 0.0),
        (3, BlockType::SourceTone, 8.0, 0.0),
        (4, BlockType::FxReverb, 12.0, 0.0),
        (5, BlockType::PowerPower, 0.0, 3.0),
        (6, BlockType::SourceNoise, 40.0, 40.0),
    ] {
        world.push(Command::add(id, kind, x, y));
    }
    world.tick();
    assert_eq!(world.engine.chains().len(), 2);
    assert_eq!(world.chain_of(1), [1, 2, 3, 4]);
    assert_eq!(world.chain_of(6), [6]);
    assert!(!world.in_a_chain(5));
}

#[test]
fn r2b_modulators_and_sound_lasers_are_in_no_chain() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::PowerSoundLaser, 0.0, 0.0));
    world.push(Command::add(2, BlockType::SourceNoise, 0.0, -2.0));
    world.push(Command::add(3, BlockType::FxLfo, 2.0, -2.0));
    world.tick();
    assert!(world.engine.connected(1, 2) && world.engine.connected(3, 2));
    assert!(!world.in_a_chain(1) && !world.in_a_chain(3));
}

#[test]
fn r4a_effects_run_in_the_order_they_connected() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::SourceTone, 0.0, 0.0));
    world.push(Command::add(2, BlockType::FxBitCrusher, 40.0, 0.0));
    world.push(Command::add(3, BlockType::FxStereoDelay, 80.0, 0.0));
    let mut moved = |id, x, y| {
        world.push(Command::move_to(id, x, y));
        world.tick();
        world.chain_of(1)
    };
    moved(2, 3.0, 0.0);
    assert_eq!(moved(3, -3.0, 0.0), [1, 2, 3]);
    assert_eq!(moved(2, 40.0, 0.0), [1, 3]);
    assert_eq!(moved(2, 3.0, 0.0), [1, 3, 2]);
    assert_eq!(moved(3, -2.0, 1.0), [1, 3, 2], "moving within reach keeps its place");
}

#[test]
fn r4a_relink_replays_a_saved_connection_order() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::SourceTone, 0.0, 0.0));
    world.push(Command::add(2, BlockType::FxBitCrusher, 3.0, 0.0));
    world.push(Command::add(3, BlockType::FxStereoDelay, -3.0, 0.0));
    world.push(Command::relink(1, 3));
    world.push(Command::relink(1, 2));
    world.tick();
    assert_eq!(world.chain_of(1), [1, 3, 2]);
}

#[test]
fn r4a_connections_are_listed_oldest_first() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::SourceTone, 0.0, 0.0));
    world.push(Command::add(2, BlockType::FxBitCrusher, 40.0, 0.0));
    world.push(Command::add(3, BlockType::FxStereoDelay, 80.0, 0.0));
    let mut moved = |id, x| {
        world.push(Command::move_to(id, x, 0.0));
        world.tick();
        let mut pairs = [[0; 2]; 8];
        let count = world.engine.connections(&mut pairs);
        pairs[..count].to_vec()
    };
    assert_eq!(moved(3, -3.0), [[1, 3]]);
    assert_eq!(moved(2, 3.0), [[1, 3], [1, 2]]);
    assert_eq!(moved(3, 80.0), [[1, 2]]);
    assert_eq!(moved(3, -3.0), [[1, 2], [1, 3]]);
    assert_eq!(world.engine.connections(&mut [[0; 2]; 1]), 1);
}

#[test]
fn r5_a_move_is_a_change_only_if_a_connection_is() {
    let mut world = World::new();
    world.push(Command::add(1, BlockType::SourceTone, 0.0, 0.0));
    world.push(Command::add(2, BlockType::FxFilter, 3.0, 0.0));
    world.tick();
    let mut graph = ConnectionGraph::rebuilt(world.engine.blocks()).expect("memory");
    let slot = world.engine.slot_of(2).expect("added");
    let mut changed = |x| {
        world.push(Command::move_to(2, x, 0.0));
        world.tick();
        graph.update_slot(world.engine.blocks(), slot)
    };
    assert_eq!([2.0, 40.0, 41.0, 3.0].map(&mut changed), [false, true, false, true]);
}
