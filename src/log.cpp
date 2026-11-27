#include "log.h"

#include <windows.h>

#include <cstdarg>
#include <cstdio>
#include <mutex>
#include <string>

#include "storage.h"
#include "version.h"

namespace logx {
namespace {

std::mutex g_mutex;
FILE* g_file = nullptr;

}  // namespace

std::string DataDir() { return storage::DirA(); }

void Init() {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (g_file) return;
    const std::string dir = DataDir();
    const std::string path = dir + "NierTrainer.log", old = dir + "NierTrainer.old.log";
    MoveFileExA(path.c_str(), old.c_str(), MOVEFILE_REPLACE_EXISTING);
    g_file = _fsopen(path.c_str(), "w", _SH_DENYWR);
    if (!g_file) {  // another instance still holds it: keep a separate log rather than none
        const std::string alt = dir + "NierTrainer-" + std::to_string(GetCurrentProcessId()) + ".log";
        g_file = _fsopen(alt.c_str(), "w", _SH_DENYWR);
    }
    if (!g_file) return;
    SYSTEMTIME t;
    GetLocalTime(&t);
    std::fprintf(g_file, "NierTrainer %s, started %04u-%02u-%02u %02u:%02u:%02u\n", NIER_TRAINER_VERSION, t.wYear,
                 t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    std::fflush(g_file);
}

void Write(const char* fmt, ...) {
    char line[4096];
    va_list args;
    va_start(args, fmt);
    std::vsnprintf(line, sizeof(line), fmt, args);
    va_end(args);
    SYSTEMTIME t;
    GetLocalTime(&t);
    std::lock_guard<std::mutex> lock(g_mutex);
    if (!g_file) return;
    std::fprintf(g_file, "[%02u:%02u:%02u.%03u] %s\n", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, line);
    std::fflush(g_file);
}

void Close() {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (g_file) std::fclose(g_file);
    g_file = nullptr;
}

void Reopen() {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (g_file) return;
    g_file = _fsopen((DataDir() + "NierTrainer.log").c_str(), "a", _SH_DENYWR);
}

}  // namespace logx
