# Another product's project, with BlokDust inside it.
cmake_minimum_required(VERSION 3.28)
project(blokdust_sdk_consumer LANGUAGES C CXX)
set(BLOKDUST_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory(${BLOKDUST_SOURCE} blokdust)
add_executable(consumer ${BLOKDUST_SOURCE}/engine/sdk/example/main.cpp)
target_link_libraries(consumer PRIVATE BlokDust::sdk)
