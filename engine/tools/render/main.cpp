// blokdust_render — offline, deterministic render of a patch fixture.
//   blokdust_render <fixture.json> [--wav out.wav] [--events out.jsonl] [--block N]
// Also reports processSeconds (wall time of the process() loop only; the tool may read the clock,
// the engine never does). fixture: { "render": {"seconds", "sampleRate"}, "patch": {...v2
// patch...}, "script": [...], "midi": {"<MIDI Input block id>": [[sample, status, d1, d2], ...]} }
// (or a bare patch). Each MIDI stream goes through that block's own MpeParser and is applied as the
// plugin applies host MIDI: the render splits at the event's sample and applies it with applyNow.
// Prints a JSON summary: hashes (see blokdust/hash.hpp), simple descriptors used by golden tests
// and MCP validation, and "analysis" (loudness, peak, silence, voices, expression).
#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <tuple>
#include <vector>

#include <nlohmann/json.hpp>

#include "analysis.hpp"
#include "blokdust/engine.hpp"
#include "blokdust/hash.hpp"
#include "blokdust/mpe.hpp"
#include "blokdust/patch_loader.hpp"
#include "blokdust/test_signal.hpp"

using namespace blokdust;

namespace {
std::string hex(std::uint64_t v) {
  char b[17];
  std::snprintf(b, sizeof b, "%016llx", static_cast<unsigned long long>(v));
  return b;
}

void writeWav(const std::string& path, const std::vector<float>& left,
              const std::vector<float>& right, int sr) {
  std::ofstream f(path, std::ios::binary);
  auto u32 = [&](std::uint32_t v) {
    f.write(reinterpret_cast<const char*>(&v), 4);
  };
  auto u16 = [&](std::uint16_t v) {
    f.write(reinterpret_cast<const char*>(&v), 2);
  };
  const std::uint32_t dataBytes = static_cast<std::uint32_t>(left.size() * 2 * sizeof(float));
  f.write("RIFF", 4);
  u32(36 + dataBytes);
  f.write("WAVE", 4);
  f.write("fmt ", 4);
  u32(16);
  u16(3 /*IEEE float*/);
  u16(2);
  u32(static_cast<std::uint32_t>(sr));
  u32(static_cast<std::uint32_t>(sr) * 2 * 4);
  u16(8);
  u16(32);
  f.write("data", 4);
  u32(dataBytes);
  for (std::size_t i = 0; i < left.size(); ++i) {
    f.write(reinterpret_cast<const char*>(&left[i]), 4);
    f.write(reinterpret_cast<const char*>(&right[i]), 4);
  }
}

const char* eventName(Event::Type t) {
  switch (t) {
    case Event::Type::Emit:
      return "emit";
    case Event::Type::Hit:
      return "hit";
    case Event::Type::Absorb:
      return "absorb";
    case Event::Type::Expire:
      return "expire";
    case Event::Type::GateOn:
      return "gateOn";
    case Event::Type::GateOff:
      return "gateOff";
    case Event::Type::Connect:
      return "connect";
    case Event::Type::Disconnect:
      return "disconnect";
    case Event::Type::Logic:
      return "logic";
    case Event::Type::Pass:
      return "pass";
    case Event::Type::Block:
      return "block";
    case Event::Type::Split:
      return "split";
  }
  return "?";
}
}  // namespace

namespace {
struct MidiEvent {
  std::int64_t at;
  std::size_t stream;
  std::uint8_t status, d1, d2;
};

struct HeldNote {
  double pressure = -1.0, slide = -1.0;
};

/// The notes the MIDI streams hold, and their latest pressure and slide.
class ExpressionTrack {
 public:
  void apply(const Command& command) {
    const auto key =
        std::make_tuple(command.id, static_cast<int>(command.x), static_cast<int>(command.param));
    if (command.type == Command::Type::NoteOn)
      held_[key] = HeldNote{};
    else if (command.type == Command::Type::NoteOff)
      held_.erase(key);
    else if (command.type == Command::Type::NoteExpression) {
      const auto it = held_.find(key);
      if (it == held_.end())
        return;
      if (command.y == static_cast<double>(Command::Expression::Pressure))
        it->second.pressure = command.value;
      else if (command.y == static_cast<double>(Command::Expression::Slide))
        it->second.slide = command.value;
    }
  }
  void mark(std::int64_t at) {
    points_.push_back({at, mean(&HeldNote::pressure), mean(&HeldNote::slide)});
  }
  /// The mean of the held notes' values at `at`, or a negative value when no held note has one.
  double at(std::int64_t sample, int dim) const {
    double value = -1.0;
    for (const auto& point : points_) {
      if (point.at > sample)
        break;
      value = dim == 0 ? point.pressure : point.slide;
    }
    return value;
  }

