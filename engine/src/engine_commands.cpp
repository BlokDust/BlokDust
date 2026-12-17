// Engine: commands from the UI and host, applied at their sample.
#include "engine_internal.hpp"

namespace blokdust {

// ---------------------------------------------------------------------------------------------------------------
// commands
// ---------------------------------------------------------------------------------------------------------------

void Engine::applyDueCommands() noexcept BLOKDUST_NONBLOCKING {
  while (const Command* command = queue_.front()) {
    if (command->atSample > sample_)
      break;  // FIFO: later commands wait for this one
    apply(*command);
    queue_.pop();
  }
}

void Engine::apply(const Command& command) noexcept BLOKDUST_NONBLOCKING {
  switch (command.type) {
    case Command::Type::AddBlock: {
      if (slotOf(command.id) >= 0 || command.id == kInvalidBlock)
        return;
      int slot = -1;
      for (int i = 0; i < kMaxBlocks; ++i)
        if (!blocks_[i].alive) {
          slot = i;
          break;
        }
      if (slot < 0)
        return;
      Block& block = blocks_[slot];
      block = Block{};
      block.alive = true;
      block.id = command.id;
      block.type = command.blockType;
      block.x = command.x;
      block.y = command.y;
      block.order = nextOrder_++;
      block.addedAt = sample_;
      const auto& inf = gen::info(command.blockType);
      for (int p = 0; p < inf.paramCount; ++p)
        block.params[p] = inf.params[p].defaultValue;
      if (block.type == BlockType::PowerLaser)
        block.laserAngle0 = block.params[P::PowerLaser::angle];
      // v1 ParticleEmitter.Init sets _rateCounter = 0: a self-powered emitter first fires after one
      // interval; an unpowered emitter primes its counter each tick, so it fires immediately once
      // powered (runTick).
      block.emitCounter = 0;
      block.grainRng = Pcg32(0x6A1A5EEDULL ^ command.id, command.id);
      acquireDsp(block, slot);
      configureDsp(block);
      order_[orderCount_++] = static_cast<std::uint16_t>(slot);
      const auto before = graph_.row(slot);
      graph_.updateSlot(blocks_, slot);
      onTopologyChanged(slot, before);
      break;
    }
    case Command::Type::RemoveBlock: {
      const int slot = slotOf(command.id);
      if (slot < 0)
        return;
      const auto before = graph_.row(slot);
      if (blocks_[slot].gated())
        log(Event::Type::GateOff, blocks_[slot].id);
      if (blocks_[slot].type == BlockType::PowerLaser ||
          blocks_[slot].type == BlockType::PowerSoundLaser)
        releaseLaser(blocks_[slot]);
      for (int k = 0; k < orderCount_; ++k)
        blocks_[order_[k]].laserHits[static_cast<std::size_t>(slot)] = false;  // slot may be reused
      blocks_[slot].alive = false;
      const auto end = std::remove(order_.begin(), order_.begin() + orderCount_,
                                   static_cast<std::uint16_t>(slot));
      orderCount_ = static_cast<int>(end - order_.begin());
      graph_.updateSlot(blocks_, slot);
      onTopologyChanged(slot, before);
      releaseDsp(blocks_[slot]);
      blocks_[slot] = Block{};
      break;
    }
    case Command::Type::MoveBlock: {
      const int slot = slotOf(command.id);
      if (slot < 0)
        return;
      blocks_[slot].x = command.x;
      blocks_[slot].y = command.y;
      const auto before = graph_.row(slot);
      if (graph_.updateSlot(blocks_, slot))
        onTopologyChanged(slot, before);
      break;
    }
    case Command::Type::SetParam: {
      const int slot = slotOf(command.id);
      if (slot < 0)
        return;
      Block& b = blocks_[slot];
      if (command.param >= b.info().paramCount)
        return;
      // v1 SamplerBase.ReverseTrack → SwitchBuffer → RetriggerActiveVoices: reversing restarts
      // sounding voices at the region start (owner review 2026-11-07).
      const bool reversed = isSampler(b.type) && command.param == P::SourceSample::reverse &&
                            (b.params[command.param] != 0.0) != (command.value != 0.0);
      b.params[command.param] = command.value;
      if (b.modMask & (1u << command.param))
        b.modBase[command.param] = command.value;  // an LFO is moving it: this is where it is set
      if (b.type == BlockType::PowerLaser && command.param == P::PowerLaser::angle)
        b.laserAngle0 = command.value;
      if (reversed)
        for (auto& v : b.voices)
          if (v.active && b.sampleFrames) {
            v.playhead = b.params[P::SourceSample::startPosition] * b.sampleRate;
            v.samplePlaying = true;
            v.env.gateOn();
          }
      b.lastParam = command.param;
      configureDsp(b);
      b.lastParam = 255;
      if (b.type == BlockType::PowerToggle)
        recomputeStaticPower();
      // R13b: Keep Particles turned off while the Stage is unpowered: what was kept in flight
      // vanishes now.
      if (b.type == BlockType::SourceStage && command.param == P::SourceStage::keepParticles &&
          !b.powerOn && b.poolIndex >= 0)
        if (Engine* inner = stages_[static_cast<std::size_t>(b.poolIndex)])
          inner->applyNow(Command::worldPower(false, -1, keepsParticles(b)));
      if (b.type == BlockType::FxChord || b.type == BlockType::FxArpeggiator ||
          b.type == BlockType::FxRandomNote) {
        // The notes its sources are playing follow the new setting (no new trigger).
        const int ch = chains_.chainOf[static_cast<std::size_t>(slot)];
        if (ch >= 0) {
          const auto r = chains_.chains[static_cast<std::size_t>(ch)];
          for (int m = 0; m < r.count; ++m) {
            const int sslot = chains_.members[r.start + m];
            if (blocks_[static_cast<std::size_t>(sslot)].arranged)
              arrange(sslot, false);
          }
        }
      }
      if (b.kind() == BlockKind::Controller)  // transpose re-pitches, Mono/Poly re-voices (v1
                                              // Keyboard.SetParam)
        for (int k = 0; k < orderCount_; ++k)
          if (graph_.row(slot)[order_[k]] && blocks_[order_[k]].kind() == BlockKind::AudioSource)
            refreshVoices(order_[k]);
      break;
    }
    case Command::Type::NoteOn:
    case Command::Type::NoteOff:
      applyNote(command);
      break;
    case Command::Type::NoteExpression:
      applyExpression(command);
      break;
    case Command::Type::SetMaster:
      masterGain_ = std::clamp(command.value, 0.0, 4.0);
      break;
    case Command::Type::SafetyLimit: {
      const bool on = command.value != 0.0;
      if (on && !safetyLimitOn_)
        safetyLimit_.reset();
      safetyLimitOn_ = on;
      break;
    }
    case Command::Type::WorldPower: {
      const bool on = command.value != 0.0;
      // Particles in flight vanish, unless this is a Stage's world losing its power with Keep
      // Particles on (R13b). Sent again while off (the switch turned off, the world POWER switch
      // off outside), it clears them then.
      if (!on && command.x == 0.0)
        particleCount_ = 0;
      // The world POWER switch off clears the particles in every Stage too, kept or not (owner,
      // 2026-11-14).
      if (!on && command.x == 0.0)
        for (Engine* inner : stages_)
          if (inner)
            inner->applyNow(Command::worldPower(false));
      if (on == worldPower_)
        break;
      worldPower_ = on;
      // Counters start over, off (R2c, R2d)
      if (on)
        for (int k = 0; k < orderCount_; ++k) {
          blocks_[order_[k]].counterStep = 0;
          blocks_[order_[k]].counterHeardStep = -1;
          blocks_[order_[k]].counterFired = false;
        }
      if (!on) {  // everything the world was powering lets go at once
        for (int k = 0; k < orderCount_; ++k) {
          Block& b = blocks_[order_[k]];
          b.pulsePower = 0;
          b.pulseDelayCount = 0;  // a Pulse's waiting hits go too (R2b)
          if (b.type == BlockType::PowerLaser || b.type == BlockType::PowerSoundLaser)
            releaseLaser(b);
        }
      }
      recomputeStaticPower();
      break;
    }
    case Command::Type::Tempo: {  // host tempo/transport or the patch's tempo (SIMULATION-0003)
      const double was = tempo_;
      tempo_ = std::clamp(command.value, 20.0, 400.0);
      if (tempo_ != was)  // synced delays follow the tempo
        for (int k = 0; k < orderCount_; ++k) {
          Block& d = blocks_[order_[k]];
          if (d.type == BlockType::FxStereoDelay && d.params[P::FxStereoDelay::sync] != 0.0)
            configureDsp(d);
        }
      // c.x is the position *now* (sample_); beat_ is the position at the next tick, where the
      // simulation reads it. Transport start: the tick grid restarts here, so the next tick is now
      // and every take ticks alike.
      if (command.y != 0.0 && command.x >= 0.0) {
        tickOrigin_ = sample_;
        tickBase_ = tick_;
        resyncToTransport(command.x);
      }
      if (command.x >= 0.0)
        beat_ = command.x +
                static_cast<double>(tickSample(tick_) - sample_) / sampleRate_ * tempo_ / 60.0;
      for (Engine* inner : stages_)
        if (inner)
          inner->applyNow(command);  // inner worlds keep this one's tempo and transport
      break;
    }
    case Command::Type::Press: {  // only v1 Source subclasses (audio and power sources) power
                                  // themselves when pressed
      const int slot = slotOf(command.id);
      if (slot < 0)
        return;
      Block& b = blocks_[slot];
      if (b.kind() == BlockKind::AudioSource || b.kind() == BlockKind::PowerSource)
        b.pressPower = command.value != 0.0 ? 1 : 0;
      break;
    }
    case Command::Type::Reset: {          // R2c: the Counter panel's Reset
      if (command.id == kInvalidBlock) {  // R1b: the whole world starts over (CLEAR, opening a
                                          // patch): no particles left flying
        particleCount_ = 0;
        for (Engine* inner : stages_)
          if (inner)
            inner->applyNow(Command::reset(kInvalidBlock));
        break;
      }
      const int slot = slotOf(command.id);
      if (slot >= 0) {
        blocks_[slot].counterStep = 0;
        blocks_[slot].counterHeardStep = -1;
        blocks_[slot].counterFired = false;
        recomputeStaticPower();
      }
      break;
    }
    case Command::Type::Relink: {  // R4a: replays a saved connection order
      const int a = slotOf(command.id), b = slotOf(static_cast<BlockId>(command.value));
      if (a < 0 || b < 0 || !graph_.touch(a, b))
        return;
      chains_.rebuild(blocks_, graph_, order_, orderCount_);
      routingDirty_ = true;
      break;
    }
  }
}

// The Touchpad is a keyboard to the engine: its first params line up with the Computer
// Keyboard's.
static_assert(int{P::InputTouchpad::transpose} == int{P::InputComputerKeyboard::transpose} &&
                  int{P::InputTouchpad::glide} == int{P::InputComputerKeyboard::glide} &&
                  int{P::InputTouchpad::isPolyphonic} ==
                      int{P::InputComputerKeyboard::isPolyphonic} &&
                  int{P::InputTouchpad::polyphonic} == int{P::InputComputerKeyboard::polyphonic},
              "controller params must line up");
/// A controller's Mono/Poly. Stage In has no settings of its own: it plays as the controller
/// outside is set (owner, 2026-11-20), taken with each note sent in (outsideKeys_).

}  // namespace blokdust
