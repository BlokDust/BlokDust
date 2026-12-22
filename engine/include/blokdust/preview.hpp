// The sample search's preview: one voice outside the patch. Hosts mix it into their output after
// the Recorder's tap; offline renders and video never run it.
#pragma once
#include <atomic>
#include <cstdint>

#include "blokdust/realtime.hpp"

namespace blokdust {

/// Audio for a preview, written by the host while it downloads and decodes. Host-owned. Frames
/// below `ready` must not change; `complete` means no more will come.
struct PreviewSource {
  const float* left = nullptr;
  const float* right = nullptr;  // nullptr: mono
  std::uint32_t capacity = 0;
  double sampleRate = 48000.0;
  std::atomic<std::uint32_t> ready{0};
  std::atomic<bool> complete{false};
};

struct PreviewArrived {
  bool complete;
  std::uint32_t frames;
};

/// Reads `complete` before `ready`: a host publishing the last frames in between is seen as
/// unfinished, never as complete with those frames missing.
template <class Source>
PreviewArrived previewArrived(const Source& source) noexcept {
  const bool complete = source.complete.load(std::memory_order_acquire);
  return {complete, source.ready.load(std::memory_order_acquire)};
}

class Preview {
 public:
  enum class State : std::uint8_t { Idle, Waiting, Playing };
  static constexpr double kMaxSeconds = 10.0;
  static constexpr double kFadeSeconds = 0.005;

  /// Between mix calls: play `source` from its start, or stop with nullptr. The old one fades from
  /// its last output without reading its source, so the host may free that once this returns.
  void play(const PreviewSource* source) noexcept;
  /// Adds the preview × `gain` to the output.
  void mix(float* left, float* right, std::uint32_t frames, double outputRate,
           double gain) noexcept BLOKDUST_NONBLOCKING;
  State state() const noexcept { return state_; }
  /// How far into the sound it has played.
  double seconds() const noexcept;

 private:
  void release() noexcept BLOKDUST_NONBLOCKING;
  const PreviewSource* source_ = nullptr;
  State state_ = State::Idle;
  double position_ = 0.0;
  double fadeIn_ = 0.0;
  float lastLeft_ = 0.0f, lastRight_ = 0.0f;
  float tailLeft_ = 0.0f, tailRight_ = 0.0f;
  double tail_ = 0.0;
};

}  // namespace blokdust
