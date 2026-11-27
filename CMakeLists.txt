cmake_minimum_required(VERSION 3.20)
project(NierTrainer LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")  # single exe, no VC++ redist

set(IMGUI vendor/imgui)
add_executable(NierTrainer WIN32
    src/main.cpp src/app.cpp src/game.cpp src/damage.cpp src/trial.cpp src/progress.cpp src/saves.cpp src/storage.cpp
    src/log.cpp
    src/crashwatch.cpp src/player.cpp src/report.cpp src/i18n.cpp src/update.cpp src/hotkeys.cpp src/ui.cpp
    src/trainer.rc
    ${IMGUI}/imgui.cpp ${IMGUI}/imgui_draw.cpp ${IMGUI}/imgui_tables.cpp ${IMGUI}/imgui_widgets.cpp
    ${IMGUI}/backends/imgui_impl_win32.cpp ${IMGUI}/backends/imgui_impl_dx11.cpp)

target_include_directories(NierTrainer PRIVATE src ${IMGUI} ${IMGUI}/backends)

# build_commit.h: the git commit of these sources, refreshed on every build (see cmake/commit.cmake).
find_package(Git QUIET)
set(NIER_GENERATED ${CMAKE_BINARY_DIR}/generated)
add_custom_target(build_commit
    COMMAND ${CMAKE_COMMAND} -DGIT=${GIT_EXECUTABLE} -DSRC=${CMAKE_SOURCE_DIR} -DOUT=${NIER_GENERATED}/build_commit.h
            -P ${CMAKE_SOURCE_DIR}/cmake/commit.cmake
    BYPRODUCTS ${NIER_GENERATED}/build_commit.h)
add_dependencies(NierTrainer build_commit)
target_include_directories(NierTrainer PRIVATE ${NIER_GENERATED})
target_compile_definitions(NierTrainer PRIVATE UNICODE _UNICODE NOMINMAX WIN32_LEAN_AND_MEAN _CRT_SECURE_NO_WARNINGS IMGUI_DISABLE_OBSOLETE_FUNCTIONS)
target_compile_options(NierTrainer PRIVATE /utf-8 /W3)
target_link_libraries(NierTrainer PRIVATE d3d11 dxgi d3dcompiler dwmapi winhttp bcrypt dbghelp psapi shell32 ole32)

# Always run elevated: opening the game process and writing its code pages never hits "access denied".
# (OFF only for automated tests that must start without a UAC prompt.)
option(NIER_REQUIRE_ADMIN "Embed requireAdministrator in the manifest" ON)
if(NIER_REQUIRE_ADMIN)
    target_link_options(NierTrainer PRIVATE "/MANIFESTUAC:level='requireAdministrator' uiAccess='false'")
endif()
