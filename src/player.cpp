// Player entity: position, teleport, godmode, money.
//
// The controlled player is resolved the way the game does it (handle global -> slot table -> behaviour);
// teleports call the game's own setPosResetHap on the game thread from a hook at the end of the player update.

#include <algorithm>
#include <cmath>
#include <cstring>

#include "game.h"
#include "i18n.h"
#include "log.h"

namespace game {
namespace {

// Controlled player (Ghidra, Nov 2026 build): the game's getter reads a 32-bit entity handle from a global and
// resolves it through the entity slot table; the behaviour object (Pl0000) is at wrapper+0x60.
constexpr const char* kPlayerGetterSig =
    "48 83 EC 28 48 8D 15 ?? ?? ?? ?? 48 8D 4C 24 30 E8 ?? ?? ?? ?? 48 8B D0 48 8D 4C 24 38 E8 ?? ?? ?? ?? "
    "48 8B C8 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? 48 83 C4 28 C3";
constexpr const char* kResolverSig =
    "8B 11 85 D2 74 ?? 8B C2 C1 F8 08 0F B7 C8 3B 0D ?? ?? ?? ?? 73 ?? 48 C1 E1 04 48 03 0D ?? ?? ?? ?? 8B 01 33 C2";
constexpr uintptr_t kWrapperBehaviour = 0x60;
constexpr uintptr_t kPos = 0x50;            // x, y, z floats (Hw::cVec4)
constexpr uintptr_t kHealth = 0x10668;
constexpr uintptr_t kMaxHpA = 0x16948;      // max HP = [+16948] + [+85C] (the game's own getter)
constexpr uintptr_t kMaxHpB = 0x85C;
constexpr int kFundsMax = 9999999;
constexpr int kHpSane = 1000000;
constexpr float kPosSane = 1.0e6f;
// Teleport (as the NAPT table did it): write the position with collision off for a moment. The fields the
// game's own warp also seeds are set too, so the move is not read as a huge step or snapped back:
constexpr uintptr_t kPrevPos = 0x10680;     // previous-frame position (movement delta, collision)
constexpr uintptr_t kRecoverA = 0x17890;    // recovery positions (fall / out-of-bounds snap-back)
constexpr uintptr_t kRecoverB = 0x178A0;
constexpr uintptr_t kUpdateMark = 0x10670;  // movement delta, rewritten by the game on every player update
constexpr float kSentinel = 12345.0f;
constexpr uintptr_t kWarpGrace = 0x15DD8;   // warp grace timer (seconds of game time), see above
constexpr float kWarpGraceSec = 0.05f;
constexpr float kTeleportWaitSec = 120.0f;  // how long a request waits for the game to leave a menu
constexpr float kTeleportCheckSec = 1.0f;
constexpr float kDriftMeters = 1.0f;          // logged when the player ends up this far from the target
// Camera look-at / eye pair (main exe only): the camera always follows the real player, so the distance
// between its target and our player object tells whether we resolved the right object.
constexpr const char* kCameraPairSig = "0F 28 1D ?? ?? ?? ?? 0F 5C 1D ?? ?? ?? ?? 0F 29 B4 24 A0 00 00 00";

float Dist(const Vec3& a, const Vec3& b) {
    const float dx = a.x - b.x, dy = a.y - b.y, dz = a.z - b.z;
    return std::sqrt(dx * dx + dy * dy + dz * dz);
}

bool Sane(float v) { return std::isfinite(v) && std::fabs(v) < kPosSane; }

int32_t Rel32(const uint8_t* p) {
    int32_t v;
    std::memcpy(&v, p, 4);
    return v;
}

}  // namespace

bool Trainer::ValidPlayer(uintptr_t e) const {
    int hp = 0;
    Vec3 p{};
    if (!e || !Read(e + kHealth, hp) || !Read(e + kPos, p)) return false;
    return hp >= 0 && hp < kHpSane && Sane(p.x) && Sane(p.y) && Sane(p.z);
}

void Trainer::ResolvePlayer() {
    if (playerHandleOff_ || !process_) return;
    auto unique = [this](const char* sig) {
        auto hits = ScanModule(Pattern(sig), 2);
        return hits.size() == 1 ? hits[0] : 0;
    };
    uintptr_t getter = unique(kPlayerGetterSig), res = unique(kResolverSig);
    uint8_t g[12], r[0x21];
    SIZE_T n = 0;
    if (!getter || !res || !ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(getter), g, sizeof(g), &n) ||
        n != sizeof(g) || !ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(res), r, sizeof(r), &n) || n != sizeof(r))
        return;
    playerHandleOff_ = getter + 11 + Rel32(g + 7) - base_;
    slotBoundOff_ = res + 0x14 + Rel32(r + 0x10) - base_;
    slotTableOff_ = res + 0x21 + Rel32(r + 0x1D) - base_;
    entityPtrOff_ = playerHandleOff_;  // for the report
    if (uintptr_t cam = unique(kCameraPairSig)) {
        uint8_t c[7];
        if (ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(cam), c, sizeof(c), &n) && n == sizeof(c))
            cameraTargetOff_ = cam + 7 + Rel32(c + 3) - base_;
    }
}

