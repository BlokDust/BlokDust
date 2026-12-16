// The plugin's Stage worlds: their engines, the keys of their blocks, their macros.
#include <cmath>

#include "PluginProcessor.h"
#include "StageWorlds.h"

namespace blokdust::plugin {

EngineConfig BlokDustProcessor::childConfig() const {
  EngineConfig config;
  config.sampleRate = static_cast<int>(std::lround(sampleRate_));
  config.seed = seed_;
  config.hostInput = true;
  return config;
}

std::string BlokDustProcessor::keyOf(BlockId stage, BlockId id) const {
  if (stage == 0)
    return keyOf(id);
  const auto sk = keyOf(stage);
  const auto it = stages_.allKeys().find(stage);
  if (sk.empty() || it == stages_.allKeys().end())
    return {};
  const auto k = it->second.find(id);
  return k == it->second.end() ? std::string{} : sk + "/" + k->second;
}

BlokDustProcessor::Where BlokDustProcessor::locate(const std::string& key) const {
  const auto slash = key.find('/');
  if (slash == std::string::npos)
    return {engine_.get(), idOf(key), 0};
  const BlockId st = idOf(key.substr(0, slash));
  Engine* engine = stages_.find(st);
  const auto it = stages_.allKeys().find(st);
  if (!engine || it == stages_.allKeys().end())
    return {};
  for (const auto& [id, k] : it->second)
    if (k == key.substr(slash + 1))
      return {engine, id, st};
  return {};
}

void BlokDustProcessor::setStageView(BlockId stage) {
  if (stage != 0 && (!engine_ || !stages_.world(*engine_, stage, childConfig(),
                                                [this](bool on) { suspendProcessing(on); })))
    stage = 0;
  view_.store(stage);
}

void BlokDustProcessor::setMacros(const nlohmann::json& macros) {
  auto merged =
      mergeMacros(patch_.contains("macros") ? patch_["macros"] : nlohmann::json::array(), macros);
  if (merged.empty())
    patch_.erase("macros");
  else
    patch_["macros"] = std::move(merged);
  for (const auto& [key, b] : innerSamplers())
    if (!samples_.count(key) && !loading_.count(key) && !missing_.count(key))
      restoreSample(key, *b);
  attachSamples();  // blocks made again inside (moved in, a copy, a reloaded Stage) take the audio
                    // they have
}

nlohmann::json BlokDustProcessor::innerIds() const {
  auto out = nlohmann::json::object();
  for (const auto& [stage, keys] : stages_.allKeys()) {
    if (!stages_.find(stage))
      continue;
    auto& o = out[keyOf(stage)] = nlohmann::json::object();
    for (const auto& [id, k] : keys)
      o[k] = id;
  }
  return out;
}

}  // namespace blokdust::plugin
