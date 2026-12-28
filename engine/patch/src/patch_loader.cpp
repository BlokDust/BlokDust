#include "blokdust/patch_loader.hpp"

namespace blokdust::patch {

namespace {
struct Free {
  void operator()(bde_patch* patch) const noexcept { bde_patch_free(patch); }
};

std::string string(const bde_text& text) {
  return {text.start, text.size};
}

void read(const bde_patch* patch, Loaded& out) {
  out.seed = bde_patch_seed(patch);
  out.commands.resize(bde_patch_command_count(patch));
  for (std::size_t i = 0; i < out.commands.size(); ++i)
    bde_patch_command(patch, i, &out.commands[i]);
  bde_text text{};
  BlockId id = kInvalidBlock;
  for (std::size_t i = 0; bde_patch_id(patch, i, &text, &id); ++i)
    out.ids[string(text)] = id;
  for (std::size_t i = 0; bde_patch_warning(patch, i, &text); ++i)
    out.warnings.push_back(string(text));
  for (std::size_t i = 0; const auto* inner = bde_patch_stage(patch, i, &id); ++i) {
    out.stages.emplace_back(id, std::make_shared<Loaded>());
    read(inner, *out.stages.back().second);
  }
}
}  // namespace

bool load(const nlohmann::json& patch, Loaded& out, std::string& err) {
  const auto text = patch.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
  const std::unique_ptr<bde_patch, Free> native(bde_patch_load(text.data(), text.size()));
  bde_text reason{};
  if (bde_patch_failed(native.get(), &reason)) {
    err = string(reason);
    return false;
  }
  read(native.get(), out);
  return true;
}

std::map<BlockId, std::unique_ptr<Engine>> attachStagesById(Engine& root, const Loaded& loaded,
                                                            int sampleRate) {
  std::map<BlockId, std::unique_ptr<Engine>> made;
  root.prime();
  for (const auto& [block, inner] : loaded.stages) {
    EngineConfig cfg;
    cfg.sampleRate = sampleRate;
    cfg.seed = loaded.seed;
    cfg.child = true;
    cfg.parent = &root;
    auto world = std::make_unique<Engine>(cfg);
    for (const auto& command : inner->commands)
      world->push(command);
    if (root.attachStage(block, world.get()))
      made[block] = std::move(world);
  }
  return made;
}

}  // namespace blokdust::patch
