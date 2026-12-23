#pragma once
// What a host reads of the engine's world. The engine's own state is in engine/core.
#include <array>
#include <cstdint>

#include "blokdust/config.hpp"
#include "blokdust/generated/blocks.gen.hpp"

namespace blokdust {

using gen::BlockKind;
using gen::BlockType;

/// Voices a polyphonic controller adds to a source, beside its mono voice 0.
inline constexpr int kDefaultPolyphony = 8;
inline constexpr int kMaxPolyphony = 15;
inline constexpr int kVoices = 1 + kMaxPolyphony;

struct Voice {
  bool active = false;     // held on
  bool sounding = false;   // its envelope has not ended
  BlockId controller = 0;  // 0: power
  std::int32_t key = -1;   // -1: power's default note
  std::int32_t channel = 0;
  std::int32_t glideLeft = 0;  // samples
  double pitch = 0.0;          // Hz for an oscillator, playback rate for a sampler
  double offset = 0.0;         // semitones on top of the note
};

/// A block as it was when Engine::blocks or Engine::block was last called.
struct Block {
  bool alive = false;
  bool isGated = false;
  bool arranged = false;
  bool beamOn = false;
  BlockType type{};
  BlockId id = kInvalidBlock;
  double x = 0.0, y = 0.0;  // grid units
  std::array<double, gen::kMaxParams> params{};
  std::array<double, gen::kMaxParams> modBase{};  // what the params an LFO moves are set to
  std::uint32_t modMask = 0;                      // ... and which those are, a bit each
  std::int32_t totalPower = 0;
  std::int32_t laserPower = 0;
  std::int32_t keyPower = 0;
  std::int32_t pulseDelayCount = 0;
  std::int32_t counterStep = 0;
  std::int32_t monoVoice = -1;
  std::int32_t poolIndex = -1;  // -1: none, or its effect's pool is exhausted
  std::int32_t peakVoices = 0;
  std::uint32_t voiceSteals = 0;
  std::array<Voice, kVoices> voices{};

  const gen::BlockInfo& info() const noexcept { return gen::info(type); }
  BlockKind kind() const noexcept { return info().kind; }
  int power() const noexcept { return totalPower; }
  /// Any voice is held on.
  bool gated() const noexcept { return isGated; }
};

struct Particle {
  double x, y;        // grid units
  double vx, vy;      // grid units per tick
  std::int32_t life;  // ticks left
  float size;
  bool fresh;  // not moved since it was born
};

}  // namespace blokdust
