#include "blokdust/preview.hpp"

#include <algorithm>
#include <cmath>

namespace blokdust {

void Preview::release() noexcept BLOKDUST_NONBLOCKING {
  tailLeft_ = static_cast<float>(lastLeft_ + tailLeft_ * tail_);
  tailRight_ = static_cast<float>(lastRight_ + tailRight_ * tail_);
  tail_ = 1.0;
  lastLeft_ = lastRight_ = 0.0f;
}

void Preview::play(const PreviewSource* source) noexcept {
  release();
  source_ = source;
  position_ = 0.0;
  fadeIn_ = 0.0;
  state_ = source ? State::Waiting : State::Idle;
}

double Preview::seconds() const noexcept {
  return source_ && source_->sampleRate > 0.0 ? position_ / source_->sampleRate : 0.0;
}

void Preview::mix(float* left, float* right, std::uint32_t frames, double outputRate,
                  double gain) noexcept BLOKDUST_NONBLOCKING {
  const double fadeStep = 1.0 / std::max(1.0, kFadeSeconds * outputRate);
  std::uint32_t usable = 0;
  bool complete = false;
  double step = 1.0;
  if (source_) {
    const auto cap = static_cast<std::uint32_t>(std::min(
        static_cast<double>(source_->capacity), std::floor(kMaxSeconds * source_->sampleRate)));
    const bool allArrived = source_->complete.load(std::memory_order_acquire);
    usable = std::min(source_->ready.load(std::memory_order_acquire), cap);
    complete = usable >= cap || allArrived;
    step = source_->sampleRate / outputRate;
  }
  for (std::uint32_t i = 0; i < frames; ++i) {
    double outLeft = 0.0, outRight = 0.0;
    if (source_) {
      const auto at = static_cast<std::uint32_t>(position_);
      if (at + 1 < usable || (complete && at < usable)) {
        const auto next = std::min(at + 1, usable - 1);
        const double frac = position_ - at;
        const float* sourceLeft = source_->left;
        const float* sourceRight = source_->right ? source_->right : source_->left;
        fadeIn_ = std::min(1.0, fadeIn_ + fadeStep);
        const double level = gain * fadeIn_;
        outLeft = (sourceLeft[at] + (sourceLeft[next] - sourceLeft[at]) * frac) * level;
        outRight = (sourceRight[at] + (sourceRight[next] - sourceRight[at]) * frac) * level;
        lastLeft_ = static_cast<float>(outLeft);
        lastRight_ = static_cast<float>(outRight);
        position_ += step;
        state_ = State::Playing;
      } else if (complete) {
        release();
        source_ = nullptr;
        state_ = State::Idle;
      } else if (state_ == State::Playing) {
        release();
        fadeIn_ = 0.0;
        state_ = State::Waiting;
      }
    }
    if (tail_ > 0.0) {
      outLeft += tailLeft_ * tail_;
      outRight += tailRight_ * tail_;
      tail_ = std::max(0.0, tail_ - fadeStep);
    }
    left[i] += static_cast<float>(outLeft);
    right[i] += static_cast<float>(outRight);
  }
}

}  // namespace blokdust
