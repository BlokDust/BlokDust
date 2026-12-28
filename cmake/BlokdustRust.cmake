# Target `blokdust_native`: the Rust engine as a static library for C++ (ARCHITECTURE-0006).
find_program(BLOKDUST_CARGO cargo HINTS "$ENV{CARGO_HOME}/bin" "$ENV{HOME}/.cargo/bin" "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)

if(CMAKE_SYSTEM_NAME STREQUAL "iOS")
  if(CMAKE_OSX_SYSROOT MATCHES "[Ss]imulator")
    set(rust_triples aarch64-apple-ios-sim)
  else()
    set(rust_triples aarch64-apple-ios)
  endif()
  set(rust_environment IPHONEOS_DEPLOYMENT_TARGET=${CMAKE_OSX_DEPLOYMENT_TARGET})
elseif(APPLE)
  set(rust_architectures ${CMAKE_OSX_ARCHITECTURES})
  if(NOT rust_architectures)
    set(rust_architectures ${CMAKE_HOST_SYSTEM_PROCESSOR})
  endif()
  foreach(architecture ${rust_architectures})
    string(REPLACE arm64 aarch64 architecture ${architecture})
    list(APPEND rust_triples ${architecture}-apple-darwin)
  endforeach()
  set(rust_environment MACOSX_DEPLOYMENT_TARGET=${CMAKE_OSX_DEPLOYMENT_TARGET})
elseif(MSVC)
  set(rust_triples x86_64-pc-windows-msvc)
  if(CMAKE_MSVC_RUNTIME_LIBRARY AND NOT CMAKE_MSVC_RUNTIME_LIBRARY MATCHES "DLL")
    set(rust_environment RUSTFLAGS=-Ctarget-feature=+crt-static)
  endif()
else()
  set(rust_triples ${CMAKE_HOST_SYSTEM_PROCESSOR}-unknown-linux-gnu)
endif()

if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  set(rust_profile dev)
  set(rust_folder debug)
else()
  set(rust_profile release)
  set(rust_folder release)
endif()

cmake_path(GET CMAKE_CURRENT_LIST_DIR PARENT_PATH rust_source_dir)
set(rust_target_dir ${rust_source_dir}/build/cargo)
set(rust_build build)
# RealtimeSanitizer intercepts the allocator and the locks themselves, so it needs nothing here.
if(BLOKDUST_SANITIZER STREQUAL "address")
  set(rust_target_dir ${rust_source_dir}/build/cargo-asan)
  # Only the static library: the C++ link brings the sanitizer's runtime.
  set(rust_build rustc --crate-type staticlib)
  # RUSTC_BOOTSTRAP: sanitizers are still unstable. Apple's runtime names its version differently.
  list(APPEND rust_environment RUSTC_BOOTSTRAP=1
    "RUSTFLAGS=-Zsanitizer=address -Cllvm-args=-asan-guard-against-version-mismatch=0")
endif()
set(rust_file ${CMAKE_STATIC_LIBRARY_PREFIX}blokdust_native${CMAKE_STATIC_LIBRARY_SUFFIX})
if(WIN32)
  set(rust_file blokdust_native.lib)
endif()
foreach(triple ${rust_triples})
  list(APPEND rust_targets --target ${triple})
  list(APPEND rust_built ${rust_target_dir}/${triple}/${rust_folder}/${rust_file})
endforeach()

list(LENGTH rust_triples rust_count)
if(rust_count GREATER 1)
  set(rust_library ${CMAKE_BINARY_DIR}/universal/${rust_file})
  file(MAKE_DIRECTORY ${CMAKE_BINARY_DIR}/universal)
  set(rust_combine COMMAND lipo -create ${rust_built} -output ${rust_library})
else()
  set(rust_library ${rust_built})
endif()

# Cargo decides what is stale. Host build scripts cannot link with the SDKROOT Xcode exports.
add_custom_target(blokdust_cargo
  COMMAND ${CMAKE_COMMAND} -E env --unset=SDKROOT --unset=MAKEFLAGS --unset=MFLAGS ${rust_environment} CARGO_TARGET_DIR=${rust_target_dir}
    ${BLOKDUST_CARGO} ${rust_build} --quiet --locked --profile ${rust_profile} -p blokdust-native ${rust_targets}
  ${rust_combine}
  WORKING_DIRECTORY ${rust_source_dir}/engine
  BYPRODUCTS ${rust_library}
  COMMENT "Building the Rust engine" VERBATIM)

add_library(blokdust_native STATIC IMPORTED GLOBAL)
set_target_properties(blokdust_native PROPERTIES IMPORTED_LOCATION ${rust_library})
add_dependencies(blokdust_native blokdust_cargo)
if(WIN32)
  target_link_libraries(blokdust_native INTERFACE kernel32 ntdll userenv ws2_32 dbghelp)
elseif(NOT APPLE)
  target_link_libraries(blokdust_native INTERFACE pthread dl m)
endif()
