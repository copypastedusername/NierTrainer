#pragma once
// Optional crash catcher: attaches to the game as a debugger (it never stops or changes the game),
// and when the game hits a crash exception writes a minidump into %APPDATA%\NierTrainer plus a readable
// summary (module+offset, registers, stack) into NierTrainer.log. Detaches cleanly; the game keeps
// running if the trainer is closed.

#include <windows.h>

#include <atomic>
#include <cstdint>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace crash {

struct Range {
    std::string name;  // e.g. "teleport cave"
    uintptr_t start = 0;
    size_t size = 0;
};

class Watch {
public:
    Watch() = default;
    ~Watch() { Stop(); }
    Watch(const Watch&) = delete;
    Watch& operator=(const Watch&) = delete;

    // Call every frame: starts watching `pid` when enabled, stops when disabled or the pid changes.
    void Sync(DWORD pid, bool enabled);
    void SetRanges(std::vector<Range> ranges);
    bool Active() const { return active_; }
    int Dumps() const { return dumps_; }

private:
    void Stop();
    void Run(DWORD pid);
    void OnException(HANDLE process, const DEBUG_EVENT& ev);
    std::string Describe(HANDLE process, uintptr_t addr);

    std::thread thread_;
    std::atomic<bool> stop_{false}, active_{false};
    std::atomic<int> dumps_{0};
    DWORD pid_ = 0;        // pid the thread was started for (also blocks retries after a failed attach)
    std::mutex mutex_;
    std::vector<Range> ranges_;
    std::vector<uintptr_t> seen_;
};

}  // namespace crash
