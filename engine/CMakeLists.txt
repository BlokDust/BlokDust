# The engine is Rust (ARCHITECTURE-0006); `blokdust_engine` is the C++ face the plugin and the tests use.
include(BlokdustRust)
add_library(blokdust_engine STATIC src/host.cpp)
target_include_directories(blokdust_engine PUBLIC include)
target_compile_features(blokdust_engine PUBLIC cxx_std_20)
target_link_libraries(blokdust_engine PUBLIC blokdust_native)
blokdust_strict_warnings(blokdust_engine)
blokdust_realtime_checks(blokdust_engine)

# ---- patch loader (JSON → commands): plugin and tests, never the audio thread ----
option(BLOKDUST_BUILD_TOOLS "Build the patch loader" ON)
if(BLOKDUST_BUILD_PLUGIN)
  set(BLOKDUST_SDK_DEFAULT OFF)
else()
  set(BLOKDUST_SDK_DEFAULT ON)
endif()
option(BLOKDUST_BUILD_SDK "Build the engine SDK (blokdust.h), its tests and example" ${BLOKDUST_SDK_DEFAULT})
if(BLOKDUST_BUILD_TOOLS OR BLOKDUST_BUILD_SDK)
  include(FetchContent)
  FetchContent_Declare(nlohmann_json
    URL https://github.com/nlohmann/json/releases/download/v3.11.3/json.tar.xz
    URL_HASH SHA256=d6c65aca6b1ed68e7a182f4757257b107ae403032760ed6ef121c9d55e81757d
    SYSTEM)
  FetchContent_MakeAvailable(nlohmann_json)

  add_library(blokdust_patch STATIC patch/src/patch_loader.cpp)
  target_include_directories(blokdust_patch PUBLIC patch/include)
  target_link_libraries(blokdust_patch PUBLIC blokdust_engine nlohmann_json::nlohmann_json)
  blokdust_strict_warnings(blokdust_patch)
endif()

if(BLOKDUST_BUILD_TESTS)
  include(FetchContent)
  FetchContent_Declare(Catch2
    GIT_REPOSITORY https://github.com/catchorg/Catch2.git
    GIT_TAG v3.8.1
    GIT_SHALLOW TRUE
    SYSTEM)
  FetchContent_MakeAvailable(Catch2)

  add_executable(blokdust_engine_tests
    tests/test_catalogue.cpp
    tests/test_ftz.cpp
    tests/test_lasers.cpp
    tests/test_audio_graph.cpp
    tests/test_controllers.cpp
    tests/test_connections.cpp
    tests/test_simulation.cpp
    tests/test_audio.cpp
    tests/test_determinism.cpp
    tests/test_review_fixes.cpp
    tests/test_mpe.cpp
    tests/test_polyphony.cpp
    tests/test_tempo.cpp
    tests/test_world_power.cpp
    tests/test_emitter_hit.cpp
    tests/test_granular.cpp
    tests/test_compressor.cpp
    tests/test_safety_limit.cpp
    tests/test_wavetable_block.cpp
    tests/test_prism.cpp
    tests/test_chance.cpp
    tests/test_gate.cpp
    tests/test_counter.cpp
    tests/test_sound_laser.cpp
    tests/test_note_effects.cpp
    tests/test_note_monitors.cpp
    tests/test_lfo.cpp
    tests/test_stage.cpp
    tests/test_stereo_sources.cpp
    tests/test_pulse_delay.cpp
    tests/test_preview.cpp
  )
  target_link_libraries(blokdust_engine_tests PRIVATE blokdust_engine Catch2::Catch2WithMain)
  blokdust_strict_warnings(blokdust_engine_tests)
  if(BLOKDUST_BUILD_TOOLS)
    target_sources(blokdust_engine_tests PRIVATE tests/test_patch_loader.cpp)
    target_link_libraries(blokdust_engine_tests PRIVATE nlohmann_json::nlohmann_json blokdust_patch)
  endif()
  if(NOT MSVC)
    target_compile_options(blokdust_engine_tests PRIVATE -ffp-contract=off)
  endif()

  list(APPEND CMAKE_MODULE_PATH ${catch2_SOURCE_DIR}/extras)
  include(Catch)
  catch_discover_tests(blokdust_engine_tests)

  if(BLOKDUST_SANITIZER)
    set(report_address "heap-buffer-overflow")
    set(report_realtime "unsafe-library-call")
    add_executable(blokdust_sanitizer_reaches_rust tests/sanitizer_reaches_rust.cpp)
    target_link_libraries(blokdust_sanitizer_reaches_rust PRIVATE blokdust_engine)
    add_test(NAME "The ${BLOKDUST_SANITIZER} sanitizer sees inside the Rust engine"
      COMMAND blokdust_sanitizer_reaches_rust ${BLOKDUST_SANITIZER})
    set_tests_properties("The ${BLOKDUST_SANITIZER} sanitizer sees inside the Rust engine" PROPERTIES
      PASS_REGULAR_EXPRESSION "${report_${BLOKDUST_SANITIZER}}"
      ENVIRONMENT "ASAN_OPTIONS=abort_on_error=0:symbolize=0;RTSAN_OPTIONS=abort_on_error=0:symbolize=0")
  endif()
endif()

if(BLOKDUST_BUILD_SDK)
  add_subdirectory(sdk)
endif()
