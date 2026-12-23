# Engine SDK (ARCHITECTURE-0005): consumers see blokdust.h and blokdust.hpp only.
add_library(blokdust_sdk INTERFACE)
add_library(BlokDust::sdk ALIAS blokdust_sdk)
target_include_directories(blokdust_sdk INTERFACE $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>)
target_link_libraries(blokdust_sdk INTERFACE blokdust_native)
target_compile_features(blokdust_sdk INTERFACE cxx_std_17)

add_executable(blokdust_sdk_example example/main.cpp)
target_link_libraries(blokdust_sdk_example PRIVATE BlokDust::sdk)
blokdust_strict_warnings(blokdust_sdk_example)

if(BLOKDUST_BUILD_TESTS)
  add_executable(blokdust_sdk_tests tests/test_instrument.cpp tests/test_swap.cpp tests/c_abi.c)
  target_link_libraries(blokdust_sdk_tests PRIVATE blokdust_sdk blokdust_patch Catch2::Catch2WithMain)
  target_compile_definitions(blokdust_sdk_tests PRIVATE
    BD_GOLDEN_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../../tests/golden"
    BD_MPE_FIXTURES="${CMAKE_CURRENT_SOURCE_DIR}/../../tests/mpe"
    BD_EXPECTED_MAJOR=${PROJECT_VERSION_MAJOR}u BD_EXPECTED_MINOR=${PROJECT_VERSION_MINOR}u
    BD_EXPECTED_PATCH=${PROJECT_VERSION_PATCH}u)
  blokdust_realtime_checks(blokdust_sdk_tests)
  set_source_files_properties(tests/test_instrument.cpp tests/test_swap.cpp PROPERTIES
    COMPILE_OPTIONS "${BLOKDUST_WARNING_FLAGS}")
  if(NOT MSVC)
    target_compile_options(blokdust_sdk_tests PRIVATE -ffp-contract=off)
  endif()
  catch_discover_tests(blokdust_sdk_tests)

  # A consumer cannot reach the engine's headers or nlohmann_json through the SDK target.
  set(hidden_engine blokdust/engine.hpp)
  set(hidden_json nlohmann/json.hpp)
  foreach(hidden engine json)
    set(source ${CMAKE_CURRENT_BINARY_DIR}/hides_${hidden}.cpp)
    file(WRITE ${source} "#include <${hidden_${hidden}}>\nint main() { return 0; }\n")
    add_executable(blokdust_sdk_hides_${hidden} EXCLUDE_FROM_ALL ${source})
    target_link_libraries(blokdust_sdk_hides_${hidden} PRIVATE BlokDust::sdk)
    add_test(NAME "SDK hides ${hidden} headers from consumers"
      COMMAND ${CMAKE_COMMAND} --build ${CMAKE_BINARY_DIR} --target blokdust_sdk_hides_${hidden} --config $<CONFIG>)
    set_tests_properties("SDK hides ${hidden} headers from consumers" PROPERTIES WILL_FAIL TRUE)
  endforeach()
  add_test(NAME "SDK example renders a patch" COMMAND blokdust_sdk_example
    ${CMAKE_CURRENT_SOURCE_DIR}/example/pad.blokdust)

  if(CMAKE_GENERATOR_PLATFORM)
    set(consumer_platform --build-generator-platform ${CMAKE_GENERATOR_PLATFORM})
  endif()
  add_test(NAME "SDK builds inside another CMake project"
    COMMAND ${CMAKE_CTEST_COMMAND}
      --build-and-test ${CMAKE_CURRENT_SOURCE_DIR}/tests/consumer ${CMAKE_CURRENT_BINARY_DIR}/consumer${CMAKE_GENERATOR_PLATFORM}
      --build-noclean --build-generator ${CMAKE_GENERATOR} ${consumer_platform} --build-config $<CONFIG> --build-target consumer
      --build-options -DCMAKE_BUILD_TYPE=$<CONFIG> -DBLOKDUST_SOURCE=${PROJECT_SOURCE_DIR}
        -DFETCHCONTENT_SOURCE_DIR_NLOHMANN_JSON=${nlohmann_json_SOURCE_DIR}
        -DCMAKE_CXX_COMPILER=${CMAKE_CXX_COMPILER} -DCMAKE_C_COMPILER=${CMAKE_C_COMPILER}
      --test-command consumer ${CMAKE_CURRENT_SOURCE_DIR}/example/pad.blokdust)
endif()