 private:
  double mean(double HeldNote::* field) const {
    double sum = 0;
    int n = 0;
    for (const auto& [key, note] : held_)
      if (note.*field >= 0.0) {
        sum += note.*field;
        ++n;
      }
    return n ? sum / n : -1.0;
  }
  struct Point {
    std::int64_t at;
    double pressure, slide;
  };
  std::map<std::tuple<BlockId, int, int>, HeldNote> held_;
  std::vector<Point> points_;
};

nlohmann::json orNull(const std::optional<double>& value) {
  return value ? nlohmann::json(*value) : nlohmann::json(nullptr);
}
}  // namespace

/// Minimal WAV reader for test fixtures: PCM 16-bit or IEEE float 32-bit, mono or stereo.
static bool readWav(const std::string& path, std::vector<float>& left, std::vector<float>& right,
                    double& rate) {
  std::ifstream f(path, std::ios::binary);
  if (!f)
    return false;
  std::vector<char> b((std::istreambuf_iterator<char>(f)), {});
  auto u16 = [&](std::size_t o) {
    return static_cast<unsigned>(static_cast<unsigned char>(b[o]) |
                                 (static_cast<unsigned char>(b[o + 1]) << 8));
  };
  auto u32 = [&](std::size_t o) {
    return u16(o) | (u16(o + 2) << 16);
  };
  if (b.size() < 44 || std::string(b.data(), 4) != "RIFF" || std::string(b.data() + 8, 4) != "WAVE")
    return false;
  unsigned fmt = 0, ch = 0, bits = 0;
  std::size_t o = 12;
  while (o + 8 <= b.size()) {
    const std::string id(b.data() + o, 4);
    const std::size_t len = u32(o + 4);
    if (id == "fmt ") {
      fmt = u16(o + 8);
      ch = u16(o + 10);
      rate = u32(o + 12);
      bits = u16(o + 22);
    } else if (id == "data") {
      const std::size_t frames = len / (ch * bits / 8);
      left.resize(frames);
      if (ch > 1)
        right.resize(frames);
      for (std::size_t i = 0; i < frames; ++i)
        for (unsigned c = 0; c < std::min(ch, 2u); ++c) {
          const std::size_t at = o + 8 + (i * ch + c) * (bits / 8);
          float v = 0;
          if (fmt == 3 && bits == 32) {
            std::uint32_t w = u32(at);
            std::memcpy(&v, &w, 4);
          } else if (fmt == 1 && bits == 16)
            v = static_cast<float>(static_cast<std::int16_t>(u16(at))) / 32768.0f;
          else
            return false;
          (c == 0 ? left : right)[i] = v;
        }
      return ch > 0;
    }
    o += 8 + len + (len & 1);
  }
  return false;
}

