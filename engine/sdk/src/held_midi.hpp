#pragma once

#include <array>
#include <cstdint>

#include "blokdust/realtime.hpp"

namespace blokdust::sdk {

/// What the player is holding (notes, each channel's bend, slide and pressure, MPE zones and
/// bend ranges), so a newly loaded patch starts where the hands are. Audio thread only.
class HeldMidi {
 public:
  void message(std::uint8_t status, std::uint8_t d1,
               std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING {
    const int kind = status & 0xF0;
    Channel& chan = channels_[status & 0x0F];
    if (kind == 0x90 && d2 > 0) {
      chan.velocity[d1] = d2;
    } else if (kind == 0x80 || kind == 0x90) {
      chan.velocity[d1] = 0;
      if (!chan.holding())
        chan.pressure = -1;
    } else if (kind == 0xE0) {
      chan.bendLsb = d1;
      chan.bendMsb = d2;
    } else if (kind == 0xD0) {
      chan.pressure = d1;
    } else if (kind == 0xB0) {
      control(status & 0x0F, d1, d2);
    }
  }

  void releaseAll() noexcept BLOKDUST_NONBLOCKING {
    for (Channel& chan : channels_) {
      chan.velocity.fill(0);
      chan.pressure = -1;
    }
  }

  /// The messages that bring a fresh parser to this state: zones, bend ranges in the order they
  /// arrived, then each channel's RPN selection, controllers and notes.
  template <class Sink>
  void replay(Sink&& out) const noexcept BLOKDUST_NONBLOCKING {
    const bool upperFirst = channels_[15].zoneOrder < channels_[0].zoneOrder;
    for (const int ch : {upperFirst ? 15 : 0, upperFirst ? 0 : 15})
      if (channels_[ch].zone >= 0)
        rpn(out, ch, 6, channels_[ch].zone);
    for (std::uint32_t after = 0;;) {
      int next = -1;
      for (int ch = 0; ch < 16; ++ch) {
        const std::uint32_t order = channels_[ch].rangeOrder;
        if (order > after && (next < 0 || order < channels_[next].rangeOrder))
          next = ch;
      }
      if (next < 0)
        break;
      rpn(out, next, 0, channels_[next].bendRange);
      after = channels_[next].rangeOrder;
    }
    for (int ch = 0; ch < 16; ++ch) {
      const Channel& chan = channels_[ch];
      const auto status = [ch](int kind) {
        return static_cast<std::uint8_t>(kind | ch);
      };
      if (chan.rpnMsb != 127 || chan.rpnLsb != 127) {
        out(status(0xB0), 101, chan.rpnMsb);
        out(status(0xB0), 100, chan.rpnLsb);
      }
      if (chan.bendLsb != 0 || chan.bendMsb != 64)
        out(status(0xE0), chan.bendLsb, chan.bendMsb);
      if (chan.slide >= 0)
        out(status(0xB0), 74, static_cast<std::uint8_t>(chan.slide));
      if (chan.pressure >= 0)
        out(status(0xD0), static_cast<std::uint8_t>(chan.pressure), 0);
      for (int key = 0; key < 128; ++key)
        if (chan.velocity[key] > 0)
          out(status(0x90), static_cast<std::uint8_t>(key), chan.velocity[key]);
    }
  }

  bool holding() const noexcept BLOKDUST_NONBLOCKING {
    for (const Channel& chan : channels_)
      if (chan.holding())
        return true;
    return false;
  }

 private:
  struct Channel {
    std::array<std::uint8_t, 128> velocity{};
    std::uint8_t bendLsb = 0, bendMsb = 64;
    int pressure = -1, slide = -1;
    std::uint8_t rpnMsb = 127, rpnLsb = 127;
    int zone = -1, bendRange = -1;
    std::uint32_t zoneOrder = 0;
    std::uint32_t rangeOrder = 0;  // 0: no range received since the zones last changed
    bool holding() const noexcept BLOKDUST_NONBLOCKING {
      for (const std::uint8_t vel : velocity)
        if (vel > 0)
          return true;
      return false;
    }
  };

  void control(int ch, std::uint8_t cc, std::uint8_t value) noexcept BLOKDUST_NONBLOCKING {
    Channel& chan = channels_[ch];
    if (cc == 74) {
      chan.slide = value;
    } else if (cc == 101) {
      chan.rpnMsb = value;
    } else if (cc == 100) {
      chan.rpnLsb = value;
    } else if (cc == 6 && chan.rpnMsb == 0 && chan.rpnLsb == 6) {
      chan.zone = value;
      chan.zoneOrder = ++messageCount_;
      for (Channel& other : channels_)
        other.rangeOrder = 0;
    } else if (cc == 6 && chan.rpnMsb == 0 && chan.rpnLsb == 0) {
      chan.bendRange = value;
      chan.rangeOrder = ++messageCount_;
    } else if (cc == 123) {
      chan.velocity.fill(0);
      chan.pressure = -1;
    }
  }

  template <class Sink>
  static void rpn(Sink& out, int ch, std::uint8_t number, int value) noexcept BLOKDUST_NONBLOCKING {
    const auto cc = static_cast<std::uint8_t>(0xB0 | ch);
    out(cc, 101, 0);
    out(cc, 100, number);
    out(cc, 6, static_cast<std::uint8_t>(value));
  }

  std::array<Channel, 16> channels_{};
  std::uint32_t messageCount_ = 0;
};

}  // namespace blokdust::sdk
