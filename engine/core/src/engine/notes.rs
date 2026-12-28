//! Notes from controllers: Computer Keyboard, MIDI Input, Touchpad and Stage In. A controller sends
//! every source it touches its key, polyphony and glide.
use super::Engine;
use super::voices::NoteOn;
use crate::block::Block;
use crate::command::{Command, CommandKind, Expression};
use crate::config::{INVALID_BLOCK, VOICES};
use crate::dmath;
use crate::generated::param::{
    input_computer_keyboard as keyboard, input_midi_controller as midi_input, source_sample,
};
use crate::generated::{BlockKind, BlockType};
use crate::num::{clamp, max, min};

impl Command {
    pub(super) fn channel(&self) -> i32 {
        (self.x as i32).clamp(0, 15)
    }

    fn dimension(&self) -> Expression {
        match self.y as i32 {
            ..=0 => Expression::Bend,
            1 => Expression::Pressure,
            _ => Expression::Slide,
        }
    }

    /// Not for one controller, nor from outside this Stage: the computer's keys and MIDI reach
    /// every world.
    pub(super) fn reaches_every_world(&self) -> bool {
        self.id == INVALID_BLOCK && !self.outside
    }
}

impl Block {
    fn hears(&self, command: &Command) -> bool {
        if self.kind != BlockKind::Controller {
            false
        } else if command.outside {
            self.block_type != command.block_type
        } else if command.id != INVALID_BLOCK {
            self.id == command.id
        } else {
            self.block_type == command.block_type
        }
    }

    /// MIDI Input's channel filter: 0 is Omni, and MPE takes every channel.
    fn accepts_channel(&self, channel: i32) -> bool {
        if self.block_type != BlockType::InputMidiController {
            return true;
        }
        let wanted = self.params[midi_input::CHANNEL] as i32;
        self.on(midi_input::MPE) || wanted <= 0 || wanted == channel + 1
    }

    /// A key on a connected Emitter or Laser: held keys power it and never aim it. Every key
    /// pressed fires an Emitter; keys pressed together fire it once.
    fn press_key(&mut self, key: u8, down: bool) {
        if key >= 128 {
            return;
        }
        let mut kept = 0;
        for i in 0..self.key_count {
            if self.keys_held[i] != key {
                self.keys_held[kept] = self.keys_held[i];
                kept += 1;
            }
        }
        if down {
            if kept == self.keys_held.len() {
                self.keys_held.copy_within(1.., 0);
                kept -= 1;
            }
            self.keys_held[kept] = key;
            kept += 1;
            self.key_pressed |= self.block_type == BlockType::PowerEmitter;
        }
        self.key_count = kept;
        self.key_power = i32::from(kept > 0);
    }

    /// MIDI Input velocity sets a new note's level, never silent, which MPE pressure then swells to
    /// full.
    fn strike(&mut self, controller: u32, command: &Command, tick: u32) {
        let velocity = clamp(command.value, 0.0, 1.0);
        let level = 0.2 + 0.8 * velocity * velocity;
        let (key, channel) = (i32::from(command.param), command.channel());
        for voice in &mut self.voices {
            if voice.active
                && voice.controller == controller
                && voice.key == key
                && voice.channel == channel
                && voice.trigger_tick == tick
            {
                voice.pressure_floor = level;
                voice.expression_gain = level;
                voice.gain_now = level;
            }
        }
    }
}

impl Engine {
    /// Stage In has no settings of its own: it plays as the controller outside is set.
    pub(super) fn poly_of(&self, controller: &Block) -> bool {
        if controller.block_type == BlockType::InputStageIn {
            return self.outside_keys.poly;
        }
        controller.on(keyboard::IS_POLYPHONIC) || controller.on(keyboard::POLYPHONIC)
    }

    /// In seconds.
    pub(super) fn glide_of(&self, controller: &Block) -> f64 {
        if controller.block_type == BlockType::InputStageIn {
            return self.outside_keys.glide;
        }
        max(0.0, controller.params[keyboard::GLIDE])
    }

    /// The controllers that take `command`, by creation, called with each source they touch.
    fn for_each_heard(&mut self, command: &Command, mut each: impl FnMut(&mut Self, usize, usize)) {
        if command.reaches_every_world() {
            self.tell_stages(*command);
        }
        let channel = command.channel();
        for k in 0..self.order.len() {
            let controller = self.slot_at(k);
            let block = &self.blocks[controller];
            if !block.hears(command) || !block.accepts_channel(channel) {
                continue;
            }
            for i in 0..self.order.len() {
                let source = self.slot_at(i);
                if !self.graph.connected(controller, source) {
                    continue;
                }
                if self.blocks[source].block_type == BlockType::SourceStage {
                    self.forward_to_stage(source, controller, command);
                } else {
                    each(self, controller, source);
                }
            }
        }
    }

