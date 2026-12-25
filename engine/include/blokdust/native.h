/* The Rust engine's C functions (engine/ffi), which these headers wrap for the plugins. Its structs
 * are the C++ ones they are declared with: engine/src/host.cpp checks the layouts. */
#pragma once
#include <cstddef>
#include <cstdint>

#include "blokdust/realtime.hpp"

namespace blokdust {
struct Command;
struct Event;
struct Particle;
struct Beam;
struct Block;
struct Playhead;
struct Monitor;
struct PreviewSource;
}  // namespace blokdust

extern "C" {
struct bde_engine;
struct bde_router;
struct bde_preview;
struct bde_patch;

struct bde_config {
  std::int32_t sampleRate;
  std::int32_t polyphony;
  std::uint64_t seed;
  bool masterCompressor;
  bool hostInput;
  bool child;
};

struct bde_text {
  const char* start;
  std::size_t size;
};

using bde_sink = void (*)(void* context, const blokdust::Command* command);

/* Layouts, in bytes: Command, Event, Particle, Beam, Block, Voice, Playhead, Monitor. */
void bde_layouts(std::size_t* out);

/* Null when memory runs out. `parent` may be running on another thread. */
bde_engine* bde_create(const bde_config* config, const bde_engine* parent) noexcept;
void bde_destroy(bde_engine* engine) noexcept;
/* The control thread's; everything else is the audio thread's. */
bool bde_push(const bde_engine* engine, const blokdust::Command* command) noexcept;
void bde_apply_now(const bde_engine* engine,
                   const blokdust::Command* command) noexcept BLOKDUST_NONBLOCKING;
void bde_prime(const bde_engine* engine) noexcept;
void bde_process(const bde_engine* engine, const float* inLeft, const float* inRight, float* left,
                 float* right, std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING;
bool bde_attach_sample(const bde_engine* engine, std::uint32_t id, const float* left,
                       const float* right, std::uint32_t frames, double sampleRate) noexcept;
bool bde_attach_stage(const bde_engine* engine, std::uint32_t id, const bde_engine* inner) noexcept;
/* What identifies the world in a Stage block, and an engine's own: equal when attached. */
const void* bde_stage(const bde_engine* engine, std::uint32_t id) noexcept;
const void* bde_identity(const bde_engine* engine) noexcept;

std::int64_t bde_sample_clock(const bde_engine* engine) noexcept;
std::uint32_t bde_tick_count(const bde_engine* engine) noexcept;
double bde_master_gain(const bde_engine* engine) noexcept;
std::uint64_t bde_dropped_events(const bde_engine* engine) noexcept;
const blokdust::Particle* bde_particles(const bde_engine* engine, std::size_t* count) noexcept;
const blokdust::Beam* bde_beams(const bde_engine* engine, std::size_t* count) noexcept;
const blokdust::Event* bde_events(const bde_engine* engine, std::size_t* count) noexcept;
void bde_clear_events(const bde_engine* engine) noexcept BLOKDUST_NONBLOCKING;
/* Into kMaxBlocks places; one without a block only has `alive` cleared. */
void bde_blocks(const bde_engine* engine, blokdust::Block* out) noexcept;
/* The block's place, or -1. */
std::int32_t bde_slot(const bde_engine* engine, std::uint32_t id) noexcept;
bool bde_connected(const bde_engine* engine, std::uint32_t first,
                   std::uint32_t second) noexcept BLOKDUST_NONBLOCKING;
std::int32_t bde_connections(const bde_engine* engine, std::uint32_t* pairs,
                             std::int32_t maxPairs) noexcept BLOKDUST_NONBLOCKING;
std::int32_t bde_playheads(const bde_engine* engine, blokdust::Playhead* out,
                           std::int32_t max) noexcept BLOKDUST_NONBLOCKING;
std::int32_t bde_monitors(const bde_engine* engine, blokdust::Monitor* out,
                          std::int32_t max) noexcept BLOKDUST_NONBLOCKING;
bool bde_map_automation(std::uint16_t type, std::uint8_t param, double value, double* out) noexcept;

bde_router* bde_router_create() noexcept;
void bde_router_destroy(bde_router* router) noexcept;
void bde_router_sync(bde_router* router, const bde_engine* engine) noexcept BLOKDUST_NONBLOCKING;
void bde_router_message(bde_router* router, std::uint8_t status, std::uint8_t d1, std::uint8_t d2,
                        std::int64_t at, bde_sink sink, void* context);
std::int32_t bde_router_count(const bde_router* router) noexcept;

bde_preview* bde_preview_create() noexcept;
void bde_preview_destroy(bde_preview* preview) noexcept;
void bde_preview_play(bde_preview* preview, const float* left, const float* right,
                      std::uint32_t capacity, double sampleRate) noexcept;
/* `ready` and `complete`: the playing source's, still being written; null when none plays. */
void bde_preview_mix(bde_preview* preview, const std::uint32_t* ready, const bool* complete,
                     float* left, float* right, std::uint32_t frames, double outputRate,
                     double gain) noexcept BLOKDUST_NONBLOCKING;
std::uint8_t bde_preview_state(const bde_preview* preview) noexcept BLOKDUST_NONBLOCKING;
double bde_preview_seconds(const bde_preview* preview) noexcept;

float bde_test_sine(std::int64_t sample, std::int32_t sampleRate, double frequency,
                    double gain) noexcept;

/* Never null. What it lends out lives until it is freed. */
bde_patch* bde_patch_load(const char* json, std::size_t size) noexcept;
void bde_patch_free(bde_patch* patch) noexcept;
bool bde_patch_failed(const bde_patch* patch, bde_text* reason) noexcept;
std::uint64_t bde_patch_seed(const bde_patch* patch) noexcept;
std::size_t bde_patch_command_count(const bde_patch* patch) noexcept;
void bde_patch_command(const bde_patch* patch, std::size_t index, blokdust::Command* out) noexcept;
/* By name; false past the last. */
bool bde_patch_id(const bde_patch* patch, std::size_t index, bde_text* name,
                  std::uint32_t* id) noexcept;
bool bde_patch_warning(const bde_patch* patch, std::size_t index, bde_text* text) noexcept;
const bde_patch* bde_patch_stage(const bde_patch* patch, std::size_t index,
                                 std::uint32_t* block) noexcept;
}
