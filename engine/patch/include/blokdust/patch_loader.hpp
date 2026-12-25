#pragma once
// Patch v2 JSON → engine commands (SPEC-PATCH-FORMAT-V2; the loader is engine/patch/src).
#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "blokdust/engine.hpp"

namespace blokdust::patch {

struct Loaded {
  std::uint64_t seed = 1;
  std::vector<Command> commands;
  std::map<std::string, BlockId> ids;  // patch block id → engine BlockId (1.., in patch order)
  /// Stage blocks' inner patches (SPEC-PATCH-FORMAT-V2 R7).
  std::vector<std::pair<BlockId, std::shared_ptr<Loaded>>> stages;
  /// What was dropped to load the rest (SPEC-PATCH-FORMAT-V2 R3).
  std::vector<std::string> warnings;
};

/// The commands that build `patch` (an object with "blocks"). Returns false and sets `err` on
/// invalid input.
bool load(const nlohmann::json& patch, Loaded& out, std::string& err);
/// Make the inner worlds of `loaded`'s Stage blocks, fill them and attach them to `root` (which
/// must already hold the patch's commands; they are applied here, as `prime()` does), by the Stage
/// block each belongs to. The caller keeps the returned engines alive for as long as `root` is.
std::map<BlockId, std::unique_ptr<Engine>> attachStagesById(Engine& root, const Loaded& loaded,
                                                            int sampleRate);

}  // namespace blokdust::patch
