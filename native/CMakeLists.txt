cmake_minimum_required(VERSION 3.20)
project(VITweaksNative LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# The picture maths is shared with the vi-tweaks build and the app's preview, so it is embedded as text.
set(SHARED "${CMAKE_CURRENT_SOURCE_DIR}/../shaders")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${SHARED}/grade.hlsli")
file(READ "${SHARED}/grade.hlsli" GRADE_HLSL)
file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/generated/grade_hlsl.h.new"
    "#pragma once\ninline constexpr char kGradeHlsl[] = R\"VTHLSL(\n${GRADE_HLSL})VTHLSL\";\n")
file(COPY_FILE "${CMAKE_CURRENT_BINARY_DIR}/generated/grade_hlsl.h.new"
    "${CMAKE_CURRENT_BINARY_DIR}/generated/grade_hlsl.h" ONLY_IF_DIFFERENT)

add_library(vitweaks_core STATIC src/grader.cpp src/hooks.cpp)
target_include_directories(vitweaks_core PUBLIC include src "${CMAKE_CURRENT_BINARY_DIR}/generated")
target_link_libraries(vitweaks_core PUBLIC d3d12 dxgi d3dcompiler dxguid user32)
target_compile_options(vitweaks_core PRIVATE /W4 /WX)

add_library(VITweaksHook SHARED src/dll.cpp)
set_target_properties(VITweaksHook PROPERTIES OUTPUT_NAME "VITweaksHook" SUFFIX ".asi" PREFIX "")
target_link_libraries(VITweaksHook PRIVATE vitweaks_core)

enable_testing()
add_executable(vitweaks_native_tests tests/tests.cpp)
target_link_libraries(vitweaks_native_tests PRIVATE vitweaks_core)
add_test(NAME vitweaks_native_tests COMMAND vitweaks_native_tests "${SHARED}/grade-cases.txt")
