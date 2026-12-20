#include "instrument.hpp"

#include <algorithm>
#include <new>
#include <utility>

#include <nlohmann/json.hpp>

#include "blokdust/patch_loader.hpp"

namespace blokdust::sdk {

namespace {
constexpr int kFadesPerSecond = 100;
}

Instrument::Instrument(int sampleRate, std::uint32_t maxBlock, int polyphony)
    : sampleRate_(sampleRate),
      maxBlock_(maxBlock),
      polyphony_(polyphony),
      fadeLength_(std::max(1, sampleRate / kFadesPerSecond)),
      fadeLeft_(maxBlock),
      fadeRight_(maxBlock) {}

Instrument::~Instrument() {
  delete pending_.exchange(nullptr);
  freeRetired();
  delete fading_;
  delete current_;
}

void Instrument::freeRetired() noexcept {
  World* world = retired_.exchange(nullptr, std::memory_order_acquire);
  while (world != nullptr)
    delete std::exchange(world, world->nextRetired);
}

std::unique_ptr<World> Instrument::build(const char* json, std::size_t size,
                                         std::string& error) const {
  const auto parsed = nlohmann::json::parse(json, json + size, nullptr, false);
  if (parsed.is_discarded()) {
    error = "patch is not JSON";
    return nullptr;
  }
  patch::Loaded loaded;
  if (!patch::load(parsed, loaded, error))
    return nullptr;
  for (const std::string& warning : loaded.warnings)
    error += (error.empty() ? "" : "\n") + warning;
  auto world = std::make_unique<World>();
  EngineConfig config;
  config.sampleRate = sampleRate_;
  config.seed = loaded.seed;
  config.polyphony = polyphony_;
  world->engine = std::make_unique<Engine>(config);
  for (const Command& command : loaded.commands)
    if (!world->engine->push(command)) {
      world->engine->prime();
      world->engine->push(command);
    }
  world->engine->prime();
  world->stages = patch::attachStages(*world->engine, loaded, sampleRate_);
  world->router.sync(*world->engine);
  return world;
}

bd_status Instrument::load(const char* json, std::size_t size, std::string& error) {
  std::unique_ptr<World> world;
  try {
    world = build(json, size, error);
  } catch (const std::bad_alloc&) {
    error = "out of memory";
    return BD_ERROR_MEMORY;
  } catch (const std::exception& failure) {
    error = failure.what();
    return BD_ERROR_PATCH;
  }
  if (!world)
    return BD_ERROR_PATCH;
  const std::lock_guard lock(loading_);
  freeRetired();
  delete pending_.exchange(world.release(), std::memory_order_acq_rel);
  return BD_OK;
}

void Instrument::send(World& world, std::uint8_t status, std::uint8_t d1,
                      std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING {
  Engine& engine = *world.engine;
  world.router.message(status, d1, d2, -1,
                       [&engine](const Command& command) { engine.applyNow(command); });
}

void Instrument::send(std::uint8_t status, std::uint8_t d1,
                      std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING {
  held_.message(status, d1, d2);
  if (current_ != nullptr)
    send(*current_, status, d1, d2);
  if (fading_ != nullptr)
    send(*fading_, status, d1, d2);
}

void Instrument::takePending() noexcept BLOKDUST_NONBLOCKING {
  if (fading_ != nullptr)
    return;
  World* next = pending_.exchange(nullptr, std::memory_order_acq_rel);
  if (next == nullptr)
    return;
  fading_ = current_;
  fadePosition_ = 0;
  current_ = next;
  held_.replay([this](std::uint8_t status, std::uint8_t d1, std::uint8_t d2) {
    send(*current_, status, d1, d2);
  });
}

void Instrument::allNotesOff() noexcept BLOKDUST_NONBLOCKING {
  for (std::uint8_t ch = 0; ch < 16; ++ch)
    send(static_cast<std::uint8_t>(0xB0 | ch), 123, 0);
}

void Instrument::renderSpan(float* left, float* right, int frames) noexcept BLOKDUST_NONBLOCKING {
  if (frames <= 0)
    return;
  const auto count = static_cast<std::uint32_t>(frames);
  if (current_ == nullptr) {
    std::fill_n(left, frames, 0.0f);
    std::fill_n(right, frames, 0.0f);
    return;
  }
  current_->engine->process(left, right, count);
  if (fading_ == nullptr)
    return;
  fading_->engine->process(fadeLeft_.data(), fadeRight_.data(), count);
  for (int i = 0; i < frames && fadePosition_ < fadeLength_; ++i) {
    const float in = static_cast<float>(++fadePosition_) / static_cast<float>(fadeLength_);
    left[i] = left[i] * in + fadeLeft_[i] * (1.0f - in);
    right[i] = right[i] * in + fadeRight_[i] * (1.0f - in);
  }
  if (fadePosition_ >= fadeLength_) {
    World* head = retired_.load(std::memory_order_relaxed);
    do
      fading_->nextRetired = head;
    while (!retired_.compare_exchange_weak(head, fading_, std::memory_order_release,
                                           std::memory_order_relaxed));
    fading_ = nullptr;
  }
}

void Instrument::renderPiece(const bd_midi_event* events, std::uint32_t count, std::uint32_t start,
                             float* left, float* right,
                             std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING {
  if (current_ != nullptr)
    current_->router.sync(*current_->engine);
  if (fading_ != nullptr)
    fading_->router.sync(*fading_->engine);
  int done = 0;
  const int length = static_cast<int>(frames);
  for (std::uint32_t e = 0; e < count; ++e) {
    const bd_midi_event& event = events[e];
    const std::uint32_t offset = event.offset > start ? event.offset - start : 0;
    const int at = static_cast<int>(std::min(offset, frames));
    if (at > done) {
      renderSpan(left + done, right + done, at - done);
      done = at;
    }
    const std::uint8_t status = event.data[0];
    if (event.size < 2 || status < 0x80 || status >= 0xF0)
      continue;
    send(status, event.data[1] & 0x7F, event.size > 2 ? event.data[2] & 0x7F : 0);
  }
  renderSpan(left + done, right + done, length - done);
  if (current_ != nullptr)
    current_->engine->clearEvents();
  if (fading_ != nullptr)
    fading_->engine->clearEvents();
}

void Instrument::process(const bd_midi_event* events, std::uint32_t count, float* left,
                         float* right, std::uint32_t frames) noexcept BLOKDUST_NONBLOCKING {
  takePending();
  if (notesOff_.exchange(false, std::memory_order_acq_rel))
    allNotesOff();
  std::uint32_t done = 0, next = 0;
  while (done < frames) {
    const std::uint32_t length = std::min(frames - done, maxBlock_);
    const bool last = done + length == frames;
    const std::uint32_t first = next;
    while (next < count && (last || events[next].offset < done + length))
      ++next;
    renderPiece(events + first, next - first, done, left + done, right + done, length);
    done += length;
  }
}

}  // namespace blokdust::sdk