    pub(super) fn apply_note(&mut self, command: &Command) {
        let on = command.kind == CommandKind::NoteOn;
        let (key, channel) = (i32::from(command.param), command.channel());
        self.for_each_heard(command, |engine, controller, source| {
            match engine.blocks[source].kind {
                BlockKind::PowerSource => {
                    engine.blocks[source].press_key(command.param, on);
                    return;
                }
                BlockKind::AudioSource => {}
                _ => return,
            }
            let controller = &engine.blocks[controller];
            let id = controller.id;
            let velocity = controller.block_type == BlockType::InputMidiController;
            if engine.blocks[source].arrangement.on {
                let (pitch_only, poly) =
                    (engine.keys_set_pitch(controller), engine.poly_of(controller));
                engine.arranged_key(source, id, key, channel, on, pitch_only, poly);
            } else if on {
                let note = NoteOn {
                    controller: id,
                    key,
                    channel,
                    poly: engine.poly_of(controller),
                    glide: engine.glide_of(controller),
                    envelope_from_chain: true,
                    offset: 0.0,
                };
                engine.voice_on(source, &note);
            } else {
                engine.voice_off(source, id, key, channel);
            }
            if on && velocity {
                engine.blocks[source].strike(id, command, engine.tick);
            }
        });
    }

    /// The voices playing this note follow it (PLUGIN-0004).
    pub(super) fn apply_expression(&mut self, command: &Command) {
        let dimension = command.dimension();
        self.for_each_heard(command, |engine, controller, source| {
            if engine.blocks[source].kind != BlockKind::AudioSource {
                return;
            }
            let controller = &engine.blocks[controller];
            let id = controller.id;
            let midi = controller.block_type == BlockType::InputMidiController;
            let mapped = !midi
                || match dimension {
                    Expression::Bend => true,
                    Expression::Pressure => controller.params[midi_input::PRESSURE_TO] >= 0.5,
                    Expression::Slide => controller.params[midi_input::SLIDE_TO] >= 0.5,
                };
            if dimension == Expression::Bend && engine.blocks[source].arrangement.on {
                engine.bend_arranged_keys(source, id, command);
                return;
            }
            for index in 0..VOICES {
                engine.express_voice(source, index, id, command, dimension, mapped);
            }
        });
    }

    fn express_voice(
        &mut self,
        slot: usize,
        index: usize,
        controller: u32,
        command: &Command,
        dimension: Expression,
        mapped: bool,
    ) {
        let (tick, rate) = (self.tick, self.rate());
        let block = &mut self.blocks[slot];
        let (oscillator, sampler) = (block.is_oscillator(), block.is_sampler());
        let voice = &mut block.voices[index];
        if !voice.active
            || voice.controller != controller
            || voice.key != i32::from(command.param)
            || voice.channel != command.channel()
        {
            return;
        }
        let amount = clamp(command.value, 0.0, 1.0);
        match dimension {
            Expression::Bend => {
                voice.bend = clamp(command.value, -96.0, 96.0);
                self.set_pitch(slot, index, 0.0);
            }
            Expression::Pressure => {
                let floor = voice.pressure_floor;
                voice.expression_gain = if mapped { floor + (1.0 - floor) * amount } else { floor };
            }
            Expression::Slide if !mapped => {}
            Expression::Slide if oscillator => {
                // Brightness: a one-pole low-pass, eight octaves up to 20 kHz.
                let cutoff = 20000.0 * dmath::exp2((amount - 1.0) * 8.0);
                let angle = -2.0 * dmath::PI * cutoff / rate;
                voice.brightness = min(1.0, 1.0 - dmath::exp(angle));
            }
            Expression::Slide if block.block_type == BlockType::SourceGranular => {
                voice.slide = amount;
            }
            Expression::Slide => {
                // Sent with the note, it picks where in the region a sampler starts.
                if sampler && voice.trigger_tick == tick && block.sample.frames > 0 {
                    let start = block.params[source_sample::START_POSITION];
                    let end = block.params[source_sample::END_POSITION];
                    let end = if end > 0.0 { end } else { block.sample.seconds() };
                    voice.playhead = (start + amount * max(0.0, end - start)) * block.sample.rate;
                }
            }
        }
    }
}
