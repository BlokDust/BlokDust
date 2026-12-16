// Engine: routing fades when connections change.
#include "engine_internal.hpp"

namespace blokdust {

/// Is chain `a` of `A` identical (same members, same order) to the chain `B` holds for the same
/// first member?
static bool sameChain(const Chains& A, int a, const Chains& B) noexcept {
  const auto ra = A.chains[static_cast<std::size_t>(a)];
  if (ra.count == 0)
    return false;
  const int b = B.chainOf[A.members[ra.start]];
  if (b < 0)
    return false;
  const auto rb = B.chains[static_cast<std::size_t>(b)];
  if (ra.count != rb.count)
    return false;
  for (int m = 0; m < ra.count; ++m)
    if (A.members[ra.start + m] != B.members[rb.start + m])
      return false;
  return true;
}

/// Switch audio to the current chains and fade in every chain that did not exist identically
/// before.
void Engine::switchRouting() noexcept BLOKDUST_NONBLOCKING {
  prevChains_ = audioChains_;
  audioChains_ = chains_;
  fadingChains_.reset();
  for (int c = 0; c < audioChains_.chainCount; ++c)
    if (!sameChain(audioChains_, c, prevChains_))
      fadingChains_[static_cast<std::size_t>(c)] = true;
  fadePos_ = 0;
  fade_ = fadingChains_.any() ? Fade::In : Fade::Idle;
}

/// A topology change reached the audio side (SPEC-CONNECTIONS-PROXIMITY R5): chains that changed
/// fade out on the old routing (5 ms), the routing switches, and the new chains fade in (5 ms).
/// Unchanged chains are never touched.
void Engine::beginRoutingFade() noexcept BLOKDUST_NONBLOCKING {
  routingDirty_ = false;
  if (fade_ == Fade::Out)
    return;  // already fading out: the switch will take the latest chains_
  std::bitset<kMaxBlocks> changed;
  for (int c = 0; c < audioChains_.chainCount; ++c)
    if (!sameChain(audioChains_, c, chains_))
      changed[static_cast<std::size_t>(c)] = true;
  if (changed.none()) {
    switchRouting();
    return;
  }  // only additions: nothing to fade out
  fadePos_ =
      fade_ == Fade::In ? fadeLen_ - fadePos_ : 0;  // reverse an in-progress fade-in without a jump
  fadingChains_ = changed;
  fade_ = Fade::Out;
}

}  // namespace blokdust
