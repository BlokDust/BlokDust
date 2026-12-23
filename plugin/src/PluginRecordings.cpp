// The Recorder and SampleGen in the plugin (owner, Logic): their audio becomes a file the DAW
// project references.
#include "PatchFiles.h"
#include "PluginProcessor.h"

namespace blokdust::plugin {
namespace {
juce::File blokdustFolder(const char* sub) {
  auto dir = patchfiles::root().getChildFile(sub);  // ~/Music/BlokDust, or the App Group on iPad
  dir.createDirectory();
  return dir;
}
juce::File writeWav(const juce::File& dir, const juce::String& stem,
                    const std::vector<std::vector<float>>& ch, double sr) {
  if (ch.empty() || ch[0].empty())
    return {};
  auto file = dir.getNonexistentChildFile(
      stem + " " + juce::Time::getCurrentTime().formatted("%Y-%m-%d %H-%M-%S"), ".wav", false);
  juce::AudioBuffer<float> buf(static_cast<int>(ch.size()), static_cast<int>(ch[0].size()));
  for (std::size_t c = 0; c < ch.size(); ++c)
    buf.copyFrom(static_cast<int>(c), 0, ch[c].data(), static_cast<int>(ch[c].size()));
  juce::WavAudioFormat wav;
  std::unique_ptr<juce::OutputStream> out(new juce::FileOutputStream(file));
  std::unique_ptr<juce::AudioFormatWriter> writer(
      wav.createWriterFor(out, juce::AudioFormatWriterOptions{}
                                   .withSampleRate(sr)
                                   .withNumChannels(buf.getNumChannels())
                                   .withBitsPerSample(24)));
  if (!writer || !writer->writeFromAudioSampleBuffer(buf, 0, buf.getNumSamples()))
    return {};
  return file;
}
}  // namespace

void BlokDustProcessor::drainRecording() {
  int s1 = 0, n1 = 0, s2 = 0, n2 = 0;
  recFifo_.prepareToRead(recFifo_.getNumReady(), s1, n1, s2, n2);
  for (int c = 0; c < 2; ++c) {
    auto& channel = recorded_[static_cast<std::size_t>(c)];
    const float* data = recFifoBuf_.getReadPointer(c);
    channel.insert(channel.end(), data + s1, data + s1 + n1);
    channel.insert(channel.end(), data + s2, data + s2 + n2);
  }
  recFifo_.finishedRead(n1 + n2);
}

void BlokDustProcessor::setRecording(BlockId id, bool on, BlockId stage) {
  if (on) {
    if (recording_.load() || sampleRate_ <= 0.0)
      return;
    recorded_[0].clear();
    recorded_[1].clear();
    recFifo_.reset();
    recordingBlock_ = id;
    recordingStage_ = stage;
    recording_.store(true);
    recDrain_.startTimerHz(20);
    return;
  }
  if (!recording_.exchange(false))
    return;
  recDrain_.stopTimer();
  drainRecording();
  const auto file = writeWav(blokdustFolder("Recordings"), "BlokDust Recording",
                             {recorded_[0], recorded_[1]}, sampleRate_);
  recorded_[0].clear();
  recorded_[1].clear();
  if (file.existsAsFile())
    loadFile(recordingBlock_, file, recordingStage_);
}

void BlokDustProcessor::useGenerated(BlockId id, const std::vector<float>& mono, double sampleRate,
                                     BlockId stage) {
  const auto file = writeWav(blokdustFolder("SampleGen"), "BlokDust SampleGen", {mono}, sampleRate);
  if (file.existsAsFile())
    loadFile(id, file, stage);
}

}  // namespace blokdust::plugin
