#pragma once
// The BlokDust engine (engine/core, Rust) for C++ hosts. Threading: `push()` from one control
// thread; everything else from the audio thread (or a single offline thread).
#include <array>
#include <cstdint>
#include <memory>
#include <span>

#include "blokdust/command.hpp"
#include "blokdust/config.hpp"
#include "blokdust/native.h"
#include "blokdust/realtime.hpp"
#include "blokdust/world.hpp"

namespace blokdust {

struct Event {
  /// Pass / Block: a Chance's roll for a hit: it fired, or it did not.
  /// Split: a Prism turned a particle into its streams.
  enum class Type : std::uint8_t {
    Emit,
    Hit,
    Absorb,
    Expire,
    GateOn,
    GateOff,
    Connect,
    Disconnect,
    Logic,
    Pass,
    Block,
    Split
  };
  std::int64_t sample;  // absolute sample index (always a tick boundary)
  std::uint32_t tick;
  Type type;
  BlockId block;  // primary block (emitter, hit block, gated source, ...)
  BlockId other;  // secondary block (connection peer) or 0
};

/// A laser beam for the UI (grid units).
struct Beam {
  BlockId laser;
  double x0, y0, x1, y1;
};

/// Where a sampler voice or grain is playing, in seconds of the file.
struct Playhead {
  BlockId block;
  float seconds;
};

/// Live readouts for open options panels (visual only): what each value holds depends on the type.
struct Monitor {
  BlockId block;
  float v[4];
};

/// Decoded audio for a sampler or a Convolver (DATA-0005: the user's own files). Host-owned: it
/// must outlive the attachment.
struct SampleBuffer {
  const float* left = nullptr;
  const float* right = nullptr;
  std::uint32_t frames = 0;
  double sampleRate = 48000.0;
};

class Engine;

struct EngineConfig {
  int sampleRate = 48000;
  std::uint64_t seed = 1;
  /// v1's master bus compressor; off only in tests that measure raw levels.
  bool masterCompressor = true;
  /// Plugins: v1's Microphone is the DAW track, so it is passed through like Audio In. The website
  /// keeps v1's Microphone level.
  bool hostInput = false;
  /// A Stage block's inner world (SCOPE-0006). `parent`: the engine it will be attached to, whose
  /// tables and polyphony it shares (so making one is cheap).
  bool child = false;
  const Engine* parent = nullptr;
  /// Host setting, never in a patch: the voices a polyphonic controller adds to a source (1 to
  /// kMaxPolyphony).
  int polyphony = kDefaultPolyphony;
};

class Engine {
 public:
  explicit Engine(const EngineConfig& cfg);

  /// Control thread. Returns false if the queue is full.
  bool push(const Command& command) noexcept { return bde_push(native(), &command); }

