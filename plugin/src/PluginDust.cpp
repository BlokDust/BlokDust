// Dust 1–8 (PLUGIN-0003): the host's automation lanes, mapped onto block params by the patch's
// "automation" list.
#include "PluginProcessor.h"

namespace blokdust::plugin {

void BlokDustProcessor::rebuildDust() {
  std::map<std::string, BlockId> keyToId;
  for (const auto& [id, key] : idToKey_)
    keyToId[key] = id;
  // "automation": [{ "slot": 1..8, "block": "<patch id>", "param": "<key>" }] (SPEC-PATCH-FORMAT-V2
  // R5a)
  std::array<DustSlot, kDustSlots> dust{};
  if (patch_.contains("automation") && patch_["automation"].is_array()) {
    for (const auto& entry : patch_["automation"]) {
      const int slot = entry.value("slot", 0) - 1;
      const auto it = keyToId.find(entry.value("block", std::string{}));
      if (slot < 0 || slot >= kDustSlots || it == keyToId.end())
        continue;
      BlockType type{};
      for (const auto& block : patch_["blocks"])
        if (block.value("id", std::string{}) == it->first)
          gen::findBlockType(block.value("type", std::string{}), type);
      const auto& inf = gen::info(type);
      for (std::uint8_t p = 0; p < inf.paramCount; ++p)
        if (inf.params[p].key == entry.value("param", std::string{}) &&
            inf.params[p].transform != gen::UiTransform::None)
          dust[static_cast<std::size_t>(slot)] =
              DustSlot{true,
                       it->second,
                       type,
                       p,
                       -1.0f,
                       entry.contains("cc") && entry["cc"].is_number()
                           ? entry["cc"].get<int>()
                           : -1};  // last = −1: apply on first block
    }
  }
  suspendProcessing(true);
  dust_ = dust;
  suspendProcessing(false);
  // Lane names follow the assignments where the host shows them ("Dust 1 · Filter · Gain").
  for (int i = 0; i < kDustSlots; ++i) {
    const auto& lane = dust[static_cast<std::size_t>(i)];
    juce::String target;
    if (lane.active) {
      const auto& inf = gen::info(lane.type);
      auto block = juce::String(
          std::string(inf.v1Type.empty() ? inf.id.substr(inf.id.find('.') + 1) : inf.v1Type));
      auto key = juce::String(std::string(inf.params[lane.param].key)), words = juce::String();
      for (int c = 0; c < key.length(); ++c) {
        const auto ch = key[c];
        if (c > 0 && juce::CharacterFunctions::isUpperCase(ch))
          words << ' ';
        words << (c == 0 ? juce::CharacterFunctions::toUpperCase(ch) : ch);
      }
      target = block + " " + juce::String(juce::CharPointer_UTF8("\xc2\xb7")) + " " + words;
    }
    dustParams_[static_cast<std::size_t>(i)]->setTarget(target);
  }
  updateHostDisplay(ChangeDetails().withParameterInfoChanged(true));
}

void BlokDustProcessor::setAutomation(int slot, BlockId id, const std::string& param) {
  const auto key = idToKey_.find(id);
  if (key == idToKey_.end())
    return;
  auto list = patch_.contains("automation") && patch_["automation"].is_array()
                  ? patch_["automation"]
                  : nlohmann::json::array();
  auto kept = nlohmann::json::array();
  for (const auto& entry : list)
    if (entry.value("slot", 0) != slot && !(entry.value("block", std::string{}) == key->second &&
                                            entry.value("param", std::string{}) == param))
      kept.push_back(entry);
  if (slot >= 1 && slot <= kDustSlots)
    kept.push_back({{"slot", slot}, {"block", key->second}, {"param", param}});
  patch_["automation"] = kept;
  rebuildDust();
}

void BlokDustProcessor::applyDust(std::size_t i, float value) noexcept {
  auto& lane = dust_[i];
  if (!lane.active || juce::exactlyEqual(value, lane.last))
    return;
  lane.last = value;
  double mapped = 0.0;
  if (Engine::mapAutomation(lane.type, lane.param, value, mapped)) {
    engine_->applyNow(Command::setParam(lane.block, lane.param, mapped));
    dustValue_[i].store(mapped, std::memory_order_relaxed);
    dustMoved_[i].store(true, std::memory_order_release);
  }
}

void BlokDustProcessor::flushDust() {
  for (std::size_t i = 0; i < dust_.size(); ++i) {
    if (!dustMoved_[i].exchange(false, std::memory_order_acquire))
      continue;
    const auto& lane = dust_[i];
    if (!lane.active)
      continue;
    const double value = dustValue_[i].load(std::memory_order_relaxed);
    const auto key = std::string(gen::info(lane.type).params[lane.param].key);
    if (const auto k = idToKey_.find(lane.block); k != idToKey_.end())
      if (auto* json = blockJson(k->second))
        (*json)["params"][key] = value;
    // One entry per block param: the newest value wins.
    auto it = std::find_if(
        paramUpdates_.begin(), paramUpdates_.end(),
        [&](const ParamUpdate& update) { return update.id == lane.block && update.param == key; });
    if (it != paramUpdates_.end())
      it->value = value;
    else
      paramUpdates_.push_back({lane.block, key, value});
  }
}

void BlokDustProcessor::applyAutomation() noexcept {
  for (std::size_t i = 0; i < dust_.size(); ++i)
    applyDust(i, dustParams_[i]->get());
}

}  // namespace blokdust::plugin