namespace {
nlohmann::json analyse(const Engine& engine, const patch::Loaded& loaded,
                       const std::vector<float>& left, const std::vector<float>& right, int sr,
                       const ExpressionTrack* expression) {
  constexpr double kSilence = 0.001;  // -60 dBFS
  double peak = 0;
  std::int64_t clippedSamples = 0;
  for (const auto* channel : {&left, &right})
    for (const float x : *channel) {
      peak = std::max(peak, double(std::abs(x)));
      clippedSamples += std::abs(x) > 1.0f ? 1 : 0;
    }
  nlohmann::json silent = nlohmann::json::array();
  for (const auto& span : analysis::silentSpans(left, right, sr / 100, sr / 4, kSilence))
    silent.push_back({{"start", double(span.start) / sr}, {"end", double(span.end) / sr}});
  std::map<BlockId, std::string> names;
  for (const auto& [name, id] : loaded.ids)
    names[id] = name;
  nlohmann::json voices = nlohmann::json::object();
  for (const Block& block : engine.blocks())
    if (block.alive && gen::info(block.type).kind == gen::BlockKind::AudioSource &&
        names.count(block.id))
      voices[names[block.id]] = {{"peak", block.peakVoices}, {"steals", block.voiceSteals}};
  nlohmann::json out = {
      {"lufs", orNull(analysis::integratedLufs(left, right, sr))},
      {"peak", peak},
      {"peakDb", peak > 0 ? nlohmann::json(20.0 * std::log10(peak)) : nlohmann::json(nullptr)},
      {"clipped", clippedSamples > 0},
      {"clippedSamples", clippedSamples},
      {"silentSpans", silent},
      {"voices", voices},
  };
  if (!expression)
    return out;
  const auto windows = analysis::windows(left, right, sr, 2048, 1024);
  for (const auto& [dim, name] : {std::pair{0, "pressure"}, std::pair{1, "slide"}}) {
    std::vector<double> value, rms, valueHeard, centroid;
    for (const auto& window : windows) {
      const double held = expression->at(window.centre, dim);
      if (held < 0.0)
        continue;
      value.push_back(held);
      rms.push_back(window.rms);
      if (window.rms >= kSilence) {
        valueHeard.push_back(held);
        centroid.push_back(window.centroid);
      }
    }
    out["expression"][name] = {{"windows", value.size()},
                               {"rms", orNull(analysis::correlation(value, rms))},
                               {"centroid", orNull(analysis::correlation(valueHeard, centroid))}};
  }
  return out;
}
bool isMidiMessage(const nlohmann::json& message, std::int64_t frames) {
  if (!message.is_array() || message.size() != 4 ||
      !std::all_of(message.begin(), message.end(),
                   [](const auto& part) { return part.is_number_integer(); }))
    return false;
  const auto at = message[0].get<std::int64_t>();
  const auto status = message[1].get<std::int64_t>(), first = message[2].get<std::int64_t>(),
             second = message[3].get<std::int64_t>();
  return at >= 0 && at < frames && status >= 0 && status <= 0xFF && first >= 0 && first <= 0x7F &&
         second >= 0 && second <= 0x7F;
}

bool changesParserLater(const nlohmann::json& script, const std::string& block) {
  return std::any_of(script.begin(), script.end(), [&](const nlohmann::json& op) {
    const auto param = op.value("param", std::string{});
    return op.value("op", std::string{}) == "set" && op.value("block", std::string{}) == block &&
           (param == "mpe" || param == "bendRange") && op.value("atSample", 0.0) > 0;
  });
}
}  // namespace

