// Engine: power and hits: pulses, particles striking blocks, logic blocks, lasers.
#include "engine_internal.hpp"

namespace blokdust {

// ---------------------------------------------------------------------------------------------------------------
// simulation (SPEC-SIMULATION-POWER-AND-PARTICLES)
// ---------------------------------------------------------------------------------------------------------------

void Engine::pulse(Block& block, int ticks) noexcept {
  if (block.pulsePower >= kMaxPulsesPerBlock)
    return;
  block.pulseEndTick[block.pulsePower++] = tick_ + static_cast<std::uint32_t>(std::max(1, ticks));
}

void Engine::emit(Block& block) noexcept BLOKDUST_NONBLOCKING {
  emit(block, block.params[P::PowerEmitter::angle]);
}

void Engine::emit(Block& block, double angleDeg) noexcept BLOKDUST_NONBLOCKING {
  if (particleCount_ >= kMaxParticles)
    return;
  const double angle = angleDeg * kDegToRad;
  const double speed = block.params[P::PowerEmitter::speed];          // v1 units per frame
  const double range = block.params[P::PowerEmitter::range];          // v1 units
  const double perTick = speed / kV1UnitsPerGrid / kTicksPerV1Frame;  // grid units per tick
  Particle& particle = particles_[particleCount_++];
  particle.x = block.x;
  particle.y = block.y;
  particle.vx = dmath::cos(angle) * perTick;
  particle.vy = dmath::sin(angle) * perTick;
  particle.life = static_cast<int>(std::lround(range / speed)) * kTicksPerV1Frame;
  particle.size = 2.0f + rng_.nextFloat();
  particle.fresh = true;
  log(Event::Type::Emit, block.id);
}

void Engine::particleHit(Block& block) noexcept BLOKDUST_NONBLOCKING {
  if (block.kind() == BlockKind::Logic) {
    logicHit(block);
    return;
  }
  // SIMULATION-0008 (owner, 2026-11-14; v1 only lengthened the note): a hit on a source that only
  // earlier hits are holding strikes it again, so fast particles play every note (a new Random Note
  // pick each time). SIMULATION-0008/0012: a hit on what earlier hits hold strikes or fires it
  // again.
  strikeAgain(block);
  pulse(block, kPulseTicks);  // sources (incl. lasers) get a momentary pulse of power
}

/// Strike a pulse-held source again (SIMULATION-0008): the power voice's envelope starts over (a
/// sampler from its start); an arranged source lets its notes go and plays them as a new trigger.
void Engine::restrike(int slot) noexcept BLOKDUST_NONBLOCKING {
  Block& block = blocks_[static_cast<std::size_t>(slot)];
  if (block.type == BlockType::SourceStage)
    return;
  if (block.arranged) {
    for (int v = 0; v < kVoices; ++v)
      if (block.voices[static_cast<std::size_t>(v)].active)
        releaseVoice(slot, v);
    arrange(slot, true);
    return;
  }
  if (block.monoVoice < 0)
    return;
  Voice& vo = block.voices[static_cast<std::size_t>(block.monoVoice)];
  if (!vo.active || vo.controller != 0)
    return;  // a key has the voice: power only keeps it
  block.envFromChain = true;
  vo.env.configure(envelopeFor(slot), sampleRate_);
  vo.env.gateOn();
  vo.trigTick = tick_;
  if (isSampler(block.type)) {
    vo.playhead = block.params[P::SourceSample::startPosition] * block.sampleRate;
    vo.samplePlaying = block.sampleFrames > 0;
  }
  log(Event::Type::GateOn, block.id);
}

/// Only hits (particles' pulses, beams) hold this Emitter or Laser running: no Power, Toggle,
/// press, key or Self Powered (SIMULATION-0012).
bool Engine::heldOnlyByHits(const Block& block) noexcept {
  if (block.staticPower != 0 || block.pressPower != 0 || block.keyPower != 0)
    return false;
  if (block.type == BlockType::PowerLaser)
    return block.params[P::PowerLaser::selfPoweredMode] == 0.0;
  if (block.type == BlockType::PowerEmitter)
    return block.params[P::PowerEmitter::selfPoweredMode] == 0.0;
  return false;
}

/// A pulse arrives (a particle, a Pulse or a Counter firing) at a block earlier hits are holding
/// (SIMULATION-0008, SIMULATION-0012): a source is struck again; an Emitter or Laser fires again.
/// Call before adding the pulse.
void Engine::strikeAgain(Block& block) noexcept {
  if (block.kind() == BlockKind::AudioSource) {
    if (block.powerOn && block.staticPower == 0 && block.laserPower == 0 && block.pressPower == 0)
      block.restrike = true;
  } else if (block.power() > 0 && heldOnlyByHits(block))
    block.restrike = true;
}

/// A beam fired again reaches a block it was already on (SIMULATION-0012): a source held only by
/// hits plays again (as SIMULATION-0008); an Emitter or Laser held only by hits fires again.
void Engine::beamStrike(Block& block) noexcept {
  if (block.kind() == BlockKind::AudioSource) {
    if (block.powerOn && block.staticPower == 0 && block.pressPower == 0)
      block.restrike = true;
  } else if (heldOnlyByHits(block))
    block.restrike = true;
}

/// A Gate is open (R5c, SIMULATION-0011) while a power block powers it; `invert` swaps that. Never
/// switched by hits.
bool Engine::gateOpen(const Block& block) const noexcept BLOKDUST_NONBLOCKING {
  const bool powered = worldPower_ && block.staticPower + block.pulsePower > 0;
  return powered != (block.params[P::PowerGate::invert] != 0.0);
}

/// A Power with Hits Cut Power (SIMULATION-0009): hits cut it, rather than pass through.
bool Engine::gapsOnHit(const Block& block) noexcept BLOKDUST_NONBLOCKING {
  return block.type == BlockType::PowerPower && block.params[P::PowerPower::cutByHits] != 0.0;
}

/// A particle on a Power with Hits Cut Power: no power from it for a hit's length (kPulseSeconds,
/// as a particle's hit on a source), so its sources let go and are struck again when it comes back.
/// A hit during a cut starts it over.
void Engine::powerGap(Block& block) noexcept BLOKDUST_NONBLOCKING {
  log(Event::Type::Logic, block.id);
  block.gapUntil = tick_ + static_cast<std::uint32_t>(kPulseTicks);
  recomputeStaticPower();
}

void Engine::logicHit(Block& block) noexcept BLOKDUST_NONBLOCKING {
  if (block.type == BlockType::PowerToggle) {
    block.params[P::PowerToggle::logic] = block.params[P::PowerToggle::logic] != 0.0 ? 0.0 : 1.0;
    log(Event::Type::Logic, block.id);
    recomputeStaticPower();
    return;
  }
  if (block.type == BlockType::PowerPulse) {
    log(Event::Type::Logic, block.id);
    // R2b (SIMULATION-0010): with a Delay, the hit waits that long (`delayBeats` at the
    // tempo when synced); each hit keeps its own wait, up to kMaxPulseDelays at once. 0 is v1: at
    // once.
    const bool synced = block.params[P::PowerPulse::sync] != 0.0;
    const double wait = std::clamp(synced ? block.params[P::PowerPulse::delayBeats] * 60.0 / tempo_
                                          : block.params[P::PowerPulse::delay],
                                   0.0, 60.0);
    const long ticks = std::lround(wait * kTickRate);
    if (ticks <= 0) {
      firePulse(block);
      return;
    }
    if (block.pulseDelayCount < kMaxPulseDelays)
      block.pulseFireTick[static_cast<std::size_t>(block.pulseDelayCount++)] =
          tick_ + static_cast<std::uint32_t>(ticks);
    return;
  }
  if (block.type ==
      BlockType::PowerCounter) {  // R2c: a switch with steps; on while its step is active
    log(Event::Type::Logic, block.id);
    const bool was = block.counterFired;
    if (advanceCounter(block) != was)
      recomputeStaticPower();
    return;
  }
  if (block.type ==
      BlockType::PowerChance) {  // R2d: a switch set by a roll; on while the last hit's roll passed
    log(Event::Type::Logic, block.id);
    const bool was = block.counterFired;
    block.counterFired = chanceRoll(block);
    log(block.counterFired ? Event::Type::Pass : Event::Type::Block, block.id);
    if (block.counterFired != was)
      recomputeStaticPower();
  }
}

/// A Pulse fires: v1 Pulse powers the connected sources for `pulseLength` s (its slider); synced,
/// `pulseBeats` at the current tempo.
void Engine::firePulse(Block& block) noexcept BLOKDUST_NONBLOCKING {
  pulseConnected(
      block,
      static_cast<int>(std::lround((block.params[P::PowerPulse::sync] != 0.0
                                        ? block.params[P::PowerPulse::pulseBeats] * 60.0 / tempo_
                                        : block.params[P::PowerPulse::pulseLength]) *
                                   kTickRate)));
}

/// Power the blocks connected to power block `b` for `ticks`.
void Engine::pulseConnected(Block& block, int ticks) noexcept {
  const auto& row = graph_.row(slotOf(block.id));
  for (int k = 0; k < orderCount_; ++k) {
    Block& s = blocks_[order_[k]];
    if (row[order_[k]] && takesPower(s.kind())) {
      strikeAgain(s);
      pulse(s, ticks);
    }  // SIMULATION-0012
  }
}

void Engine::releaseLaser(Block& laser) noexcept BLOKDUST_NONBLOCKING {
  for (int k = 0; k < orderCount_; ++k) {
    Block& block = blocks_[order_[k]];
    if (laser.laserHits[static_cast<std::size_t>(order_[k])] && block.kind() != BlockKind::Logic &&
        block.laserPower > 0)
      block.laserPower--;
  }
  laser.laserHits.reset();
  laser.beamOn = false;
}

static_assert(int{P::PowerSoundLaser::angle} == int{P::PowerLaser::angle} &&
                  int{P::PowerSoundLaser::range} == int{P::PowerLaser::range},
              "the Sound Laser's beam params line up with the Laser's");

/// SPEC-SIMULATION R7–R10. Beams are recomputed every tick in creation order, so a laser powered by
/// an earlier laser this tick fires this tick. Unlike v1, the beam stops at the *nearest* Void
/// before any block is tested.
void Engine::runLasers() noexcept BLOKDUST_NONBLOCKING {
  beamCount_ = 0;
  // Hits Cut Power: a Power gives no power while any beam touches it (owner, 2026-11-20), worked
  // out afresh each tick.
  std::bitset<kMaxBlocks> wasCut;
  for (int k = 0; k < orderCount_; ++k) {
    Block& block = blocks_[order_[k]];
    wasCut[static_cast<std::size_t>(order_[k])] = block.beamCut;
    block.beamCut = false;
  }
  struct Recheck {
    Engine& e;
    const std::bitset<kMaxBlocks>& was;
    ~Recheck() {
      for (int k = 0; k < e.orderCount_; ++k)
        if (e.blocks_[e.order_[k]].beamCut != was[static_cast<std::size_t>(e.order_[k])]) {
          e.recomputeStaticPower();
          return;
        }
    }
  } recheck{*this, wasCut};
  for (int k = 0; k < orderCount_; ++k) {
    Block& l = blocks_[order_[k]];
    const bool sound = l.type == BlockType::PowerSoundLaser;  // its beam is gated by what it hears
    if (l.type != BlockType::PowerLaser && !sound)
      continue;
    const bool running =
        worldPower_ &&
        (sound ? l.listenOn : l.params[P::PowerLaser::selfPoweredMode] != 0.0 || l.power() > 0);
    const bool again =
        l.restrike;  // fired again (SIMULATION-0012): what the beam is on is hit again
    l.restrike = false;
    if (!running) {
      l.laserTurning = false;
      if (l.laserHits.any() || l.beamOn)
        releaseLaser(l);
      continue;
    }
    // v1 rotates only while *powered* (IsPowered: PowerAmount > 0), not when merely self-powered.
    const double rotate =
        sound
            ? 0.0
            : l.params[P::PowerLaser::rotate];  // the Sound Laser does not turn (owner, 2026-11-14)
    const bool synced = !sound && l.params[P::PowerLaser::sync] != 0.0;
    // Restart (R9a): each time it starts turning (synced: running; free: powered) it starts again
    // from its Angle.
    const bool turning = synced || l.power() > 0;
    if (turning && !l.laserTurning && !sound && l.params[P::PowerLaser::restart] != 0.0) {
      l.laserBeat0 = beat_;
      if (!synced)
        l.params[P::PowerLaser::angle] = l.laserAngle0;
    }
    l.laserTurning = turning;
    if (synced) {
      // Synced (owner): one full turn every |turnBeats| (negative: anticlockwise), locked to the
      // beat: at beat 0 it points at the Angle set, so every take from the same position turns the
      // same (owner review 2). With Restart, it points at the Angle set when it starts turning
      // instead (R9a).
      const double tb = l.params[P::PowerLaser::turnBeats];
      const double since = l.params[P::PowerLaser::restart] != 0.0 ? beat_ - l.laserBeat0 : beat_;
      double a =
          std::fmod(l.laserAngle0 +
                        (tb < 0.0 ? -360.0 : 360.0) * since / std::max(0.25, std::abs(tb)) + 270.0,
                    360.0);
      if (a <= 0.0)
        a += 360.0;
      l.params[P::PowerLaser::angle] = a - 270.0;
    } else if (l.power() > 0 && std::lround(rotate) != 0) {
      double a = l.params[P::PowerLaser::angle] + rotate / 100.0 / kTicksPerV1Frame;
      if (a > 90.0)
        a -= 360.0;
      if (a < -270.0)
        a += 360.0;
      l.params[P::PowerLaser::angle] = a;
    }
    const double len = l.params[P::PowerLaser::range] / kV1UnitsPerGrid;
    std::bitset<kMaxBlocks> hits;
    double stop = 1.0;
    traceBeam(order_[k], l.params[P::PowerLaser::angle], len, hits, stop);
    for (int i = 0; i < orderCount_; ++i)
      if (hits[static_cast<std::size_t>(order_[i])] && gapsOnHit(blocks_[order_[i]]))
        blocks_[order_[i]].beamCut = true;
    for (int i = 0; i < orderCount_; ++i) {  // newly hit, in creation order
      const int s = order_[i];
      const bool was = l.laserHits[static_cast<std::size_t>(s)];
      if (!hits[static_cast<std::size_t>(s)] || (was && !again))
        continue;
      Block& b = blocks_[s];
      log(Event::Type::Hit, b.id, l.id);
      if (gapsOnHit(b))
        log(Event::Type::Logic, b.id);  // a beam arriving cuts it (beamCut below), logged once
      else if (b.kind() == BlockKind::Logic)
        logicHit(b);
      else if (was)
        beamStrike(b);
      else
        b.laserPower++;
    }
    for (int i = 0; i < orderCount_; ++i) {  // no longer hit: release continuous power
      const int s = order_[i];
      if (l.laserHits[static_cast<std::size_t>(s)] && !hits[static_cast<std::size_t>(s)] &&
          blocks_[s].kind() != BlockKind::Logic && blocks_[s].type != BlockType::PowerPower &&
          blocks_[s].laserPower > 0)
        blocks_[s].laserPower--;
    }
    l.laserHits = hits;
    l.beamOn = true;
    l.beamLength = len * stop;
  }
}

/// A Counter takes one hit (R2c): the Euclidean pattern E(hits, steps), read from `rotate`, one
/// step per hit, unless its steps were set by hand (`pattern` ≥ 0). Returns whether the step was
/// active.
bool Engine::advanceCounter(Block& block) noexcept BLOKDUST_NONBLOCKING {
  const int steps =
      std::clamp(static_cast<int>(std::lround(block.params[P::PowerCounter::steps])), 1, 16);
  const int hits =
      std::clamp(static_cast<int>(std::lround(block.params[P::PowerCounter::hits])), 0, steps);
  const int rotate =
      std::clamp(static_cast<int>(std::lround(block.params[P::PowerCounter::rotate])), 0, 15);
  const int at = (block.counterStep % steps + rotate) % steps;
  const long mask = std::lround(block.params[P::PowerCounter::pattern]);
  const bool active = mask >= 0 ? ((mask >> (block.counterStep % steps)) & 1) != 0
                                : (at * hits) % steps < hits;  // steps set by hand win
  block.counterHeardStep = block.counterStep % steps;
  block.counterStep = (block.counterStep % steps + 1) % steps;
  block.counterFired = active;
  return active;
}

/// A Chance rolls for one hit (R2d): its own random stream (seeded by block id, as Granular's
/// grains, so the patch seed stays visual-only).
bool Engine::chanceRoll(Block& block) noexcept BLOKDUST_NONBLOCKING {
  return static_cast<double>(block.grainRng.nextFloat()) < block.params[P::PowerChance::chance];
}

}  // namespace blokdust
