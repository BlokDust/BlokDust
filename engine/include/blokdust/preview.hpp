// The sample search's preview: one voice outside the patch. Hosts mix it into their output after
// the Recorder's tap; offline renders and video never run it.
#pragma once
#include <atomic>
#include <cstdint>
#include <memory>

#include "blokdust/native.h"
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

class Preview {
 public:
  enum class State : std::uint8_t { Idle, Waiting, Playing };
  static constexpr double kMaxSeconds = 10.0;

  Preview() : native_(bde_preview_create()) {}

  /// Between mix calls: play `source` from its start, or stop with nullptr. The old one fades from
  /// its last output without reading its source, so the host may free that once this returns.
  void play(const PreviewSource* source) noexcept;
  /// Adds the preview × `gain` to the output.
  void mix(float* left, float* right, std::uint32_t frames, double outputRate,
           double gain) noexcept BLOKDUST_NONBLOCKING;
  State state() const noexcept BLOKDUST_NONBLOCKING {
    return static_cast<State>(bde_preview_state(native_.get()));
  }
  /// How far into the sound it has played.
  double seconds() const noexcept { return bde_preview_seconds(native_.get()); }

 private:
  struct Destroy {
    void operator()(bde_preview* preview) const noexcept { bde_preview_destroy(preview); }
  };
  std::unique_ptr<bde_preview, Destroy> native_;
  const PreviewSource* source_ = nullptr;
};

}  // namespace blokdust