// Same steps as the game's handle resolver.
bool Trainer::Entity(uintptr_t& out) const {
    uint32_t h = 0, bound = 0, slotHandle = 0;
    uintptr_t table = 0, wrapper = 0;
    uint8_t flags = 0;
    if (!playerHandleOff_ || !Read(base_ + playerHandleOff_, h) || !h) return false;
    const uint32_t index = (h >> 8) & 0xFFFF;
    if (!Read(base_ + slotBoundOff_, bound) || index >= bound || !Read(base_ + slotTableOff_, table) || !table) return false;
    const uintptr_t slot = table + index * 0x10;
    if (!Read(slot, slotHandle) || ((slotHandle ^ h) & 0xFFFFFF00) != 0 || !Read(slot + 8, wrapper) || !wrapper)
        return false;
    uintptr_t behaviour = 0, vtable = 0;
    if (!Read(wrapper + 0x2C, flags) || (flags & 3) != 0 || !Read(wrapper + kWrapperBehaviour, behaviour) ||
        !Read(behaviour, vtable))
        return false;
    if (vtable < base_ || vtable >= base_ + size_ || !ValidPlayer(behaviour)) return false;  // a game object
    out = behaviour;
    return true;
}

bool Trainer::ReadPos(Vec3& out) const {
    uintptr_t e;
    return Entity(e) && Read(e + kPos, out);
}

bool Trainer::ReadHpAt(uintptr_t e, int& hp, int& maxHp) const {
    int a = 0, b = 0;
    if (!Read(e + kHealth, hp) || !Read(e + kMaxHpA, a) || !Read(e + kMaxHpB, b)) return false;
    const int64_t total = static_cast<int64_t>(a) + b;
    if (total <= 0 || total >= kHpSane) return false;
    maxHp = static_cast<int>(total);
    return true;
}

bool Trainer::ReadHp(int& hp, int& maxHp) const {
    uintptr_t e;
    return Entity(e) && ReadHpAt(e, hp, maxHp);
}

bool Trainer::SetGodmode(bool on) {
    godmode_ = on;
    Patch& p = Get(PatchId::Godmode);
    if (p.state != PatchState::On && p.state != PatchState::Off) return !on;  // not found: refill only
    return Set(PatchId::Godmode, on);
}

void Trainer::GodmodeTick() {
    if (!godmode_) return;
    int hp, maxHp;
    uintptr_t e;
    if (Entity(e) && ReadHpAt(e, hp, maxHp) && hp < maxHp) WriteVal(e + kHealth, maxHp);
}

// ---------------------------------------------------------------------------------------------

bool Trainer::SavePos(int slot) {
    SavedPos s;
    if (!ReadPos(s.pos)) {
        lastError_ = i18n::T(i18n::S::ErrCoords);
        return false;
    }
    s.valid = true;
    slots_[slot] = s;
    return true;
}

bool Trainer::Teleport(int slot) {
    return slots_[slot].valid && TeleportTo(slots_[slot].pos);
}

