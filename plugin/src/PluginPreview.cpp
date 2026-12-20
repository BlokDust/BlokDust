// The sample search's preview: a Freesound preview streamed into a voice outside the patch.
#include <cmath>

#include "PluginEditor.h"
#include "PluginProcessor.h"

namespace blokdust::plugin {

namespace {
constexpr std::int64_t kBytesPerSecond = 40000;
constexpr juce::int64 kUnsettledFrames = 4096;
}  // namespace

void BlokDustProcessor::previewUrl(const std::string& url, int ticket) {
  stopPreview();
  const int gen = previewGen_.load();
  const auto maxBytes =
      static_cast<std::int64_t>(std::ceil(Preview::kMaxSeconds + 0.5)) * kBytesPerSecond;
  loader_.streamUrl(
      url, maxBytes,
      [this, gen, ticket, audio = std::shared_ptr<PreviewAudio>()](
          juce::AudioFormatReader* decoded, juce::int64 frames, bool complete) mutable {
        if (previewGen_.load() != gen)
          return false;
        if (!audio) {
          if (!decoded) {
            juce::MessageManager::callAsync([this, gen, ticket] {
              if (previewGen_.load() == gen)
                endPreview(ticket);
            });
            return false;
          }
          audio = std::make_shared<PreviewAudio>();
        }
        return streamPreview(audio, gen, ticket, decoded, frames, complete);
      });
}

bool BlokDustProcessor::streamPreview(const std::shared_ptr<PreviewAudio>& audio, int gen,
                                      int ticket, juce::AudioFormatReader* decoded,
                                      juce::int64 frames, bool complete) {
  auto& source = audio->source;
  if (!decoded) {
    source.complete.store(true, std::memory_order_release);
    return false;
  }
  if (source.capacity == 0) {
    const int channels = std::min(2, static_cast<int>(decoded->numChannels));
    const auto capacity = static_cast<int>(std::floor(Preview::kMaxSeconds * decoded->sampleRate));
    audio->audio.setSize(channels, capacity);
    source.left = audio->audio.getReadPointer(0);
    source.right = channels > 1 ? audio->audio.getReadPointer(1) : nullptr;
    source.sampleRate = decoded->sampleRate;
    source.capacity = static_cast<std::uint32_t>(capacity);
    juce::MessageManager::callAsync([this, gen, ticket, audio] {
      if (previewGen_.load() != gen)
        return;
      {
        const juce::ScopedLock lock(getCallbackLock());
        preview_.play(&audio->source);
        previewTicket_.store(ticket);
      }
      previewAudio_ = audio;
    });
  }
  const auto settled = complete ? frames : frames - kUnsettledFrames;
  const auto upTo = std::min<juce::int64>(source.capacity, settled);
  if (upTo > audio->written) {
    const auto from = static_cast<int>(audio->written);
    decoded->read(&audio->audio, from, static_cast<int>(upTo) - from, from, true,
                  audio->audio.getNumChannels() > 1);
    audio->written = static_cast<std::uint32_t>(upTo);
    source.ready.store(audio->written, std::memory_order_release);
  }
  if (complete || audio->written >= source.capacity) {
    source.complete.store(true, std::memory_order_release);
    return false;
  }
  return true;
}

void BlokDustProcessor::stopPreview() {
  endPreview(0);
}

void BlokDustProcessor::endPreview(int ticket) {
  ++previewGen_;
  {
    const juce::ScopedLock lock(getCallbackLock());
    preview_.play(nullptr);
    previewTicket_.store(ticket);
  }
  previewAudio_.reset();
}

void BlokDustEditor::startPreview(const juce::var& message) {
  proc_.previewUrl(message.getProperty("url", "").toString().toStdString(),
                   static_cast<int>(message.getProperty("ticket", 0)));
}

}  // namespace blokdust::plugin
