// The sample search's preview: a Freesound preview streamed into a voice outside the patch.
#include <cmath>

#include "PluginEditor.h"
#include "PluginProcessor.h"

namespace blokdust::plugin {

namespace {
constexpr std::int64_t kBytesPerSecond = 40000;
constexpr juce::int64 kUnsettledFrames = 4096;

bool fill(PreviewSource& source, juce::AudioBuffer<float>& audio, std::uint32_t& written,
          juce::AudioFormatReader& decoded, juce::int64 frames, bool complete) {
  const auto settled = complete ? frames : frames - kUnsettledFrames;
  const auto upTo = std::min<juce::int64>(source.capacity, settled);
  if (upTo > written) {
    const auto from = static_cast<int>(written);
    decoded.read(&audio, from, static_cast<int>(upTo) - from, from, true,
                 audio.getNumChannels() > 1);
    written = static_cast<std::uint32_t>(upTo);
    source.ready.store(written, std::memory_order_release);
  }
  if (complete || written >= source.capacity) {
    source.complete.store(true, std::memory_order_release);
    return false;
  }
  return true;
}
}  // namespace

BlokDustProcessor::~BlokDustProcessor() {
  previewLink_->alive.store(false);
  ++previewLink_->gen;
}

void BlokDustProcessor::previewUrl(const std::string& url, int ticket) {
  stopPreview();
  const auto link = previewLink_;
  const int gen = link->gen.load();
  const auto maxBytes =
      static_cast<std::int64_t>(std::ceil(Preview::kMaxSeconds + 0.5)) * kBytesPerSecond;
  const auto current = [link, gen] {
    return link->alive.load() && link->gen.load() == gen;
  };
  loader_.streamUrl(
      url, maxBytes,
      [this, current, ticket, audio = std::shared_ptr<PreviewAudio>()](
          juce::AudioFormatReader* decoded, juce::int64 frames, bool complete) mutable {
        if (!current())
          return false;
        if (!decoded) {
          if (audio) {
            audio->source.complete.store(true, std::memory_order_release);
            return false;
          }
          juce::MessageManager::callAsync([this, current, ticket] {
            if (current())
              endPreview(ticket);
          });
          return false;
        }
        if (!audio) {
          audio = std::make_shared<PreviewAudio>();
          const int channels = std::min(2, static_cast<int>(decoded->numChannels));
          const auto capacity =
              static_cast<int>(std::floor(Preview::kMaxSeconds * decoded->sampleRate));
          audio->audio.setSize(channels, capacity);
          auto& source = audio->source;
          source.left = audio->audio.getReadPointer(0);
          source.right = channels > 1 ? audio->audio.getReadPointer(1) : nullptr;
          source.sampleRate = decoded->sampleRate;
          source.capacity = static_cast<std::uint32_t>(capacity);
          juce::MessageManager::callAsync([this, current, ticket, audio] {
            if (current())
              startPlaying(audio, ticket);
          });
        }
        return fill(audio->source, audio->audio, audio->written, *decoded, frames, complete);
      });
}

void BlokDustProcessor::startPlaying(const std::shared_ptr<PreviewAudio>& audio, int ticket) {
  {
    const juce::ScopedLock lock(getCallbackLock());
    preview_.play(&audio->source);
    previewTicket_.store(ticket);
  }
  previewAudio_ = audio;
}

void BlokDustProcessor::stopPreview() {
  endPreview(0);
}

void BlokDustProcessor::endPreview(int ticket) {
  ++previewLink_->gen;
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
