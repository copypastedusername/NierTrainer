#include "hotkeys.h"
#include "storage.h"

#include <windows.h>

#include <cstdio>
#include <cstring>

namespace hotkeys {
namespace {

const char* kKeys[kActionCount] = {
    "double_jump", "air_dash", "pod_cooldown", "menu_anywhere", "fast_drown_warp", "pascal_ai",
    "save_1", "teleport_1", "save_2", "teleport_2", "godmode",
    "save_anywhere", "inf_consumables", "inf_buffs", "damage_cycle", "no_collision", "one_hit_kill", "keep_slow_walk", "kill_wave", "auto_trial",
    "kill_all",
};

bool Down(int vk) { return (GetAsyncKeyState(vk) & 0x8000) != 0; }

// Down now, or pressed and already released since the previous call (bit 0): a quick tap between
// two polls still counts. Only the polling thread uses this, so the "since last call" state is ours.
bool DownOrTapped(int vk) { return (GetAsyncKeyState(vk) & 0x8001) != 0; }

bool IsModifier(int vk) {
    switch (vk) {
        case VK_SHIFT: case VK_LSHIFT: case VK_RSHIFT:
        case VK_CONTROL: case VK_LCONTROL: case VK_RCONTROL:
        case VK_MENU: case VK_LMENU: case VK_RMENU:
        case VK_LWIN: case VK_RWIN:
            return true;
        default:
            return false;
    }
}

bool IsMouse(int vk) { return vk >= VK_LBUTTON && vk <= VK_XBUTTON2 && vk != VK_CANCEL; }

}  // namespace

std::string IniPath() { return storage::DirA() + "trainer.ini"; }

namespace {

std::string Narrow(const wchar_t* w) {
    int n = WideCharToMultiByte(CP_UTF8, 0, w, -1, nullptr, 0, nullptr, nullptr);
    std::string s(n > 0 ? n - 1 : 0, '\0');
    if (n > 1) WideCharToMultiByte(CP_UTF8, 0, w, -1, s.data(), n, nullptr, nullptr);
    return s;
}

}  // namespace

std::string KeyName(int vk) {
    if (vk >= VK_F1 && vk <= VK_F24) return "F" + std::to_string(vk - VK_F1 + 1);
    switch (vk) {
        case VK_PRIOR: return "PgUp";
        case VK_NEXT: return "PgDn";
        case VK_INSERT: return "Ins";
        case VK_DELETE: return "Del";
        case VK_HOME: return "Home";
        case VK_END: return "End";
        case VK_UP: return "↑";
        case VK_DOWN: return "↓";
        case VK_LEFT: return "←";
        case VK_RIGHT: return "→";
        case VK_SPACE: return "Space";
        case VK_TAB: return "Tab";
        case VK_PAUSE: return "Pause";
        case VK_ADD: return "Num +";
        case VK_SUBTRACT: return "Num −";
        case VK_MULTIPLY: return "Num *";
        case VK_DIVIDE: return "Num /";
        case VK_DECIMAL: return "Num .";
        case VK_MBUTTON: return "Mouse 3";
        case VK_XBUTTON1: return "Mouse 4";
        case VK_XBUTTON2: return "Mouse 5";
        default: break;
    }
    if (vk >= VK_NUMPAD0 && vk <= VK_NUMPAD9) return "Num " + std::to_string(vk - VK_NUMPAD0);
    if ((vk >= '0' && vk <= '9') || (vk >= 'A' && vk <= 'Z')) return std::string(1, static_cast<char>(vk));
    // Layout-independent fallback via scan code (English names keep chips short)
    UINT sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
    wchar_t buf[64] = {};
    if (sc && GetKeyNameTextW(static_cast<LONG>(sc << 16), buf, 64) > 0) return Narrow(buf);
    char hex[16];
    std::snprintf(hex, sizeof(hex), "0x%02X", vk);
    return hex;
}

Manager::Manager() {
    auto set = [this](Action a, int vk, bool ctrl = false, bool shift = false) {
        binds_[static_cast<int>(a)] = Bind{vk, ctrl, shift, false};
    };
    set(Action::DoubleJump, VK_F7);
    set(Action::AirDash, VK_F8);
    set(Action::PodCooldown, VK_F9);
    set(Action::Save1, VK_F10);
    set(Action::Teleport1, VK_F11);
    set(Action::Save2, VK_F10, false, true);
    set(Action::Teleport2, VK_F11, false, true);
    set(Action::MenuAnywhere, VK_F9, true);
    set(Action::FastDrownWarp, VK_F10, true);
    set(Action::PascalAI, VK_F11, true);
    set(Action::Godmode, VK_F5);
    set(Action::DamageCycle, VK_F4);
    set(Action::OneHitKill, VK_F3);
    set(Action::NoCollision, VK_F6);
    set(Action::KillWave, VK_F2);
    set(Action::KillAll, VK_F2, true);
}

void Manager::Load() {
    const std::string ini = IniPath();
    for (int i = 0; i < kActionCount; ++i) {
        char buf[64] = {};
        GetPrivateProfileStringA("hotkeys", kKeys[i], "", buf, sizeof(buf), ini.c_str());
        int vk = 0, c = 0, s = 0, a = 0;
        if (std::sscanf(buf, "%i,%i,%i,%i", &vk, &c, &s, &a) == 4 && vk >= 0 && vk < 256) {
            binds_[i] = Bind{vk, c != 0, s != 0, a != 0};
        }
    }
}

void Manager::Save() const {
    const std::string ini = IniPath();
    for (int i = 0; i < kActionCount; ++i) {
        const Bind& b = binds_[i];
        char buf[64];
        std::snprintf(buf, sizeof(buf), "%d,%d,%d,%d", b.vk, b.ctrl, b.shift, b.alt);
        WritePrivateProfileStringA("hotkeys", kKeys[i], buf, ini.c_str());
    }
}

std::string Manager::Label(Action a) const {
    const Bind& b = binds_[static_cast<int>(a)];
    if (!b.vk) return "—";
    std::string s;
    if (b.ctrl) s += "Ctrl+";
    if (b.shift) s += "Shift+";
    if (b.alt) s += "Alt+";
    return s + KeyName(b.vk);
}

Manager::~Manager() {
    running_ = false;
    if (worker_.joinable()) worker_.join();
}

void Manager::Start() {
    if (running_.exchange(true)) return;
    worker_ = std::thread([this] { Worker(); });
}

void Manager::Worker() {
    constexpr DWORD kPollMs = 4;
    while (running_) {
        {
            std::lock_guard<std::mutex> lock(mu_);
            const bool ctrl = Down(VK_CONTROL), shift = Down(VK_SHIFT), alt = Down(VK_MENU);
            // Each key is sampled once per pass: F10 and Shift+F10 must see the same state, otherwise the
            // first binding would consume the "tapped since last call" bit before the second one looks.
            int8_t sampled[256];
            std::memset(sampled, -1, sizeof(sampled));
            for (int i = 0; i < kActionCount; ++i) {
                const Bind& b = binds_[i];
                bool down = false;
                if (b.vk > 0 && b.vk < 256) {
                    if (sampled[b.vk] < 0) sampled[b.vk] = DownOrTapped(b.vk) ? 1 : 0;
                    down = sampled[b.vk] == 1;
                }
                bool exact = down && b.ctrl == ctrl && b.shift == shift && b.alt == alt;
                if (exact && !wasDown_[i] && !Capturing()) ++pending_[i];
                wasDown_[i] = down;
            }
        }
        Sleep(kPollMs);
    }
}

void Manager::Poll(bool pressed[kActionCount]) {
    std::lock_guard<std::mutex> lock(mu_);
    for (int i = 0; i < kActionCount; ++i) {
        pressed[i] = pending_[i] > 0;
        if (pending_[i] > 0) --pending_[i];  // a second quick press is handled on the next frame
    }
}

void Manager::CancelCapture() {
    std::lock_guard<std::mutex> lock(mu_);
    for (int& p : pending_) p = 0;
    capturing_ = -1;
}

void Manager::BeginCapture(Action a) {
    std::lock_guard<std::mutex> lock(mu_);
    for (int& p : pending_) p = 0;  // nothing queued before the capture may fire after it
    capturing_ = static_cast<int>(a);
    for (int vk = 1; vk < 256; ++vk) keyWasDown_[vk] = Down(vk);  // only fresh presses count
}

bool Manager::Capture() {
    if (!Capturing()) return true;
    bool done = false;
    for (int vk = 1; vk < 256 && !done; ++vk) {
        bool down = Down(vk);
        bool edge = down && !keyWasDown_[vk];
        keyWasDown_[vk] = down;
        if (!edge || IsModifier(vk) || vk == VK_LBUTTON || vk == VK_RBUTTON) continue;
        if (vk == VK_ESCAPE) { done = true; break; }
        Bind next;
        if (vk == VK_BACK || vk == VK_DELETE) {
            next = Bind{};
        } else if (!IsMouse(vk) || vk == VK_MBUTTON || vk == VK_XBUTTON1 || vk == VK_XBUTTON2) {
            next = Bind{vk, Down(VK_CONTROL), Down(VK_SHIFT), Down(VK_MENU)};
        } else {
            continue;
        }
        {
            std::lock_guard<std::mutex> lock(mu_);
            binds_[capturing_.load()] = next;
        }
        done = true;
    }
    if (done) {
        {
            // Swallow the key so it doesn't fire its new action immediately.
            std::lock_guard<std::mutex> lock(mu_);
            for (int i = 0; i < kActionCount; ++i) {
                wasDown_[i] = binds_[i].vk && Down(binds_[i].vk);
                pending_[i] = 0;
            }
        }
        capturing_ = -1;
        Save();
    }
    return done;
}

}  // namespace hotkeys
