// Engine: each block's DSP set from its params (configureDsp, envelopeFor).
#include "engine_internal.hpp"

namespace blokdust {

void Engine::configureDsp(Block& block) noexcept BLOKDUST_NONBLOCKING {
  const double sr = sampleRate_;
  const auto& p = block.params;
  // Load-time params arrive as SetParam at the block's creation sample: they initialise, they do
  // not glide.
  const bool first = !block.dspConfigured || sample_ == block.addedAt;
  block.dspConfigured = true;
  using T = dsp::Biquad::Type;
  switch (block.type) {
    case BlockType::SourceTone:
    case BlockType::SourceSample:
    case BlockType::SourceNoise:
    case BlockType::SourceRecorder:
    case BlockType::SourceSampleGen:
    case BlockType::SourceGranular:
    case BlockType::SourceWavetable: {
      const int slot = static_cast<int>(&block - blocks_.data());
      for (int v = 0; v < kVoices; ++v) {
        Voice& vo = block.voices[static_cast<std::size_t>(v)];
        if (first)
          vo.env.configure({}, sr);
        if (block.type == BlockType::SourceTone)
          vo.osc.setWaveform(static_cast<dsp::Waveform>(
              std::clamp(static_cast<int>(p[P::SourceTone::waveform]), 0, 3)));
        if (block.type == BlockType::SourceWavetable) {  // a new block starts where it is
                                                         // set; later moves glide
          vo.tosc.setTable(std::clamp(static_cast<int>(std::lround(p[P::SourceWavetable::table])),
                                      0, dsp::TableBank::kTables - 1));
          vo.tosc.setGlide(gainGlide_);
          vo.tosc.setPosition(p[P::SourceWavetable::position], first);
        }
        if (block.type == BlockType::SourceNoise)
          vo.noise.setType(static_cast<int>(p[P::SourceNoise::waveform]));
        // Position only moves the read point: no re-pitch, so an LFO on it never cuts a glide
        // short.
        if (block.type == BlockType::SourceWavetable &&
            block.lastParam == P::SourceWavetable::position)
          continue;
        if (block.type != BlockType::SourceNoise)
          setPitch(slot, v, 0.0);  // v1 NoteUpdate: re-pitch with the new mods
      }
      break;
    }
    case BlockType::FxFilter: {
      // Type: Peak is v1's filter (Q 1 unless set). Gain is the Peak's gain, the
      // Low/High pass resonance (Web Audio's Q, in dB) or the Band pass level (a Web Audio band
      // pass has no gain).
      const int type = std::clamp(static_cast<int>(p[P::FxFilter::type]), 0, 3);
      const double hz = p[P::FxFilter::frequency], gain = p[P::FxFilter::gain],
                   q = p[P::FxFilter::Q];
      if (type == 1 || type == 2)
        block.filter.set(0, type == 1 ? T::Lowpass : T::Highpass, hz, gain, 0.0, sr);
      else
        block.filter.set(0, type == 3 ? T::Bandpass : T::Peaking, hz, q, gain, sr);
      block.filterLevel = type == 3 ? static_cast<float>(dmath::exp10(gain / 20.0)) : 1.0f;
      break;
    }
    case BlockType::FxEq:
      block.eq.set(0, T::Lowshelf, p[P::FxEq::frequency_1], p[P::FxEq::Q_1], p[P::FxEq::gain_1],
                   sr);
      block.eq.set(1, T::Peaking, p[P::FxEq::frequency_2], p[P::FxEq::Q_2], p[P::FxEq::gain_2], sr);
      block.eq.set(2, T::Peaking, p[P::FxEq::frequency_3], p[P::FxEq::Q_3], p[P::FxEq::gain_3], sr);
      block.eq.set(3, T::Highshelf, p[P::FxEq::frequency_4], p[P::FxEq::Q_4], p[P::FxEq::gain_4],
                   sr);
      break;
    case BlockType::FxVolume:
      block.volume.set(p[P::FxVolume::gain]);
      break;
    case BlockType::FxDistortion:
      block.distortion.set(p[P::FxDistortion::drive], p[P::FxDistortion::mix]);
      break;
    case BlockType::FxBitCrusher:
      block.crusher.set(p[P::FxBitCrusher::bits], p[P::FxBitCrusher::mix]);
      break;
    case BlockType::FxPhaser:
      block.phaser.configure(p[P::FxPhaser::rate], p[P::FxPhaser::depth],
                             p[P::FxPhaser::baseFrequency], p[P::FxPhaser::mix], sr, first);
      break;
    case BlockType::FxChorus:
      block.chorus.configure(p[P::FxChorus::rate], p[P::FxChorus::delayTime], p[P::FxChorus::depth],
                             p[P::FxChorus::feedback], sr, first);
      break;
    case BlockType::FxReverb:
      block.reverb.configure(p[P::FxReverb::mix], sr);
      if (sample_ == block.addedAt) {
        // v1 bug kept for parity: Reverb.Init calls new Tone.Freeverb(dampening, roomSize) but
        // Freeverb's arguments are (roomSize, dampening), so a freshly created or loaded v1 Reverb
        // runs with the two swapped. Moving a slider later (SetParam) sets the named one correctly.
        // Measured: matches v1 within 0.02 dB (SPEC-AUDIO-V1-PARITY).
        block.reverb.setRoomSize(p[P::FxReverb::dampening]);
        block.reverb.setDampening(p[P::FxReverb::roomSize]);
      } else if (block.lastParam == P::FxReverb::roomSize) {
        block.reverb.setRoomSize(p[P::FxReverb::roomSize]);
      } else if (block.lastParam == P::FxReverb::dampening) {
        block.reverb.setDampening(p[P::FxReverb::dampening]);
      }
      break;
    case BlockType::FxStereoDelay: {
      // Synced (owner, 2026-11-10): beats at the patch's or host's tempo, gliding to a new tempo as
      // to a new time.
      const double t =
          p[P::FxStereoDelay::sync] != 0.0
              ? std::min(p[P::FxStereoDelay::delayBeats] * 60.0 / tempo_, kMaxDelaySeconds)
              : std::clamp(p[P::FxStereoDelay::delayTime], 0.0, 0.5);
      block.pingpong.configure(t, p[P::FxStereoDelay::feedback], p[P::FxStereoDelay::mix], sr,
                               first);
      break;
    }
    case BlockType::FxAutoWah:
      block.autowah.configure(p[P::FxAutoWah::octaves], p[P::FxAutoWah::baseFrequency],
                              p[P::FxAutoWah::mix], p[P::FxAutoWah::attack],
                              p[P::FxAutoWah::release], sr);
      break;
    case BlockType::FxChomp:
      block.chomp.configure(p[P::FxChomp::rate], p[P::FxChomp::Q], p[P::FxChomp::gain], sr, first,
                            seed_ * 0x9E3779B97F4A7C15ULL + block.id);
      break;
    case BlockType::FxChopper:
      block.chopper.configure(p[P::FxChopper::rate], p[P::FxChopper::depth],
                              p[P::FxChopper::spread], static_cast<int>(p[P::FxChopper::waveform]),
                              p[P::FxChopper::mix], sr, first);
      break;
    case BlockType::FxPitchShifter:
      block.pitchshift.configure(p[P::FxPitchShifter::pitchOffset], p[P::FxPitchShifter::mix], sr,
                                 first);
      break;
    case BlockType::PowerSoundLaser: {  // Band: two biquads in series on what it hears (b.eq's left
                                        // pair)
      const int band = std::clamp(static_cast<int>(std::lround(p[P::PowerSoundLaser::band])), 0, 3);
      if (band == 1) {
        block.eq.l[0].set(T::Lowpass, 250.0, 0.0, 0.0, sr);
        block.eq.l[1].set(T::Lowpass, 250.0, 0.0, 0.0, sr);
      } else if (band == 2) {
        block.eq.l[0].set(T::Highpass, 250.0, 0.0, 0.0, sr);
        block.eq.l[1].set(T::Lowpass, 2500.0, 0.0, 0.0, sr);
      } else if (band == 3) {
        block.eq.l[0].set(T::Highpass, 2500.0, 0.0, 0.0, sr);
        block.eq.l[1].set(T::Highpass, 2500.0, 0.0, 0.0, sr);
      }
      break;
    }
    case BlockType::FxCompressor:
      if (block.poolIndex >= 0)
        compressors_[static_cast<std::size_t>(block.poolIndex)].setParams(
            std::clamp(p[P::FxCompressor::threshold], -100.0, 0.0),
            std::clamp(p[P::FxCompressor::knee], 0.0, 40.0),
            std::clamp(p[P::FxCompressor::ratio], 1.0, 20.0),
            std::clamp(p[P::FxCompressor::attack], 0.0, 1.0),
            std::clamp(p[P::FxCompressor::release], 0.01, 1.0));
      break;
    case BlockType::FxVibrato:
    case BlockType::FxScuzz: {
      const bool vib = block.type == BlockType::FxVibrato;
      const double rate = vib ? p[P::FxVibrato::rate] : p[P::FxScuzz::rate],
                   depth = vib ? p[P::FxVibrato::depth] : p[P::FxScuzz::depth];
      const auto wave = static_cast<dsp::Waveform>(std::clamp(
          static_cast<int>(vib ? p[P::FxVibrato::waveform] : p[P::FxScuzz::waveform]), 0, 3));
      if (first)
        block.lfo.set(rate, wave, 0, -depth, depth, sr);
      else {
        block.lfo.setRate(rate);
        block.lfo.setRange(-depth, depth);
        block.lfo.set(rate, wave, 0, -depth, depth, sr);
      }
      break;
    }
    default:
      break;
  }
}

/// The ADSR an Envelope block in `slot`'s chain imposes (v1 Envelope.UpdateConnections; the last
/// one in chain order wins), or the source default.
dsp::Envelope::Settings Engine::envelopeFor(int slot) const noexcept BLOKDUST_NONBLOCKING {
  dsp::Envelope::Settings s{};
  const int c = chains_.chainOf[static_cast<std::size_t>(slot)];
  if (c < 0)
    return s;
  const auto r = chains_.chains[static_cast<std::size_t>(c)];
  for (int m = 0; m < r.count; ++m) {
    const Block& block = blocks_[chains_.members[r.start + m]];
    if (block.type != BlockType::FxEnvelope)
      continue;
    s.attack = block.params[P::FxEnvelope::attack];
    s.decay = block.params[P::FxEnvelope::decay];
    s.sustain = block.params[P::FxEnvelope::sustain];
    s.release = block.params[P::FxEnvelope::release];
  }
  return s;
}

}  // namespace blokdust