// Teleport, measured on the live game (Nov 2026 build):
//  - the game rewrites the movement delta at +0x10670 on every update of the player, so a sentinel there tells
//    when the game is really running (it pauses in the Esc menu and while its window is in the background);
//    the write is made once it runs;
//  - a plain position write is pushed back along the way to the first wall: the anti-tunnelling ray from the
//    previous position (+0x10680) and the character controller's own query state (+0x18C0) both see a huge step;
//  - the game's own warp sets a grace timer at +0x15DD8: while it is > 0 the game resets the controller query
//    and skips the ray. Setting it for a few frames (plus the previous position) makes the move stick, with
//    collision never switched off - so nothing can fall through the floor.
bool Trainer::TeleportTo(const Vec3& pos) {
    uintptr_t e;
    logx::Write("teleport request to %.2f %.2f %.2f", pos.x, pos.y, pos.z);
    if (!Sane(pos.x) || !Sane(pos.y) || !Sane(pos.z) || !Entity(e)) {
        logx::Write("  rejected: no player or bad coordinates");
        lastError_ = i18n::T(i18n::S::ErrCoords);
        return false;
    }
    Vec3 from{};
    int hp = 0, maxHp = 0;
    uint32_t action = 0;
    Read(e + kPos, from);
    ReadHpAt(e, hp, maxHp);
    Read(e + 0x670, action);
    logx::Write("  player %llX at %.2f %.2f %.2f, hp %d/%d, action 0x%X", static_cast<unsigned long long>(e), from.x,
                from.y, from.z, hp, maxHp, action);
    tp_ = TeleportState{};
    tp_.phase = TeleportPhase::Waiting;
    tp_.target = pos;
    tp_.entity = e;
    tp_.waitSec = kTeleportWaitSec;
    if (!WriteVal(e + kUpdateMark, kSentinel)) {
        logx::Write("  cannot mark the player");
        tp_.phase = TeleportPhase::Idle;
        return false;
    }
    logx::Write("  waiting for the game to run (it is paused in menus and in the background)");
    return true;
}

bool Trainer::PlayerUpdated(uintptr_t e) {
    float mark = 0;
    if (!Read(e + kUpdateMark, mark) || mark == kSentinel) return false;
    WriteVal(e + kUpdateMark, kSentinel);
    return true;
}

void Trainer::ApplyTeleport(uintptr_t e) {
    const Vec3& pos = tp_.target;
    const bool ok = WriteVal(e + kWarpGrace, kWarpGraceSec) && WriteVal(e + kPrevPos, pos) && WriteVal(e + kPos, pos);
    WriteVal(e + kRecoverA, pos);
    WriteVal(e + kRecoverB, pos);
    if (!ok) {
        logx::Write("  position write FAILED");
        tp_.phase = TeleportPhase::Idle;
        return;
    }
    logx::Write("  game is running: written with the warp grace timer");
    tp_.phase = TeleportPhase::Checking;
    tp_.checkSec = kTeleportCheckSec;
}

void Trainer::TeleportTick(float dt) {
    if (tp_.phase == TeleportPhase::Idle) return;
    uintptr_t e = 0;
    if (!Entity(e) || e != tp_.entity) {
        logx::Write("  player changed or not readable (loading?): teleport %s",
                    tp_.phase == TeleportPhase::Waiting ? "dropped" : "check stopped");
        tp_.phase = TeleportPhase::Idle;
        return;
    }
    Vec3 now{};
    Read(e + kPos, now);
    switch (tp_.phase) {
        case TeleportPhase::Waiting:
            if (PlayerUpdated(e)) {
                ApplyTeleport(e);
            } else if ((tp_.waitSec -= dt) <= 0) {
                logx::Write("  dropped: the game did not run for %.0f s", kTeleportWaitSec);
                tp_.phase = TeleportPhase::Idle;
            }
            return;
        case TeleportPhase::Checking:
            if (!tp_.drifted && Dist(now, tp_.target) > kDriftMeters) {
                tp_.drifted = true;
                logx::Write("  pulled %.1f m away from the target, now at %.2f %.2f %.2f", Dist(now, tp_.target), now.x,
                            now.y, now.z);
            }
            if ((tp_.checkSec -= dt) <= 0) {
                logx::Write("  1 s later at %.2f %.2f %.2f (%.1f m from the target)%s", now.x, now.y, now.z,
                            Dist(now, tp_.target), tp_.drifted ? "" : " - stayed");
                tp_.phase = TeleportPhase::Idle;
            }
            return;
        default:
            return;
    }
}

bool Trainer::ReadFunds(int& funds) const {
    uintptr_t p;
    return process_ && fundsPtrOff_ && Read(base_ + fundsPtrOff_, p) && p && Read(p, funds) && funds >= 0 &&
           funds <= kFundsMax;
}

bool Trainer::AddFunds(int amount) {
    // Read the pointer once and use it for both the read and the write.
    uintptr_t p = 0;
    int funds = 0;
    if (!process_ || !fundsPtrOff_ || !Read(base_ + fundsPtrOff_, p) || !p || !Read(p, funds) || funds < 0 || funds > kFundsMax) {
        lastError_ = i18n::T(i18n::S::ErrMoney);
        return false;
    }
    long long next = static_cast<long long>(funds) + amount;
    if (next > kFundsMax) next = kFundsMax;
    if (next < 0) next = 0;
    return WriteVal(p, static_cast<int>(next));
}

}  // namespace game
