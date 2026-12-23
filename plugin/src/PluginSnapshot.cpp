// The UI snapshot the audio thread publishes for the editor: the world on show and the output
// level.
#include <cmath>

#include "PluginProcessor.h"

namespace blokdust::plugin {

void BlokDustProcessor::measureLevel(const float* left, int count) noexcept {
  for (int i = 0; i < count; ++i)
    levelSumSq_ += static_cast<double>(left[i]) * left[i];
  levelCount_ += count;
}

void BlokDustProcessor::publishSnapshot() noexcept {
  auto& snap = snapshots_.writeBuffer();
  snap.seq = ++snapshotSeq_;
  // The world on show: a Stage block's inner world while the editor looks into it, else
  // the outer one.
  const Engine* engine = engine_.get();
  snap.view = 0;
  if (const BlockId shown = view_.load(); shown != 0)
    if (const Engine* in = engine->stage(shown)) {
      engine = in;
      snap.view = shown;
    }
  const auto parts = engine->particles();
  snap.particleCount = static_cast<int>(std::min<std::size_t>(parts.size(), kMaxParticles));
  for (std::size_t i = 0; i < static_cast<std::size_t>(snap.particleCount); ++i) {
    snap.particles[i * 3] = static_cast<float>(parts[i].x);
    snap.particles[i * 3 + 1] = static_cast<float>(parts[i].y);
    snap.particles[i * 3 + 2] = parts[i].size;
  }
  const auto& blocks = engine->blocks();
  snap.poweredCount = 0;
  for (int i = 0; i < kMaxBlocks; ++i) {
    if (!blocks[static_cast<std::size_t>(i)].alive)
      continue;
    if (blocks[static_cast<std::size_t>(i)].power() > 0)
      snap.powered[static_cast<std::size_t>(snap.poweredCount++)] =
          blocks[static_cast<std::size_t>(i)].id;
  }
  snap.toggleCount = 0;
  for (const auto& block : blocks) {
    if (!block.alive || block.type != BlockType::PowerToggle)
      continue;
    snap.toggles[static_cast<std::size_t>(snap.toggleCount)] = block.id;
    snap.toggleOn[static_cast<std::size_t>(snap.toggleCount++)] =
        block.params[gen::param::PowerToggle::logic] != 0.0 ? 1 : 0;
  }
  snap.beamCount = 0;
  for (const auto& beam : engine->beams()) {
    const auto k = static_cast<std::size_t>(snap.beamCount++) * 4;
    snap.beams[k] = static_cast<float>(beam.x0);
    snap.beams[k + 1] = static_cast<float>(beam.y0);
    snap.beams[k + 2] = static_cast<float>(beam.x1);
    snap.beams[k + 3] = static_cast<float>(beam.y1);
  }
  {
    std::array<Engine::Playhead, 64> ph{};
    snap.playheadCount = engine->playheads(ph.data(), 64);
    for (std::size_t i = 0; i < static_cast<std::size_t>(snap.playheadCount); ++i) {
      snap.playheads[i * 2] = static_cast<float>(ph[i].block);
      snap.playheads[i * 2 + 1] = ph[i].seconds;
    }
  }
  {
    std::array<Engine::Monitor, 64> mon{};
    snap.monitorCount = engine->monitors(mon.data(), 64);
    for (std::size_t i = 0; i < static_cast<std::size_t>(snap.monitorCount); ++i) {
      snap.monitors[i * 5] = static_cast<float>(mon[i].block);
      for (std::size_t k = 0; k < 4; ++k)
        snap.monitors[i * 5 + 1 + k] = mon[i].v[k];
    }
  }
  snap.previewState = static_cast<int>(preview_.state());
  snap.previewSeconds = static_cast<float>(preview_.seconds());
  snap.previewTicket = previewTicket_.load();
  snap.rms = levelCount_ > 0 ? static_cast<float>(std::sqrt(levelSumSq_ / levelCount_)) : 0.0f;
  levelSumSq_ = 0;
  levelCount_ = 0;
  snap.pairCount =
      engine->connections(snap.pairs.data(),
                          static_cast<int>(snap.pairs.size() / 2));  // oldest first (R4a)
  snapshots_.publish();
}

}  // namespace blokdust::plugin
