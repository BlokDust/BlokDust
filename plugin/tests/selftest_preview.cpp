#include <juce_audio_formats/juce_audio_formats.h>
#include <nlohmann/json.hpp>

#include <atomic>
#include <chrono>
#include <cmath>
#include <iostream>
#include <thread>
#include <vector>

#include "PreviewLink.h"
#include "Samples.h"

namespace {
struct Streamed {
  int decodes = 0;
  bool grew = true, prefixSame = true, completed = false, failed = false;
  juce::int64 firstFrames = 0, frames = 0;
};

// Stream `url` as the sample search's preview does: each decode must keep the frames the last
// one settled.
Streamed stream(const std::string& url, std::int64_t maxBytes = 420000) {
  constexpr juce::int64 kUnsettled = 4096;
  Streamed result;
  std::vector<float> settled;
  juce::WaitableEvent done;
  blokdust::plugin::SampleLoader loader;
  loader.streamUrl(
      url, maxBytes, [] { return true; },
      [&](juce::AudioFormatReader* decoded, juce::int64 frames, bool complete) {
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

// Whether a download nobody wants ends without decoding anything.
bool unwantedStops(const std::string& url) {
  juce::WaitableEvent asked;
  std::atomic<bool> progressed{false};
  {
    blokdust::plugin::SampleLoader loader;
    loader.streamUrl(
        url, 420000,
        [&] {
          asked.signal();
          return false;
        },
        [&](juce::AudioFormatReader*, juce::int64, bool) {
          progressed = true;
          return false;
        });
    if (!asked.wait(5000))
      return false;
  }
  return !progressed;
}

// Closing the link while a callback runs waits for that callback, and later ones never run.
bool closeWaitsForCallback() {
  blokdust::plugin::PreviewLink link;
  juce::WaitableEvent running, finish;
  std::atomic<bool> finished{false}, closed{false}, closedEarly{false}, ranAfter{false};
  std::thread callback([&] {
    link.run(link.current(), [&] {
      running.signal();
      finish.wait(5000);
      closedEarly = closed.load();
      finished = true;
    });
  });
  running.wait(5000);
  std::thread destroyer([&] {
    link.close();
    closed = true;
  });
  std::this_thread::sleep_for(std::chrono::milliseconds(100));
  finish.signal();
  callback.join();
  destroyer.join();
  link.run(link.current(), [&] { ranAfter = true; });
  return finished && !closedEarly && !ranAfter;
}

bool onlyFreesoundHttps() {
  using blokdust::plugin::onFreesoundCdn;
  return onFreesoundCdn("https://cdn.freesound.org/previews/1/1_2-hq.mp3") &&
         !onFreesoundCdn("http://cdn.freesound.org/previews/1/1_2-hq.mp3") &&
         !onFreesoundCdn("https://cdn.freesound.org.example.com/1.mp3") &&
         !onFreesoundCdn("https://cdn.freesound.org@example.com/1.mp3") &&
         !onFreesoundCdn("file:///tmp/1.mp3") && !onFreesoundCdn("");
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

// --selftest-preview <mp3 url>: stream an MP3 as it arrives, and a WAV, which decodes once it has
// all arrived. Prints JSON.
int selftestPreview(const juce::String& url) {
  const auto mp3Url = url.toStdString();
  const auto mp3 = stream(mp3Url);
  const auto capped = stream(mp3Url, 40000);
  constexpr int kWavFrames = 48000;
  const auto wavFile = sineWav(kWavFrames);
  const auto wav = stream(juce::URL(wavFile).toString(false).toStdString());
  wavFile.deleteFile();
  const nlohmann::json checks = {
      {"decodedOnArrival", mp3.decodes > 1 && mp3.firstFrames < mp3.frames},
      {"grew", mp3.grew},
      {"prefixSame", mp3.prefixSame},
      {"completed", mp3.completed && !mp3.failed},
      {"cappedAtMaxBytes", capped.completed && capped.frames < mp3.frames * 2 / 3},
      {"unwantedStops", unwantedStops(mp3Url)},
      {"closeWaitsForCallback", closeWaitsForCallback()},
      {"onlyFreesoundHttps", onlyFreesoundHttps()},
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
