#pragma once
// Global hotkeys: a background thread polls GetAsyncKeyState every few milliseconds, so presses are
// caught while the game has focus even when the trainer window is throttled, hidden or minimized.

#include <atomic>
#include <mutex>
#include <string>
#include <thread>

namespace hotkeys {

enum class Action {
    DoubleJump, AirDash, PodCooldown, MenuAnywhere, FastDrownWarp, PascalAI,
    Save1, Teleport1, Save2, Teleport2, Godmode,
    SaveAnywhere, InfConsumables, InfBuffs, DamageCycle, NoCollision, OneHitKill, KeepSlowWalk, KillWave, AutoTrial,
    KillAll,
    Count
};
constexpr int kActionCount = static_cast<int>(Action::Count);

struct Bind {
    int vk = 0;  // 0 = unbound
    bool ctrl = false, shift = false, alt = false;
};

class Manager {
public:
    Manager();
    ~Manager();
    Manager(const Manager&) = delete;
    Manager& operator=(const Manager&) = delete;

    void Start();  // begin background polling (after Load)
    void Load();   // trainer.ini next to the exe; missing file keeps defaults
    void Save() const;

    std::string Label(Action a) const;  // "Ctrl+F9", "—" if unbound

    // Call once per frame: returns the actions pressed since the previous call.
    void Poll(bool pressed[kActionCount]);

    // Rebinding: Begin, then call Capture every frame until it returns true.
    void BeginCapture(Action a);
    bool Capturing() const { return capturing_ >= 0; }
    bool CapturingAction(Action a) const { return capturing_ == static_cast<int>(a); }
    bool Capture();  // true when finished (bound, cleared with Backspace, or cancelled with Esc)
    void CancelCapture();

private:
    void Worker();

    Bind binds_[kActionCount];
    bool wasDown_[kActionCount] = {};   // guarded by mu_
    int pending_[kActionCount] = {};    // presses not yet handed to the UI thread, guarded by mu_
    bool keyWasDown_[256] = {};
    std::atomic<int> capturing_{-1};
    std::mutex mu_;
    std::atomic<bool> running_{false};
    std::thread worker_;
};

std::string KeyName(int vk);
std::string IniPath();  // %APPDATA%\NierTrainer\trainer.ini

}  // namespace hotkeys
