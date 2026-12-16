#pragma once
// What a host sends the engine.
#include <cstdint>

#include "blokdust/config.hpp"
#include "blokdust/generated/blocks.gen.hpp"

namespace blokdust {

using gen::BlockType;

struct Command {
  /// NoteOn/NoteOff: param = MIDI note, value = velocity (0..1). id = controller block, or 0 =
  /// every controller of type `blockType` (MIDI input → input.midi-controller, computer keys →
  /// input.computer-keyboard). Press: the pointer is held on block `id` (value 1) or released
  /// (value 0). NoteOn/NoteOff/NoteExpression: x = MIDI channel 0–15 (the note's own channel under
  /// MPE, PLUGIN-0004). NoteExpression: y = dimension (0 pitch bend in semitones, 1 pressure 0–1, 2
  /// slide 0–1), value = its value. Tempo: value = BPM; x = beat position (quarter notes) to jump
  /// to, or < 0 to keep counting; y = 1: the transport started, resync the world to x
  /// (SIMULATION-0003). Relink: blocks `id` and `value` (a block id) count as connected now, so
  /// they move to the end of each other's connection order (SPEC-CONNECTIONS-PROXIMITY R4a). Patch
  /// loaders replay a saved `connectionOrder` with it. Reset: block `id` starts over (a Counter
  /// goes back to step 1, SIMULATION-0005). Reset with id 0 (kInvalidBlock): the world starts over:
  /// the particles in flight, in its Stages too, are gone (SPEC-SIMULATION-POWER-AND-PARTICLES R1b:
  /// CLEAR and opening a patch).
  enum class Type : std::uint8_t {
    AddBlock,
    RemoveBlock,
    MoveBlock,
    SetParam,
    NoteOn,
    NoteOff,
    SetMaster,
    Press,
    NoteExpression,
    Tempo,
    WorldPower,
    Relink,
    Reset,
    SafetyLimit
  };
  enum class Expression : std::uint8_t { Bend = 0, Pressure = 1, Slide = 2 };
  Type type{};
  BlockId id = kInvalidBlock;
  BlockType blockType{};
  double x = 0.0, y = 0.0;
  std::uint8_t param = 0;
  double value = 0.0;
  /// Apply at the first tick boundary at or after this sample (-1 = as soon as possible). Lets
  /// offline renders and tests schedule edits sample-exactly, independent of audio buffer size.
  std::int64_t atSample = -1;
  /// NoteOn/NoteOff/NoteExpression from outside a Stage block (UI-0012): the note reaches
  /// every controller of this inner world (its Keyboards, MIDI Inputs, Touchpads and Stage Ins)
  /// except those of type `blockType`, which heard it already (the computer's keys and MIDI reach
  /// every world). Made by the engine only, never by a host.
  bool outside = false;

  static Command add(BlockId id, BlockType t, double x, double y, std::int64_t at = -1) {
    Command command;
    command.type = Type::AddBlock;
    command.id = id;
    command.blockType = t;
    command.x = x;
    command.y = y;
    command.atSample = at;
    return command;
  }
  static Command remove(BlockId id, std::int64_t at = -1) {
    Command command;
    command.type = Type::RemoveBlock;
    command.id = id;
    command.atSample = at;
    return command;
  }
  static Command move(BlockId id, double x, double y, std::int64_t at = -1) {
    Command command;
    command.type = Type::MoveBlock;
    command.id = id;
    command.x = x;
    command.y = y;
    command.atSample = at;
    return command;
  }
  static Command setParam(BlockId id, std::uint8_t p, double v, std::int64_t at = -1) {
    Command command;
    command.type = Type::SetParam;
    command.id = id;
    command.param = p;
    command.value = v;
    command.atSample = at;
    return command;
  }
  static Command noteOn(BlockType controllerType, std::uint8_t note, double velocity = 1.0,
                        std::int64_t at = -1, int channel = 0) {
    Command command;
    command.type = Type::NoteOn;
    command.blockType = controllerType;
    command.param = note;
    command.value = velocity;
    command.atSample = at;
    command.x = channel;
    return command;
  }
  static Command noteExpression(BlockType controllerType, std::uint8_t note, int channel,
                                Expression dim, double value, std::int64_t at = -1) {
    Command command;
    command.type = Type::NoteExpression;
    command.blockType = controllerType;
    command.param = note;
    command.x = channel;
    command.y = static_cast<double>(dim);
    command.value = value;
    command.atSample = at;
    return command;
  }
  /// v1 Settings › Master Volume: master output gain (linear; v1's −12 dB = 0.25 by default).
  /// `transportStart`: the DAW's transport just started (y = 1): the world resyncs to the position
  /// (owner review 2).
  static Command tempo(double bpm, double beat = -1.0, std::int64_t at = -1,
                       bool transportStart = false) {
    Command command;
    command.type = Type::Tempo;
    command.value = bpm;
    command.x = beat;
    command.y = transportStart ? 1.0 : 0.0;
    command.atSample = at;
    return command;
  }
  static Command safetyLimit(bool on, std::int64_t at = -1) {
    Command command;
    command.type = Type::SafetyLimit;
    command.value = on ? 1.0 : 0.0;
    command.atSample = at;
    return command;
  }
  static Command setMaster(double gain, std::int64_t at = -1) {
    Command command;
    command.type = Type::SetMaster;
    command.value = gain;
    command.atSample = at;
    return command;
  }
  /// The app's power switch (owner, 2026-11-11): off, nothing in the world powers
  /// anything (Power and Toggle blocks, emitters, lasers; particles in flight vanish). What the
  /// player does still plays: held blocks, keys, MIDI. WorldPower: value = on; x = 1: when off,
  /// particles in flight carry on (a Stage's Keep Particles); else they vanish.
  static Command worldPower(bool on, std::int64_t at = -1, bool keepParticles = false) {
    Command command;
    command.type = Type::WorldPower;
    command.value = on ? 1.0 : 0.0;
    command.atSample = at;
    command.x = keepParticles ? 1.0 : 0.0;
    return command;
  }
  /// v1 Source.MouseDown/MouseUp → AddPower/RemovePower: a held source (audio or power source) is
  /// powered.
  static Command relink(BlockId a, BlockId b, std::int64_t at = -1) {
    Command command;
    command.type = Type::Relink;
    command.id = a;
    command.value = static_cast<double>(b);
    command.atSample = at;
    return command;
  }
  static Command reset(BlockId id, std::int64_t at = -1) {
    Command command;
    command.type = Type::Reset;
    command.id = id;
    command.atSample = at;
    return command;
  }
  static Command press(BlockId id, bool down, std::int64_t at = -1) {
    Command command;
    command.type = Type::Press;
    command.id = id;
    command.value = down ? 1.0 : 0.0;
    command.atSample = at;
    return command;
  }
  static Command noteOff(BlockType controllerType, std::uint8_t note, std::int64_t at = -1,
                         int channel = 0) {
    Command command;
    command.type = Type::NoteOff;
    command.blockType = controllerType;
    command.param = note;
    command.atSample = at;
    command.x = channel;
    return command;
  }
};

}  // namespace blokdust
