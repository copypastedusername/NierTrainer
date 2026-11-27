#include "crashwatch.h"

#include <dbghelp.h>
#include <psapi.h>

#include <cstdio>

#include "log.h"

namespace crash {
namespace {

constexpr int kMaxDumps = 3;
constexpr DWORD kWaitMs = 100;
constexpr int kStackWords = 48;

bool IsCrashCode(DWORD code) {
    switch (code) {
        case EXCEPTION_ACCESS_VIOLATION:
        case EXCEPTION_ILLEGAL_INSTRUCTION:
        case EXCEPTION_PRIV_INSTRUCTION:
        case EXCEPTION_STACK_OVERFLOW:
        case EXCEPTION_INT_DIVIDE_BY_ZERO:
        case EXCEPTION_IN_PAGE_ERROR:
        case EXCEPTION_ARRAY_BOUNDS_EXCEEDED:
        case 0xC0000374:  // heap corruption
        case 0xC0000409:  // fail fast / stack buffer overrun
            return true;
        default:
            return false;
    }
}

std::string Timestamp() {
    SYSTEMTIME t;
    GetLocalTime(&t);
    char b[32];
    std::snprintf(b, sizeof(b), "%04u%02u%02u-%02u%02u%02u", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    return b;
}

}  // namespace

void Watch::Sync(DWORD pid, bool enabled) {
    if (!enabled || !pid) {
        if (pid_) Stop();
        return;
    }
    if (pid == pid_) return;  // running, or attach already failed for this game process
    Stop();
    pid_ = pid;
    stop_ = false;
    thread_ = std::thread([this, pid] { Run(pid); });
}

void Watch::Stop() {
    stop_ = true;
    if (thread_.joinable()) thread_.join();
    pid_ = 0;
}

void Watch::SetRanges(std::vector<Range> ranges) {
    std::lock_guard<std::mutex> lock(mutex_);
    ranges_ = std::move(ranges);
}

// "NieRAutomata.exe+4F16B0", "teleport cave+0x48", or the raw address.
std::string Watch::Describe(HANDLE process, uintptr_t addr) {
    char b[300];
    {
        std::lock_guard<std::mutex> lock(mutex_);
        for (const auto& r : ranges_) {
            if (r.start && addr >= r.start && addr < r.start + r.size) {
                std::snprintf(b, sizeof(b), "%s+0x%llX [TRAINER]", r.name.c_str(),
                              static_cast<unsigned long long>(addr - r.start));
                return b;
            }
        }
    }
    HMODULE mods[512];
    DWORD needed = 0;
    if (EnumProcessModulesEx(process, mods, sizeof(mods), &needed, LIST_MODULES_ALL)) {
        const DWORD count = needed / sizeof(HMODULE);
        for (DWORD i = 0; i < count && i < 512; ++i) {
            MODULEINFO mi{};
            if (!GetModuleInformation(process, mods[i], &mi, sizeof(mi))) continue;
            const auto start = reinterpret_cast<uintptr_t>(mi.lpBaseOfDll);
            if (addr < start || addr >= start + mi.SizeOfImage) continue;
            char name[MAX_PATH] = "?";
            GetModuleBaseNameA(process, mods[i], name, MAX_PATH);
            std::snprintf(b, sizeof(b), "%s+0x%llX", name, static_cast<unsigned long long>(addr - start));
            return b;
        }
    }
    std::snprintf(b, sizeof(b), "0x%llX", static_cast<unsigned long long>(addr));
    return b;
}

void Watch::OnException(HANDLE process, const DEBUG_EVENT& ev) {
    const EXCEPTION_RECORD& rec = ev.u.Exception.ExceptionRecord;
    const bool firstChance = ev.u.Exception.dwFirstChance != 0;
    const auto addr = reinterpret_cast<uintptr_t>(rec.ExceptionAddress);
    if (!IsCrashCode(rec.ExceptionCode) && firstChance) return;
    for (uintptr_t a : seen_) if (a == addr) return;  // same fault again: already recorded
    seen_.push_back(addr);

    logx::Write("CRASH: exception 0x%08lX (%s chance) at %s, thread %lu", rec.ExceptionCode,
                firstChance ? "first" : "second", Describe(process, addr).c_str(), ev.dwThreadId);
    if (rec.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && rec.NumberParameters >= 2)
        logx::Write("  %s address 0x%llX", rec.ExceptionInformation[0] == 0 ? "read" : rec.ExceptionInformation[0] == 1 ? "write" : "execute",
                    static_cast<unsigned long long>(rec.ExceptionInformation[1]));

    HANDLE thread = OpenThread(THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION | THREAD_SUSPEND_RESUME, FALSE, ev.dwThreadId);
    CONTEXT ctx{};
    ctx.ContextFlags = CONTEXT_FULL;
    const bool haveCtx = thread && GetThreadContext(thread, &ctx);
    if (haveCtx) {
        logx::Write("  rip %016llX rsp %016llX rbp %016llX", ctx.Rip, ctx.Rsp, ctx.Rbp);
        logx::Write("  rax %016llX rbx %016llX rcx %016llX rdx %016llX", ctx.Rax, ctx.Rbx, ctx.Rcx, ctx.Rdx);
        logx::Write("  rsi %016llX rdi %016llX r8  %016llX r9  %016llX", ctx.Rsi, ctx.Rdi, ctx.R8, ctx.R9);
        logx::Write("  r10 %016llX r11 %016llX r12 %016llX r13 %016llX", ctx.R10, ctx.R11, ctx.R12, ctx.R13);
        logx::Write("  r14 %016llX r15 %016llX", ctx.R14, ctx.R15);
        uint64_t stack[kStackWords] = {};
        SIZE_T n = 0;
        ReadProcessMemory(process, reinterpret_cast<LPCVOID>(ctx.Rsp), stack, sizeof(stack), &n);
        for (size_t i = 0; i < n / 8; ++i) {
            const std::string d = Describe(process, stack[i]);
            if (d.find('+') != std::string::npos)  // only values that point into code or our caves
                logx::Write("  [rsp+%03zX] %016llX %s", i * 8, stack[i], d.c_str());
        }
    }

    if (dumps_ < kMaxDumps) {
        const std::string path = logx::DataDir() + "NierTrainer-crash-" + Timestamp() + ".dmp";
        HANDLE file = CreateFileA(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
        if (file != INVALID_HANDLE_VALUE) {
            EXCEPTION_RECORD recCopy = rec;
            EXCEPTION_POINTERS ep{&recCopy, &ctx};
            MINIDUMP_EXCEPTION_INFORMATION mei{ev.dwThreadId, &ep, FALSE};
            const auto type = static_cast<MINIDUMP_TYPE>(MiniDumpWithIndirectlyReferencedMemory | MiniDumpWithThreadInfo |
                                                         MiniDumpWithUnloadedModules | MiniDumpWithProcessThreadData);
            const BOOL ok = MiniDumpWriteDump(process, ev.dwProcessId, file, type, haveCtx ? &mei : nullptr, nullptr, nullptr);
            CloseHandle(file);
            ++dumps_;
            logx::Write("  dump %s: %s", ok ? "written" : "FAILED", path.c_str());
        }
    }
    if (thread) CloseHandle(thread);
}

void Watch::Run(DWORD pid) {
    if (!DebugActiveProcess(pid)) {
        logx::Write("crash watch: cannot attach to pid %lu (error %lu) - another debugger?", pid, GetLastError());
        return;
    }
    DebugSetProcessKillOnExit(FALSE);
    active_ = true;
    logx::Write("crash watch: attached to pid %lu", pid);
    HANDLE process = nullptr;
    bool initialBreak = true;
    seen_.clear();
    while (!stop_) {
        DEBUG_EVENT ev{};
        if (!WaitForDebugEvent(&ev, kWaitMs)) continue;
        DWORD status = DBG_CONTINUE;
        switch (ev.dwDebugEventCode) {
            case CREATE_PROCESS_DEBUG_EVENT:
                process = ev.u.CreateProcessInfo.hProcess;
                if (ev.u.CreateProcessInfo.hFile) CloseHandle(ev.u.CreateProcessInfo.hFile);
                break;
            case LOAD_DLL_DEBUG_EVENT:
                if (ev.u.LoadDll.hFile) CloseHandle(ev.u.LoadDll.hFile);
                break;
            case EXCEPTION_DEBUG_EVENT:
                if (initialBreak && ev.u.Exception.ExceptionRecord.ExceptionCode == EXCEPTION_BREAKPOINT) {
                    initialBreak = false;  // the break-in thread created by DebugActiveProcess
                    break;
                }
                if (process) OnException(process, ev);
                status = DBG_EXCEPTION_NOT_HANDLED;  // the game handles (or dies on) it exactly as without us
                break;
            case EXIT_PROCESS_DEBUG_EVENT:
                logx::Write("game exited, code 0x%08lX", ev.u.ExitProcess.dwExitCode);
                ContinueDebugEvent(ev.dwProcessId, ev.dwThreadId, DBG_CONTINUE);
                active_ = false;
                return;
            default:
                break;
        }
        ContinueDebugEvent(ev.dwProcessId, ev.dwThreadId, status);
    }
    DebugActiveProcessStop(pid);
    active_ = false;
    logx::Write("crash watch: detached");
}

}  // namespace crash
