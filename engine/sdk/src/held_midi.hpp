#pragma once

#include <algorithm>
#include <array>
#include <cstdint>

#include "blokdust/realtime.hpp"

namespace blokdust::sdk {

/// What the player is holding (notes in the order they were pressed, their expression, MPE zones
/// and bend ranges), so a newly loaded patch starts where the hands are. Audio thread only.
class HeldMidi {
 public:
  void message(std::uint8_t status, std::uint8_t d1,
               std::uint8_t d2) noexcept BLOKDUST_NONBLOCKING {
    const int kind = status & 0xF0;
    Channel& chan = channels_[status & 0x0F];
    if (kind == 0x90 && d2 > 0) {
      chan.velocity[d1] = d2;
      chan.pressed[d1] = ++messageCount_;
      chan.keyPressure[d1] = kNone;
    } else if (kind == 0x80 || kind == 0x90) {
      chan.velocity[d1] = 0;
      chan.keyPressure[d1] = kNone;
      if (!chan.holding())
        chan.pressure = -1;
    } else if (kind == 0xE0) {
      chan.bendLsb = d1;
      chan.bendMsb = d2;
    } else if (kind == 0xD0) {
      chan.pressure = d1;
      chan.keyPressure.fill(kNone);
    } else if (kind == 0xA0) {
      if (chan.velocity[d1] > 0)
        chan.keyPressure[d1] = d2;
    } else if (kind == 0xB0) {
      control(status & 0x0F, d1, d2);
    }
  }

  /// The messages that bring a fresh parser to this state: zones, bend ranges in the order they
  /// arrived, each channel's RPN selection and controllers, then notes in the order pressed.
  template <class Sink>
  void replay(Sink&& out) const noexcept BLOKDUST_NONBLOCKING {
    if (zoned_) {
      rpn(out, 0, 6, lower_);
      rpn(out, 15, 6, upper_);
    }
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
      const bool selected = (zoned_ && (ch == 0 || ch == 15)) || chan.rangeOrder > 0;
      if (selected || chan.rpnMsb != 127 || chan.rpnLsb != 127) {
        out(status(0xB0), 101, chan.rpnMsb);
        out(status(0xB0), 100, chan.rpnLsb);
      }
      if (chan.bendLsb != 0 || chan.bendMsb != 64)
        out(status(0xE0), chan.bendLsb, chan.bendMsb);
      if (chan.slide >= 0)
        out(status(0xB0), 74, static_cast<std::uint8_t>(chan.slide));
      if (chan.pressure >= 0)
        out(status(0xD0), static_cast<std::uint8_t>(chan.pressure), 0);
    }
    for (std::uint32_t after = 0;;) {
      int nextChannel = -1, nextKey = -1;
      std::uint32_t first = 0;
      for (int ch = 0; ch < 16; ++ch)
        for (int key = 0; key < 128; ++key) {
          const std::uint32_t order = channels_[ch].pressed[key];
          if (channels_[ch].velocity[key] > 0 && order > after && (nextKey < 0 || order < first)) {
            nextChannel = ch;
            nextKey = key;
            first = order;
          }
        }
      if (nextKey < 0)
        break;
      const Channel& chan = channels_[nextChannel];
      const auto key = static_cast<std::uint8_t>(nextKey);
      out(static_cast<std::uint8_t>(0x90 | nextChannel), key, chan.velocity[key]);
      if (chan.keyPressure[key] != kNone)
        out(static_cast<std::uint8_t>(0xA0 | nextChannel), key, chan.keyPressure[key]);
      after = first;
    }
  }

  bool holding() const noexcept BLOKDUST_NONBLOCKING {
    for (const Channel& chan : channels_)
      if (chan.holding())
        return true;
    return false;
  }

 private:
  static constexpr std::uint8_t kNone = 0xFF;

  struct Channel {
    std::array<std::uint8_t, 128> velocity{};
    std::array<std::uint32_t, 128> pressed{};
    std::array<std::uint8_t, 128> keyPressure = filled(kNone);
    std::uint8_t bendLsb = 0, bendMsb = 64;
    int pressure = -1, slide = -1;
    std::uint8_t rpnMsb = 127, rpnLsb = 127;
    int bendRange = -1;
    bool masterRange = false;
    std::uint32_t rangeOrder = 0;  // 0: no range that still counts
    bool holding() const noexcept BLOKDUST_NONBLOCKING {
      for (const std::uint8_t vel : velocity)
        if (vel > 0)
          return true;
      return false;
    }
  };

  static constexpr std::array<std::uint8_t, 128> filled(std::uint8_t value) noexcept {
    std::array<std::uint8_t, 128> out{};
    out.fill(value);
    return out;
  }

  bool isMaster(int ch) const noexcept BLOKDUST_NONBLOCKING {
    return (ch == 0 && lower_ > 0) || (ch == 15 && upper_ > 0);
  }

  void control(int ch, std::uint8_t cc, std::uint8_t value) noexcept BLOKDUST_NONBLOCKING {
    Channel& chan = channels_[ch];
    if (cc == 74) {
      chan.slide = value;
    } else if (cc == 101) {
      chan.rpnMsb = value;
    } else if (cc == 100) {
      chan.rpnLsb = value;
    } else if (cc == 6 && chan.rpnMsb == 0 && chan.rpnLsb == 6 && (ch == 0 || ch == 15)) {
      configureZone(ch, std::min<int>(value, 15));
    } else if (cc == 6 && chan.rpnMsb == 0 && chan.rpnLsb == 0) {
      chan.bendRange = value;
      chan.masterRange = isMaster(ch);
      chan.rangeOrder = ++messageCount_;
    } else if (cc == 123) {
      chan.velocity.fill(0);
      chan.keyPressure.fill(kNone);
    }
  }

  /// As the parser does: the other zone shrinks to fit, and the ranges this message resets (its
  /// own master's, every member's, and a master's whose zone is gone) stop counting.
  void configureZone(int ch, int members) noexcept BLOKDUST_NONBLOCKING {
    if (ch == 0) {
      lower_ = members;
      upper_ = std::min(upper_, 15 - lower_);
    } else {
      upper_ = members;
      lower_ = std::min(lower_, 15 - upper_);
    }
    zoned_ = true;
    for (int other = 0; other < 16; ++other) {
      Channel& chan = channels_[other];
      if (!chan.masterRange || other == ch || !isMaster(other))
        chan.rangeOrder = 0;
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
  int lower_ = 15, upper_ = 0;
  bool zoned_ = false;
  std::uint32_t messageCount_ = 0;
};

}  // namespace blokdust::sdk