// NOLINTNEXTLINE(bugprone-exception-escape): a command-line tool; an exception ends the run
int main(int argc, char** argv) {
  if (argc < 2) {
    std::cerr << "usage: blokdust_render <fixture.json> [--wav out.wav] [--events out.jsonl] "
                 "[--block N]\n";
    return 2;
  }
  std::string wavPath, eventsPath;
  std::int64_t kBlock = 512;
  for (int i = 2; i + 1 < argc; ++i) {
    if (std::string(argv[i]) == "--wav")
      wavPath = argv[++i];
    else if (std::string(argv[i]) == "--events")
      eventsPath = argv[++i];
    else if (std::string(argv[i]) == "--block")
      kBlock = std::max<std::int64_t>(1, std::stoll(argv[++i]));
  }
  nlohmann::json fx;
  try {
    std::ifstream in(argv[1]);
    fx = nlohmann::json::parse(in);
  } catch (const std::exception& error) {
    std::cerr << "error: " << error.what() << "\n";
    return 1;
  }
  const auto& patchJson = fx.contains("patch") ? fx["patch"] : fx;
  const auto render = fx.value("render", nlohmann::json::object());
  const int sr = render.value("sampleRate", 48000);
  const double seconds = render.value("seconds", 5.0);
  const auto frames = static_cast<std::int64_t>(std::llround(seconds * sr));

  patch::Loaded loaded;
  std::string err;
  if (!patch::load(patchJson, loaded, err) ||
      (fx.contains("script") && !patch::loadScript(fx["script"], loaded, err))) {
    std::cerr << "error: " << err << "\n";
    return 1;
  }
  auto engine = std::make_unique<Engine>(EngineConfig{sr, loaded.seed});
  for (const auto& c : loaded.commands)
    if (!engine->push(c)) {
      std::cerr << "error: command queue full\n";
      return 1;
    }
  const auto stages = patch::attachStages(*engine, loaded,
                                          sr);  // Stage blocks' inner worlds, alive with the engine
  std::vector<MpeParser> parsers;
  std::vector<MidiEvent> midi;
  if (fx.contains("midi")) {
    if (!fx["midi"].is_object()) {
      std::cerr << "error: midi maps MIDI Input block ids to [[sample, status, d1, d2], ...]\n";
      return 1;
    }
    engine->prime();
    for (const auto& [name, stream] : fx["midi"].items()) {
      const auto id = loaded.ids.find(name);
      const Block* block = nullptr;
      for (const Block& each : engine->blocks())
        if (id != loaded.ids.end() && each.alive && each.id == id->second)
          block = &each;
      if (!block || block->type != BlockType::InputMidiController || !stream.is_array()) {
        std::cerr << "error: midi." << name << " needs a MIDI Input block and a message array\n";
        return 1;
      }
      if (changesParserLater(fx.value("script", nlohmann::json::array()), name)) {
        std::cerr << "error: midi." << name
                  << ": the script may set mpe or bendRange only at the start\n";
        return 1;
      }
      parsers.emplace_back(block->id);
      parsers.back().setSettings(MpeParser::settingsOf(*block));
      for (const auto& message : stream) {
        if (!isMidiMessage(message, frames)) {
          std::cerr << "error: midi." << name << ": " << message.dump()
                    << " is not [sample within the render, status 0-255, d1 0-127, d2 0-127]\n";
          return 1;
        }
        midi.push_back({message[0].get<std::int64_t>(), parsers.size() - 1,
                        static_cast<std::uint8_t>(message[1].get<int>()),
                        static_cast<std::uint8_t>(message[2].get<int>()),
                        static_cast<std::uint8_t>(message[3].get<int>())});
      }
    }
    std::stable_sort(midi.begin(), midi.end(), [](const MidiEvent& first, const MidiEvent& second) {
      return first.at < second.at;
    });
  }
  ExpressionTrack expression;
  // Optional samples: "samples": [{"block": "<patch id>", "wav": "<path>"}] (float32 or 16-bit PCM
  // WAV). Attached before the first block, as the plugin does once it has loaded a patch's files
  //.
  std::vector<std::vector<float>> sampleData;
  if (fx.contains("samples")) {
    engine->prime();
    for (const auto& s : fx["samples"]) {
      std::vector<float> l, r;
      double rate = 0;
      if (!readWav(s.value("wav", std::string{}), l, r, rate)) {
        std::cerr << "error: cannot read " << s.value("wav", std::string{}) << "\n";
        return 1;
      }
      // "stage": "<Stage block's patch id>": the block is inside that Stage, attached to
      // its inner world.
      Engine* world = engine.get();
      const std::map<std::string, BlockId>* ids = &loaded.ids;
      if (const auto st = s.value("stage", std::string{}); !st.empty()) {
        const auto sid = loaded.ids.find(st);
        world = sid == loaded.ids.end() ? nullptr : engine->stage(sid->second);
        for (const auto& [b, inner] : loaded.stages)
          if (sid != loaded.ids.end() && b == sid->second)
            ids = &inner->ids;
        if (!world || ids == &loaded.ids) {
          std::cerr << "error: no Stage " << st << " with a world\n";
          return 1;
        }
        world->prime();
      }
      const auto it = ids->find(s.value("block", std::string{}));
      if (it == ids->end()) {
        std::cerr << "error: no block " << s.value("block", std::string{}) << "\n";
        return 1;
      }
      const bool stereo = !r.empty();
      const auto sampleFrames = static_cast<std::uint32_t>(l.size());
      sampleData.reserve(sampleData.size() + 2);  // pointers below must stay valid
      sampleData.push_back(std::move(l));
      if (stereo)
        sampleData.push_back(std::move(r));
      const float* L = sampleData[sampleData.size() - (stereo ? 2 : 1)].data();
      const float* R = stereo ? sampleData.back().data() : nullptr;
      if (!world->attachSample(it->second, SampleBuffer{L, R, sampleFrames, rate})) {
        std::cerr << "error: attach failed for " << it->first << "\n";
        return 1;
      }
    }
  }

  std::vector<float> left(static_cast<std::size_t>(frames)),
      right(static_cast<std::size_t>(frames));
  // Optional deterministic input for Audio In: {"type":"sine","frequency":f,"gain":g}
  // (blokdust/test_signal.hpp).
  const auto in = fx.value("input", nlohmann::json());
  std::vector<float> input;
  if (in.is_object()) {
    input.resize(static_cast<std::size_t>(frames));
    for (std::int64_t i = 0; i < frames; ++i)
      input[static_cast<std::size_t>(i)] =
          testsignal::sine(i, sr, in.value("frequency", 440.0), in.value("gain", 0.25));
  }
  const auto t0 = std::chrono::steady_clock::now();
  std::size_t nextMidi = 0;
  for (std::int64_t done = 0; done < frames;) {
    bool applied = false;
    for (; nextMidi < midi.size() && midi[nextMidi].at <= done; ++nextMidi) {
      const MidiEvent& event = midi[nextMidi];
      if (event.status < 0x80 || event.status >= 0xF0)
        continue;
      parsers[event.stream].message(event.status, event.d1, event.d2, -1,
                                    [&](const Command& command) {
                                      expression.apply(command);
                                      engine->applyNow(command);
                                    });
      applied = true;
    }
    if (applied)
      expression.mark(done);
    std::int64_t until = std::min(frames, done + kBlock);
    if (nextMidi < midi.size())
      until = std::min(until, midi[nextMidi].at);
    const float* src = input.empty() ? nullptr : input.data() + done;
    engine->process(src, src, left.data() + done, right.data() + done,
                    static_cast<std::uint32_t>(until - done));
    done = until;
  }

  const double processSeconds =
      std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
  double sumSq = 0, peak = 0;
  std::int64_t zc = 0;
  for (std::size_t i = 0; i < left.size(); ++i) {
    sumSq += double(left[i]) * left[i];
    peak = std::max(peak, double(std::abs(left[i])));
    if (i && (left[i - 1] < 0.0f) != (left[i] < 0.0f))
      ++zc;
  }
  std::map<std::string, int> counts;
  for (const auto& ev : engine->events())
    counts[eventName(ev.type)]++;

  nlohmann::json summary = {
      {"audioHash", hex(hash::stereo(hash::audio(left), hash::audio(right)))},
      {"eventHash", hex(hash::events(engine->events()))},
      {"sampleRate", sr},
      {"frames", frames},
      {"eventCount", engine->events().size()},
      {"events", counts},
      {"rms", std::sqrt(sumSq / double(std::max<std::int64_t>(frames, 1)))},
      {"peak", peak},
      {"zeroCrossingsPerSecond", double(zc) / seconds},
      {"droppedEvents", engine->droppedEvents()},
      {"processSeconds", processSeconds},
      {"block", kBlock},
  };
  summary["analysis"] =
      analyse(*engine, loaded, left, right, sr, midi.empty() ? nullptr : &expression);
  if (!wavPath.empty())
    writeWav(wavPath, left, right, sr);
  if (!eventsPath.empty()) {
    std::ofstream f(eventsPath);
    for (const auto& ev : engine->events())
      f << nlohmann::json{{"sample", ev.sample},
                          {"tick", ev.tick},
                          {"type", eventName(ev.type)},
                          {"block", ev.block},
                          {"other", ev.other}}
               .dump()
        << "\n";
  }
  std::cout << summary.dump() << "\n";
  return 0;
}
