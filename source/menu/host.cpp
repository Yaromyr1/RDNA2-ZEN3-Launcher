// SPDX-License-Identifier: GPL-3.0-or-later
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>

#include <cstdint>
#include <filesystem>
#include <string>

namespace {

// Public VIctory hosted-mod ABI, also supported by MiniXS.
struct TitleInfo {
    std::uint32_t structSize;
    std::uint32_t version;
    void* imageBase;
    std::uint64_t imageSize;
    const wchar_t* exePath;
};
static_assert(sizeof(TitleInfo) == 32);

using StartScriptHook = int(__cdecl*)(const TitleInfo*);
int moduleAnchor;

}  // namespace

extern "C" __declspec(dllexport) int __cdecl victory_on_title_mapped(const TitleInfo* title) {
    if (!title || title->structSize < sizeof(TitleInfo) || title->version != 1
        || !title->imageBase || !title->exePath) {
        return -1;
    }
    try {
        HMODULE self{};
        if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                reinterpret_cast<LPCWSTR>(&moduleAnchor), &self)) {
            return -2;
        }
        std::wstring modulePath(32768, L'\0');
        const DWORD length = GetModuleFileNameW(self, modulePath.data(), static_cast<DWORD>(modulePath.size()));
        if (!length || length >= modulePath.size()) return -2;
        modulePath.resize(length);
        const auto shvi = std::filesystem::path(modulePath).parent_path();
        const auto library = shvi / "shvi_core.dll";
        const auto core = LoadLibraryExW(library.c_str(), nullptr,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        if (!core) return -3;
        const auto start = reinterpret_cast<StartScriptHook>(GetProcAddress(core, "victory_on_title_mapped"));
        if (!start) {
            FreeLibrary(core);
            return -4;
        }

        // ScriptHook keeps its logs, native table and plugin beside its hosted profile.
        static const auto profilePath = (shvi.parent_path() /
            std::filesystem::path(title->exePath).filename()).wstring();
        TitleInfo hosted = *title;
        hosted.exePath = profilePath.c_str();
        return start(&hosted);
    } catch (...) {
        return -5;
    }
}