  /// Audio thread. Renders `frames` samples of stereo audio. Output is independent of how calls are
  /// split into blocks.
  void process(float* left, float* right, std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING {
    process(nullptr, nullptr, left, right, frames);
  }
  /// Same, with host input audio for source.audio-in blocks (inputs may be null = silence; may
  /// alias the outputs).
  void process(const float* inLeft, const float* inRight, float* left, float* right,
               std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING {
    bde_process(native(), inLeft, inRight, left, right, frames);
  }
  /// Audio thread only: apply a command immediately (MIDI and host automation in plugins), after
  /// the queued commands already due. Not via the queue, so the audio thread never becomes a second
  /// producer.
  void applyNow(const Command& command) noexcept BLOKDUST_NONBLOCKING {
    bde_apply_now(native(), &command);
  }
  /// Apply the commands already due (e.g. a patch's blocks) without rendering, so samples can be
  /// attached before the first process() call.
  void prime() noexcept { bde_prime(native()); }

  /// Dust 1–8 (PLUGIN-0003): map a normalised 0..1 host value onto a block param via its v1 slider
  /// range.
  static bool mapAutomation(BlockType t, std::uint8_t param, double normalised,
                            double& out) noexcept {
    return bde_map_automation(static_cast<std::uint16_t>(t), param, normalised, &out);
  }

  /// Audio thread (between process calls): give a sampler its decoded audio, or a Convolver its
  /// impulse response; frames = 0 detaches it.
  bool attachSample(BlockId id, const SampleBuffer& sample) noexcept {
    return bde_attach_sample(native(), id, sample.left, sample.right, sample.frames,
                             sample.sampleRate);
  }
  /// Audio thread (between process calls): give a source.stage block its inner world, an Engine
  /// made with EngineConfig::child and this engine's polyphony. Host-owned: it must outlive the
  /// attachment (nullptr detaches; removing the block detaches).
  bool attachStage(BlockId id, Engine* inner) noexcept;
  /// The inner world attached to a source.stage block, or nullptr.
  Engine* stage(BlockId id) const noexcept;

  std::int64_t sampleClock() const noexcept { return bde_sample_clock(native()); }
  /// v1 Settings › Master Volume as linear gain.
  double masterGain() const noexcept { return bde_master_gain(native()); }
  std::uint32_t tickCount() const noexcept { return bde_tick_count(native()); }
  std::span<const Particle> particles() const noexcept { return lent(bde_particles); }
  std::span<const Beam> beams() const noexcept { return lent(bde_beams); }
  std::span<const Event> events() const noexcept { return lent(bde_events); }
  std::uint64_t droppedEvents() const noexcept { return bde_dropped_events(native()); }
  /// Audio thread: forget logged events (hosts that stream events drain them every block).
  void clearEvents() noexcept BLOKDUST_NONBLOCKING { bde_clear_events(native()); }
  /// Every place a block can have, read from the engine now. One copy: a later call updates it.
  const std::array<Block, kMaxBlocks>& blocks() const noexcept;
  /// The same, for one block; nullptr if there is none.
  const Block* block(BlockId id) const noexcept;
  bool connected(BlockId a, BlockId b) const noexcept BLOKDUST_NONBLOCKING {
    return bde_connected(native(), a, b);
  }
  /// Connected pairs as block ids [a, b]*, the oldest connection first (R4a: what a patch saves as
  /// `connectionOrder`). Returns the pair count (at most maxPairs).
  int connections(std::uint32_t* pairs, int maxPairs) const noexcept BLOKDUST_NONBLOCKING {
    return bde_connections(native(), pairs, maxPairs);
  }
  using Playhead = blokdust::Playhead;
  using Monitor = blokdust::Monitor;
  /// One entry per sounding sampler voice and grain. Returns the count (≤ max).
  int playheads(Playhead* out, int max) const noexcept BLOKDUST_NONBLOCKING {
    return bde_playheads(native(), out, max);
  }
  /// One entry per block that has any. Returns the count (≤ max).
  int monitors(Monitor* out, int max) const noexcept BLOKDUST_NONBLOCKING {
    return bde_monitors(native(), out, max);
  }

  const bde_engine* native() const noexcept BLOKDUST_NONBLOCKING { return native_.get(); }

 private:
  struct Destroy {
    void operator()(bde_engine* engine) const noexcept { bde_destroy(engine); }
  };
  struct Attached {
    const void* identity = nullptr;
    Engine* engine = nullptr;
  };

  template <class T>
  std::span<const T> lent(const T* (*list)(const bde_engine*,
                                           std::size_t*) noexcept) const noexcept {
    std::size_t count = 0;
    const T* items = list(native(), &count);
    return {items, count};
  }

  std::unique_ptr<bde_engine, Destroy> native_;
  /// The hosts of the worlds in Stage blocks.
  std::array<Attached, kMaxStages> stages_{};
  std::unique_ptr<std::array<Block, kMaxBlocks>> blocks_;
};

}  // namespace blokdust
