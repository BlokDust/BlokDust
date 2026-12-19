// blokdust_host_test --editor: open the real WebView editor and check what it shows while the
// plugin plays.
#include <juce_audio_processors/juce_audio_processors.h>
#include <juce_gui_basics/juce_gui_basics.h>

#include <iostream>

#include <nlohmann/json.hpp>

#include "host_editor.h"

namespace {

void pump(int ms) {
  juce::MessageManager::getInstance()->runDispatchLoopUntil(ms);
}

float renderPeak(juce::AudioPluginInstance& plugin, double sampleRate, int block, double seconds,
                 double measureFrom) {
  juce::AudioBuffer<float> buf(2, block);
  juce::MidiBuffer midi;
  float peak = 0;
  for (long done = 0; done < static_cast<long>(sampleRate * seconds); done += block) {
    buf.clear();
    midi.clear();
    plugin.processBlock(buf, midi);
    if (done >= static_cast<long>(sampleRate * measureFrom))
      peak = std::max(peak, buf.getMagnitude(0, block));
  }
  return peak;
}

nlohmann::json meterLevel(juce::AudioPluginInstance& plugin, const EditorRun& run) {
  const juce::File file(run.meterFile);
  juce::AudioBuffer<float> buf(2, run.block);
  juce::MidiBuffer midi;
  for (int i = 0; i < 1000 && !file.existsAsFile(); ++i) {
    buf.clear();
    midi.clear();
    plugin.processBlock(buf, midi);
    pump(10);
  }
  if (!file.existsAsFile())
    return "timeout";
  return nlohmann::json::parse(file.loadFileAsString().toStdString(), nullptr, false);
}

}  // namespace

int editorChecks(juce::AudioPluginInstance& plugin, const EditorRun& run, nlohmann::json& out) {
  const juce::File diag(run.diag);
  diag.deleteFile();
  if (run.meterFile.isNotEmpty())
    juce::File(run.meterFile).deleteFile();
  std::unique_ptr<juce::AudioProcessorEditor> editor(plugin.createEditorAndMakeActive());
  if (!editor) {
    std::cerr << "error: no editor\n";
    return 1;
  }
  editor->setOpaque(true);
  editor->addToDesktop(juce::ComponentPeer::windowHasTitleBar);
  editor->setVisible(true);
  for (int i = 0; i < 150 && !diag.existsAsFile(); ++i)
    pump(100);
  out["editor"] = diag.existsAsFile() ? nlohmann::json::parse(diag.loadFileAsString().toStdString())
                                      : nlohmann::json("timeout");
  if (run.meterFile.isNotEmpty())
    out["meterLevel"] = meterLevel(plugin, run);
  if (run.patch)
    out["patchTempo"] = nlohmann::json::parse(run.patch(), nullptr, false).value("tempo", -1.0);
  if (run.reroute) {
    pump(1500);
    out["offPeak"] = renderPeak(plugin, run.sampleRate, run.block, 4, 0.5);
    plugin.releaseResources();
    plugin.prepareToPlay(run.sampleRate, run.block);
    out["reroutedPeak"] = renderPeak(plugin, run.sampleRate, run.block, 4, 0);
  }
  plugin.editorBeingDeleted(editor.get());
  editor.reset();
  return 0;
}
