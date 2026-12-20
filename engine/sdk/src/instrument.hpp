#pragma once

#include <atomic>
#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

#include "blokdust.h"
#include "blokdust/engine.hpp"
#include "blokdust/mpe.hpp"
#include "held_midi.hpp"

namespace blokdust::sdk {

/// A loaded patch: its engine, the inner worlds of its Stage blocks, and the MIDI parsers of its
/// MIDI Input blocks.
struct World {
  std::vector<std::unique_ptr<Engine>> stages;
  std::unique_ptr<Engine> engine;
  MidiRouter router;
  World* nextRetired = nullptr;
};

class Instrument {
 public:
  Instrument(int sampleRate, std::uint32_t maxBlock, int polyphony);
  ~Instrument();
  Instrument(const Instrument&) = delete;
  Instrument& operator=(const Instrument&) = delete;

  bd_status load(const char* json, std::size_t size, std::string& error);
  void process(const bd_midi_event* events, std::uint32_t count, float* left, float* right,
               std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING;
  void requestAllNotesOff() noexcept BLOKDUST_NONBLOCKING {
    notesOff_.store(true, std::memory_order_release);
  }

 private:
  std::unique_ptr<World> build(const char* json, std::size_t size, std::string& error) const;
  void freeRetired() noexcept;
  void takePending() noexcept BLOKDUST_NONBLOCKING;
  void allNotesOff() noexcept BLOKDUST_NONBLOCKING;
  void renderPiece(const bd_midi_event* events, std::uint32_t count, std::uint32_t start,
                   float* left, float* right, std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING;
  void renderSpan(float* left, float* right, int frames) noexcept BLOKDUST_NONBLOCKING;
  void send(std::uint8_t status, std::uint8_t d1, std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING;
  static void send(World& world, std::uint8_t status, std::uint8_t d1,
                   std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING;

  const int sampleRate_;
  const std::uint32_t maxBlock_;
  const int polyphony_;
  const int fadeLength_;

  std::mutex loading_;
  std::atomic<World*> pending_{nullptr};
  std::atomic<World*> retired_{nullptr};  // faded out, freed by the next load or destroy
  std::atomic<bool> notesOff_{false};

  World* current_ = nullptr;
  World* fading_ = nullptr;
  int fadePosition_ = 0;
  std::vector<float> fadeLeft_, fadeRight_;
  HeldMidi held_;
};

}  // namespace blokdust::sdk

struct bd_instrument {
  blokdust::sdk::Instrument instrument;
};
