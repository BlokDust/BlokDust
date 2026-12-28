// Does wrong on purpose, inside the Rust engine: the sanitizer this is built with must report it.
#include <cstring>
#include <memory>
#include <vector>

#include "blokdust/preview.hpp"

namespace {

void readPastTheHostsBuffer() {
  const std::vector<float> audio(8, 0.5f);
  blokdust::PreviewSource source{audio.data(), nullptr, 64};
  source.ready.store(64);
  blokdust::Preview preview;
  preview.play(&source);
  std::vector<float> left(32), right(32);
  preview.mix(left.data(), right.data(), 32, 48000.0, 1.0);
}

void allocateOnTheAudioThread() [[clang::nonblocking]] {
  bde_preview_destroy(bde_preview_create());
}

}  // namespace

int main(int, char** argv) {
  if (std::strcmp(argv[1], "address") == 0)
    readPastTheHostsBuffer();
  else
    allocateOnTheAudioThread();
  return 0;
}
