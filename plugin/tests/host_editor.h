// blokdust_host_test's editor checks (host_editor.cpp).
#pragma once

#include <juce_audio_processors/juce_audio_processors.h>

#include <functional>

#include <nlohmann/json.hpp>

struct EditorRun {
  juce::String diag;
  juce::String meterFile;  // --meter: the dB level the page's meter shows while the plugin plays
  bool reroute = false;    // --reroute: after the page turns the power off, the audio route
                           // changes (prepareToPlay again) and a second renders
  std::function<std::string()> patch;  // the patch the host would save now
  double sampleRate = 48000;
  int block = 512;
};

/// Open the editor, wait for the page's round-trip into `out["editor"]`, then run `run`'s checks.
int editorChecks(juce::AudioPluginInstance& plugin, const EditorRun& run, nlohmann::json& out);
