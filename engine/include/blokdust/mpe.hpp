#pragma once
// Host MIDI → every MIDI Input block (PLUGIN-0004; the parser is engine/core/src/midi.rs).
#include <cstdint>
#include <memory>
#include <type_traits>

#include "blokdust/engine.hpp"
#include "blokdust/native.h"

namespace blokdust {

/// Allocation-free after construction: call sync() once per audio block, then message() per MIDI
/// event.
class MidiRouter {
 public:
  MidiRouter() : native_(bde_router_create()) {}

  void sync(const Engine& engine) noexcept BLOKDUST_NONBLOCKING {
    bde_router_sync(native_.get(), engine.native());
  }
  /// Passes each engine command the message becomes to `out(const Command&)`, which must not throw.
  template <class Sink>
  void message(std::uint8_t status, std::uint8_t d1, std::uint8_t d2, std::int64_t at, Sink&& out) {
    using Target = std::remove_reference_t<Sink>;
    bde_router_message(
        native_.get(), status, d1, d2, at,
        [](void* context, const Command* command) { (*static_cast<Target*>(context))(*command); },
        &out);
  }
  int count() const noexcept { return bde_router_count(native_.get()); }

 private:
  struct Destroy {
    void operator()(bde_router* router) const noexcept { bde_router_destroy(router); }
  };
  std::unique_ptr<bde_router, Destroy> native_;
};

}  // namespace blokdust
