cmake_minimum_required(VERSION 3.20)
project(VITweaksNative LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

include(FetchContent)

FetchContent_Declare(
    minhook
    GIT_REPOSITORY https://github.com/TsudaKageyu/minhook.git
    GIT_TAG        v1.3.4
)
FetchContent_MakeAvailable(minhook)

FetchContent_Declare(
    imgui
    GIT_REPOSITORY https://github.com/ocornut/imgui.git
    GIT_TAG        v1.91.8
)
FetchContent_MakeAvailable(imgui)

add_library(imgui_dx12 STATIC
    ${imgui_SOURCE_DIR}/imgui.cpp
    ${imgui_SOURCE_DIR}/imgui_draw.cpp
    ${imgui_SOURCE_DIR}/imgui_tables.cpp
    ${imgui_SOURCE_DIR}/imgui_widgets.cpp
    ${imgui_SOURCE_DIR}/backends/imgui_impl_win32.cpp
    ${imgui_SOURCE_DIR}/backends/imgui_impl_dx12.cpp
)
target_include_directories(imgui_dx12 PUBLIC ${imgui_SOURCE_DIR} ${imgui_SOURCE_DIR}/backends)

# Compile HLSL shaders via Windows SDK dxc.exe into generated header
set(GENERATED_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated")
set(SHADER_HEADER "${GENERATED_DIR}/vitweaks_shaders_dxil.h")
add_custom_command(
    OUTPUT "${SHADER_HEADER}"
    COMMAND powershell.exe -NoProfile -ExecutionPolicy Bypass
        -File "${CMAKE_CURRENT_SOURCE_DIR}/shaders/compile_shaders.ps1"
        -HlslPath "${CMAKE_CURRENT_SOURCE_DIR}/shaders/vitweaks_post.hlsl"
        -OutHeader "${SHADER_HEADER}"
    DEPENDS
        "${CMAKE_CURRENT_SOURCE_DIR}/shaders/vitweaks_post.hlsl"
        "${CMAKE_CURRENT_SOURCE_DIR}/shaders/compile_shaders.ps1"
    COMMENT "Compiling VI Tweaks HLSL shaders with dxc.exe"
)
add_custom_target(vitweaks_shaders DEPENDS "${SHADER_HEADER}")

add_library(VITweaksHook SHARED
    src/hook_main.cpp
    src/dx12_postprocess.cpp
    src/pso_shader_hook.cpp
    src/borderless_hook.cpp
    src/perf_counter.cpp
)
add_dependencies(VITweaksHook vitweaks_shaders)
set_target_properties(VITweaksHook PROPERTIES
    OUTPUT_NAME "VITweaksHook"
    SUFFIX ".asi"
    PREFIX ""
)
target_include_directories(VITweaksHook PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/include"
    "${GENERATED_DIR}"
)
target_link_libraries(VITweaksHook PRIVATE
    minhook
    imgui_dx12
    d3d12
    dxgi
    dxguid
    psapi
    dwmapi
    user32
)

# Standalone clean-room ReShade 6.8+ Bridge Add-on (.addon64)
add_library(VITweaksHDR SHARED
    src/reshade_bridge.cpp
)
set_target_properties(VITweaksHDR PROPERTIES
    OUTPUT_NAME "VITweaksHDR"
    SUFFIX ".addon64"
    PREFIX ""
)
target_include_directories(VITweaksHDR PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_link_libraries(VITweaksHDR PRIVATE user32)

# Native unit test suite
enable_testing()
add_executable(vitweaks_native_tests
    tests/native_tests.cpp
    src/perf_counter.cpp
    src/pso_shader_hook.cpp
)
target_compile_definitions(vitweaks_native_tests PRIVATE VITWEAKS_UNIT_TEST=1)
target_include_directories(vitweaks_native_tests PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/include"
)
target_link_libraries(vitweaks_native_tests PRIVATE
    minhook
    d3d12
    dxgi
    psapi
)
add_test(NAME vitweaks_native_tests COMMAND vitweaks_native_tests)
