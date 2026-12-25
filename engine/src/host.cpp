// The C++ side of the hosts' engine: the engine itself is engine/core (Rust), through native.h.
#include <algorithm>
#include <cassert>
#include <new>

#include "blokdust/engine.hpp"
#include "blokdust/preview.hpp"

namespace blokdust {

namespace {
[[maybe_unused]] bool layoutsMatch() {
  std::array<std::size_t, 8> sizes{};
  bde_layouts(sizes.data());
  return sizes == std::array{sizeof(Command), sizeof(Event), sizeof(Particle), sizeof(Beam),
                             sizeof(Block),   sizeof(Voice), sizeof(Playhead), sizeof(Monitor)};
}

bde_engine* create(const EngineConfig& cfg) {
  assert(layoutsMatch());
  const bde_config config{cfg.sampleRate,       cfg.polyphony, cfg.seed,
                          cfg.masterCompressor, cfg.hostInput, cfg.child};
  bde_engine* engine = bde_create(&config, cfg.parent ? cfg.parent->native() : nullptr);
  if (!engine)
    throw std::bad_alloc();
  return engine;
}
}  // namespace

Engine::Engine(const EngineConfig& cfg)
    : native_(create(cfg)), blocks_(std::make_unique<std::array<Block, kMaxBlocks>>()) {}

bool Engine::attachStage(BlockId id, Engine* inner) noexcept {
  if (!bde_attach_stage(native(), id, inner ? inner->native() : nullptr))
    return false;
  if (!inner)
    return true;
  const auto inUse = [this](const Attached& attached) {
    return attached.identity && std::ranges::any_of(blocks(), [&](const Block& block) {
             return block.alive && block.type == BlockType::SourceStage &&
                    bde_stage(native(), block.id) == attached.identity;
           });
  };
  const void* identity = bde_identity(inner->native());
  auto place = std::ranges::find(stages_, identity, &Attached::identity);
  if (place == stages_.end())
    place = std::ranges::find_if_not(stages_, inUse);
  assert(place != stages_.end());
  *place = {identity, inner};
  return true;
}

Engine* Engine::stage(BlockId id) const noexcept {
  const void* identity = bde_stage(native(), id);
  const auto place = std::ranges::find(stages_, identity, &Attached::identity);
  return identity && place != stages_.end() ? place->engine : nullptr;
}

const std::array<Block, kMaxBlocks>& Engine::blocks() const noexcept {
  bde_blocks(native(), blocks_->data());
  return *blocks_;
}

const Block* Engine::block(BlockId id) const noexcept {
  const auto slot = bde_slot(native(), id);
  return slot < 0 ? nullptr : &blocks()[static_cast<std::size_t>(slot)];
}

void Preview::play(const PreviewSource* source) noexcept {
  source_ = source;
  if (source)
    bde_preview_play(native_.get(), source->left, source->right, source->capacity,
                     source->sampleRate);
  else
    bde_preview_play(native_.get(), nullptr, nullptr, 0, 0.0);
}

void Preview::mix(float* left, float* right, std::uint32_t frames, double outputRate,
                  double gain) noexcept BLOKDUST_NONBLOCKING {
  // The other side reads them as atomics.
  static_assert(sizeof(std::atomic<std::uint32_t>) == sizeof(std::uint32_t) &&
                sizeof(std::atomic<bool>) == sizeof(bool));
  const auto* ready = source_ ? reinterpret_cast<const std::uint32_t*>(&source_->ready) : nullptr;
  const auto* complete = source_ ? reinterpret_cast<const bool*>(&source_->complete) : nullptr;
  bde_preview_mix(native_.get(), ready, complete, left, right, frames, outputRate, gain);
  if (state() == State::Idle)
    source_ = nullptr;
}

}  // namespace blokdust
