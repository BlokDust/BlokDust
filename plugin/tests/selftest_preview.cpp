#include <juce_audio_formats/juce_audio_formats.h>
#include <nlohmann/json.hpp>

#include <cmath>
#include <iostream>
#include <vector>

#include "Samples.h"

namespace {
struct Streamed {
  int decodes = 0;
  bool grew = true, prefixSame = true, completed = false, failed = false;
  juce::int64 firstFrames = 0, frames = 0;
};

// Stream `url` as the sample search's preview does: each decode must keep the frames the last
// one settled.
Streamed stream(const std::string& url) {
  constexpr juce::int64 kUnsettled = 4096;
  Streamed result;
  std::vector<float> settled;
  juce::WaitableEvent done;
  blokdust::plugin::SampleLoader loader;
  loader.streamUrl(
      url, 420000, [&](juce::AudioFormatReader* decoded, juce::int64 frames, bool complete) {
        if (!decoded) {
          result.failed = true;
          done.signal();
          return false;
        }
        if (++result.decodes == 1)
          result.firstFrames = frames;
        result.grew = result.grew && frames >= result.frames;
        result.frames = frames;
        juce::AudioBuffer<float> audio(1, static_cast<int>(frames));
        decoded->read(&audio, 0, static_cast<int>(frames), 0, true, false);
        for (std::size_t i = 0; i < settled.size() && i < static_cast<std::size_t>(frames); ++i)
          if (settled[i] != audio.getSample(0, static_cast<int>(i)))
            result.prefixSame = false;
        const auto keep = complete ? frames : std::max<juce::int64>(0, frames - kUnsettled);
        settled.assign(audio.getReadPointer(0), audio.getReadPointer(0) + keep);
        if (complete) {
          result.completed = true;
          done.signal();
        }
        return !complete;
      });
  done.wait(30000);
  return result;
}

juce::File sineWav(int frames) {
  const auto file = juce::File::createTempFile(".wav");
  juce::AudioBuffer<float> audio(1, frames);
  for (int i = 0; i < frames; ++i)
    audio.setSample(0, i, 0.5f * static_cast<float>(std::sin(i * 0.05)));
  juce::WavAudioFormat wav;
  std::unique_ptr<juce::OutputStream> out(new juce::FileOutputStream(file));
  std::unique_ptr<juce::AudioFormatWriter> writer(wav.createWriterFor(
      out,
      juce::AudioFormatWriterOptions{}.withSampleRate(48000).withNumChannels(1).withBitsPerSample(
          16)));
  if (writer)
    writer->writeFromAudioSampleBuffer(audio, 0, frames);
  return file;
}
}  // namespace

// --selftest-preview [mp3 url]: stream an MP3 (the default Sample's Freesound preview) as it
// arrives, and a WAV, which decodes once it has all arrived. Prints JSON.
int selftestPreview(const juce::String& url) {
  const auto mp3Url =
      url.isNotEmpty()
          ? url.toStdString()
          : blokdust::plugin::defaultSound("source.sample")["preview"].get<std::string>();
  const auto mp3 = stream(mp3Url);
  constexpr int kWavFrames = 48000;
  const auto wavFile = sineWav(kWavFrames);
  const auto wav = stream(juce::URL(wavFile).toString(false).toStdString());
  wavFile.deleteFile();
  const nlohmann::json checks = {
      {"decodedOnArrival", mp3.decodes > 1 && mp3.firstFrames < mp3.frames},
      {"grew", mp3.grew},
      {"prefixSame", mp3.prefixSame},
      {"completed", mp3.completed && !mp3.failed},
      {"wavWhole", wav.completed && !wav.failed && wav.decodes == 1 && wav.frames == kWavFrames}};
  bool ok = true;
  for (const auto& [name, passed] : checks.items())
    ok = ok && passed.get<bool>();
  std::cout << nlohmann::json{{"ok", ok},
                              {"checks", checks},
                              {"decodes", mp3.decodes},
                              {"firstFrames", mp3.firstFrames},
                              {"frames", mp3.frames},
                              {"wavFrames", wav.frames}}
                   .dump()
            << "\n";
  return ok ? 0 : 1;
}
