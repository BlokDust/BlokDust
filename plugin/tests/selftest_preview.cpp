#include <juce_audio_formats/juce_audio_formats.h>
#include <nlohmann/json.hpp>

#include <iostream>
#include <vector>

#include "Samples.h"

// --selftest-preview [url]: stream a Freesound preview (the default Sample's) as the sample
// search's preview does. Each decode keeps the frames the last one settled. Prints JSON.
int selftestPreview(const juce::String& url) {
  using blokdust::plugin::SampleLoader;
  const auto source =
      url.isNotEmpty()
          ? url.toStdString()
          : blokdust::plugin::defaultSound("source.sample")["preview"].get<std::string>();
  constexpr juce::int64 kUnsettled = 4096;
  std::vector<float> settled;
  int decodes = 0;
  bool grew = true, prefixSame = true, completed = false, failed = false;
  juce::int64 firstFrames = 0, lastFrames = 0;
  juce::WaitableEvent done;
  {
    SampleLoader loader;
    loader.streamUrl(
        source, 420000, [&](juce::AudioFormatReader* decoded, juce::int64 frames, bool complete) {
          if (!decoded) {
            failed = true;
            done.signal();
            return false;
          }
          ++decodes;
          if (decodes == 1)
            firstFrames = frames;
          grew = grew && frames >= lastFrames;
          lastFrames = frames;
          juce::AudioBuffer<float> audio(1, static_cast<int>(frames));
          decoded->read(&audio, 0, static_cast<int>(frames), 0, true, false);
          for (std::size_t i = 0; i < settled.size() && i < static_cast<std::size_t>(frames); ++i)
            if (settled[i] != audio.getSample(0, static_cast<int>(i)))
              prefixSame = false;
          const auto keep = complete ? frames : std::max<juce::int64>(0, frames - kUnsettled);
          settled.assign(audio.getReadPointer(0), audio.getReadPointer(0) + keep);
          if (complete) {
            completed = true;
            done.signal();
          }
          return !complete;
        });
    done.wait(30000);
  }
  const nlohmann::json checks = {{"decodedOnArrival", decodes > 1 && firstFrames < lastFrames},
                                 {"grew", grew},
                                 {"prefixSame", prefixSame},
                                 {"completed", completed && !failed}};
  bool ok = true;
  for (const auto& [name, passed] : checks.items())
    ok = ok && passed.get<bool>();
  std::cout << nlohmann::json{{"ok", ok},
                              {"checks", checks},
                              {"decodes", decodes},
                              {"firstFrames", firstFrames},
                              {"frames", lastFrames}}
                   .dump()
            << "\n";
  return ok ? 0 : 1;
}
