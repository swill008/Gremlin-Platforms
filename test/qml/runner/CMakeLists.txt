# SPDX-License-Identifier: GPL-3.0-only
# The Qt Quick Test runner for test/qml (stand-alone QML piece tests). Built by
# test/qml/test_qml_pieces.py with the Qt the program is built against.
cmake_minimum_required(VERSION 3.21)
project(gremlin_qml_tests LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickTest Test)

# The leave-text filter is the program's own source file, not a copy.
set(UI "${CMAKE_CURRENT_LIST_DIR}/../../../native/crates/ui")

add_executable(gremlin_qml_tests
    main.cpp
    "${UI}/src/leave_text.cpp")
target_include_directories(gremlin_qml_tests PRIVATE "${UI}/include")
target_link_libraries(gremlin_qml_tests PRIVATE
    Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickTest Qt6::Test)
