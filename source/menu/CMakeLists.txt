cmake_minimum_required(VERSION 3.24)
project(YaoMenu LANGUAGES C CXX)

include(CTest)
set(SHVI_SOURCE "" CACHE PATH "ScriptHook VI source at commit 57b1946d1a72ef055766ac76f2145151ee53feb6")
include("${SHVI_SOURCE}/sdk/cmake/ShviMod.cmake")

shvi_add_mod(yao-menu SOURCES menu.cpp INCLUDES "${SHVI_SOURCE}/samples/trainer" NO_INSTALL
    SIM_ARGS --frames 35 --key 10:0xDC,15:Down,20:0xDC
             --expect "menu open" --expect "menu closed" --expect "Yao Menu")
if(SHVI_BUILD_SIM)
    add_test(NAME yao-menu_old_key COMMAND shvi_sim $<TARGET_FILE:yao-menu>
        --frames 25 --key 10:F4 --expect "Yao Menu ready")
    set_tests_properties(yao-menu_old_key PROPERTIES FAIL_REGULAR_EXPRESSION "Yao Menu: menu open")
endif()
add_library(YaoMenuHost SHARED host.cpp)
set_target_properties(YaoMenuHost PROPERTIES CXX_STANDARD 20 CXX_STANDARD_REQUIRED ON
    MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
if(BUILD_TESTING)
    add_executable(yao-pad-test pad-test.cpp)
    target_include_directories(yao-pad-test PRIVATE "${SHVI_SOURCE}/sdk/include")
    target_compile_features(yao-pad-test PRIVATE cxx_std_20)
    target_compile_definitions(yao-pad-test PRIVATE NOMINMAX WIN32_LEAN_AND_MEAN)
    add_test(NAME yao-controller COMMAND yao-pad-test)
endif()
if(BUILD_TESTING)
    foreach(suite story trainer-actions punch flight)
        add_executable(yao-${suite}-test ${suite}-test.cpp)
        target_include_directories(yao-${suite}-test PRIVATE "${SHVI_SOURCE}/sdk/include" "${SHVI_SOURCE}/samples/trainer")
        target_compile_features(yao-${suite}-test PRIVATE cxx_std_20)
        target_compile_definitions(yao-${suite}-test PRIVATE NOMINMAX WIN32_LEAN_AND_MEAN)
        add_test(NAME yao-${suite} COMMAND yao-${suite}-test)
    endforeach()
endif()
