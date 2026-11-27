#include "storage.h"

#include <windows.h>
#include <shlobj.h>

#include <system_error>

namespace fs = std::filesystem;

namespace storage {
namespace {

fs::path ExeDir() {
    wchar_t exe[MAX_PATH];
    const DWORD n = GetModuleFileNameW(nullptr, exe, MAX_PATH);
    return fs::path(std::wstring(exe, n)).parent_path();
}

// Copy then delete: %APPDATA% is often on another drive than the trainer, where a rename fails.
bool MoveEntry(const fs::path& from, const fs::path& to) {
    std::error_code ec;
    if (fs::exists(to, ec)) return false;  // never overwrite what is already there
    fs::copy(from, to, fs::copy_options::recursive, ec);
    if (ec) return false;
    fs::remove_all(from, ec);
    return true;
}

}  // namespace

fs::path Dir() {
    static const fs::path dir = [] {
        PWSTR roaming = nullptr;
        fs::path p;
        if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_RoamingAppData, 0, nullptr, &roaming))) p = fs::path(roaming) / "NierTrainer";
        CoTaskMemFree(roaming);
        if (p.empty()) p = ExeDir();  // no profile folder: fall back to the old place
        std::error_code ec;
        fs::create_directories(p, ec);
        return p;
    }();
    return dir;
}

std::string DirA() {
    static const std::string dir = [] {
        const std::wstring wide = Dir().wstring();
        std::wstring use = wide;
        wchar_t shortPath[MAX_PATH];
        const DWORD n = GetShortPathNameW(wide.c_str(), shortPath, MAX_PATH);
        if (n > 0 && n < MAX_PATH) use.assign(shortPath, n);
        const int len = WideCharToMultiByte(CP_ACP, 0, use.c_str(), static_cast<int>(use.size()), nullptr, 0, nullptr, nullptr);
        std::string s(len, '\0');
        WideCharToMultiByte(CP_ACP, 0, use.c_str(), static_cast<int>(use.size()), s.data(), len, nullptr, nullptr);
        if (s.empty() || s.back() != '\\') s += '\\';
        return s;
    }();
    return dir;
}

int MigrateFromExeFolder() {
    const fs::path from = ExeDir(), to = Dir();
    std::error_code ec;
    if (fs::equivalent(from, to, ec)) return 0;
    int moved = 0;
    for (const auto& e : fs::directory_iterator(from, ec)) {
        const std::wstring name = e.path().filename().wstring();
        const bool ours = name == L"trainer.ini" || name == L"save_backups" ||
                          (name.rfind(L"NierTrainer", 0) == 0 &&
                           (e.path().extension() == L".log" || e.path().extension() == L".dmp"));
        if (ours && MoveEntry(e.path(), to / name)) ++moved;
    }
    return moved;
}

}  // namespace storage
