#pragma once
#include <atomic>
#include <mutex>

namespace blokdust::plugin {

/// Which preview is current. Shared with a preview's download and its queued callbacks, which may
/// outlive the processor.
class PreviewLink {
 public:
  int current() const { return generation_.load(); }
  bool isCurrent(int generation) const { return open_.load() && generation_.load() == generation; }
  void supersede() { ++generation_; }

  /// Runs `work` if `generation` is current. The processor stays alive until it returns.
  template <class Work>
  void run(int generation, Work&& work) {
    const std::lock_guard lock(mutex_);
    if (isCurrent(generation))
      work();
  }
  /// Waits for a running `work`; none starts afterwards.
  void close() {
    const std::lock_guard lock(mutex_);
    open_.store(false);
  }

 private:
  std::mutex mutex_;
  std::atomic<int> generation_{0};
  std::atomic<bool> open_{true};
};

}  // namespace blokdust::plugin
