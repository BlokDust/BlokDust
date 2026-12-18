#include <juce_core/juce_core.h>
#include <nlohmann/json.hpp>

#include <iostream>

#include "StageWorlds.h"
#include "blokdust/patch_loader.hpp"

/// --selftest-stages: a Stage's edits go to its own world (made on first use), freed only once the
/// engine let it go; page macros keep the processor's sampler fields. Prints JSON.
int selftestStages() {
  using namespace blokdust;
  using namespace blokdust::plugin;
  nlohmann::json checks = nlohmann::json::object();
  const nlohmann::json patch = {{"format", "blokdust.patch"},
                                {"version", 2},
                                {"seed", 1},
                                {"blocks",
                                 {{{"id", "st"}, {"type", "source.stage"}, {"x", 0}, {"y", 0}},
                                  {{"id", "p"}, {"type", "power.power"}, {"x", -3}, {"y", 0}}}}};
  patch::Loaded loaded;
  std::string err;
  if (!patch::load(patch, loaded, err)) {
    std::cerr << err << "\n";
    return 1;
  }
  EngineConfig cfg;
  cfg.sampleRate = 48000;
  cfg.seed = loaded.seed;
  auto rootOwner = std::make_unique<Engine>(cfg);  // an Engine is large: not on the stack
  Engine& root = *rootOwner;
  for (const auto& command : loaded.commands)
    root.push(command);
  StageWorlds worlds;
  worlds.reset(patch::attachStagesById(root, loaded, 48000), {});
  checks["noWorldWithoutMacro"] = worlds.size() == 0;
  int suspends = 0;
  const auto suspend = [&](bool on) {
    if (on)
      ++suspends;
  };
  const BlockId st = loaded.ids.at("st");
  // the page's commands inside the Stage: a Tone and a Power, ids 1 and 2 of the inner world (the
  // outer has 1 and 2 too)
  Engine* engine = worlds.world(root, st, cfg, suspend);
  checks["madeOnFirstUse"] = engine != nullptr && worlds.size() == 1 && suspends == 1 &&
                             worlds.world(root, st, cfg, suspend) == engine && suspends == 1;
  checks["notAStage"] = worlds.world(root, loaded.ids.at("p"), cfg, suspend) == nullptr;
  engine->push(Command::add(1, BlockType::SourceTone, 0, 0));
  engine->push(Command::add(2, BlockType::PowerPower, -3, 0));
  worlds.keys(st)[1] = "t";
  worlds.keys(st)[2] = "pw";
  std::vector<float> left(48000), right(48000);
  root.process(left.data(), right.data(), 48000);
  float peak = 0;
  for (const float x : left)
    peak = std::max(peak, std::abs(x));
  int outer = 0, inner = 0;
  for (const auto& block : root.blocks())
    outer += block.alive ? 1 : 0;
  for (const auto& block : engine->blocks())
    inner += block.alive ? 1 : 0;
  checks["innerSounds"] = peak > 0.001f;
  checks["outerUntouched"] = outer == 2 && inner == 2;
  // removing the Stage: its world waits until the engine has let it go
  root.push(Command::remove(st));
  worlds.retire(st);
  checks["retiredKept"] =
      worlds.retired() == 1 && worlds.find(st) == nullptr && worlds.allKeys().count(st) == 0;
  worlds.collect(root);
  checks["retiredFreed"] = worlds.retired() == 0;
  // macros: the page's fields win, except the sound the processor loaded
  const nlohmann::json was = {
      {{"block", "st"},
       {"blocks",
        {{{"id", "s"},
          {"type", "source.sample"},
          {"params", {{"track", "file:a.wav"}, {"trackName", "a.wav"}, {"startPosition", 0}}}}}}}};
  const nlohmann::json now = {{{"block", "st"},
                               {"blocks",
                                {{{"id", "s"},
                                  {"type", "source.sample"},
                                  {"x", 4},
                                  {"params", {{"startPosition", 0.2}}}}}}}};
  const auto merged = mergeMacros(was, now);
  const auto& p0 = merged[0]["blocks"][0]["params"];
  checks["macrosMerge"] = p0["track"] == "file:a.wav" && p0["trackName"] == "a.wav" &&
                          p0["startPosition"] == 0.2 && merged[0]["blocks"][0]["x"] == 4;
  bool ok = true;
  for (const auto& [name, passed] : checks.items())
    ok = ok && passed.get<bool>();
  std::cout << nlohmann::json{{"selftest", "stages"}, {"ok", ok}, {"checks", checks}}.dump()
            << "\n";
  return ok ? 0 : 1;
}
