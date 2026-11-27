// Upgrades: level, inventory, weapons. Pure data writes, measured on the live game (Nov 2026 build):
//  - the save block in memory holds money, then the item table right after it (money+4): 256 active slots of
//    {u32 id, u32 status (0x70000 = held, -1 = free), i32 count}, then 256 more (the dropped body's items);
//  - weapons follow at items+0x1800: 80 slots of 0x14 bytes {i32 id (1000..1999, -1 = none), i32 level 1..4, ...};
//  - the game's own "set level" function (found by signature) shows the rest: the level table at player+0x2078
//    (entries of 0x1C bytes from +0x20: {exp, max HP part, ...}, count at +0xAF4), the level at player+0x14BC,
//    the max level at player+0x2B6C, and the global EXP it writes. Setting a level repeats exactly its writes.

#include <algorithm>
#include <cstring>

#include "game.h"
#include "i18n.h"
#include "inventory.h"
#include "log.h"

namespace game {
namespace {

// Pl0000::setLevel(level): mov [rip+EXP],r8d ... mov [rbx+85C],eax (exp/HP from the level table entry)
constexpr const char* kSetLevelSig =
    "48 89 5C 24 08 57 48 83 EC 20 8B FA 48 8B D9 3B 91 6C 2B 00 00 7F ?? 48 81 C1 78 20 00 00 E8 ?? ?? ?? ?? "
    "48 8B CB 44 8B 00 44 89 05 ?? ?? ?? ?? 8B 40 04 89 83 5C 08 00 00";
constexpr uintptr_t kLevel = 0x14BC;
constexpr uintptr_t kMaxLevel = 0x2B6C;
constexpr uintptr_t kLevelTable = 0x2078;
constexpr uintptr_t kLevelCount = 0xAF4;    // inside the table
constexpr uintptr_t kLevelEntries = 0x20;   // inside the table
constexpr uintptr_t kLevelEntrySize = 0x1C;
constexpr uintptr_t kMaxHpB = 0x85C;
constexpr uintptr_t kMaxHpA = 0x16948;
constexpr uintptr_t kHealth = 0x10668;
constexpr uintptr_t kHealthMirror = 0x858;

constexpr uintptr_t kItems = 4;             // from the money address
constexpr uint32_t kHeld = 0x70000;
constexpr uint32_t kFree = 0xFFFFFFFF;

}  // namespace

void Trainer::ResolveProgress() {
    if (expOff_) return;
    auto hits = ScanModule(Pattern(kSetLevelSig), 2);
    if (hits.size() != 1) return;
    int32_t rel = 0;
    if (!Read(hits[0] + 0x2C, rel)) return;
    expOff_ = hits[0] + 0x30 + rel - base_;
    logx::Write("upgrades: set-level fn +%llX, EXP global +%llX", static_cast<unsigned long long>(hits[0] - base_),
                static_cast<unsigned long long>(expOff_));
}

bool Trainer::ReadLevel(int& level, int& exp) const {
    uintptr_t e;
    return expOff_ && Entity(e) && Read(e + kLevel, level) && Read(base_ + expOff_, exp) && level >= 1 && level <= 999;
}

int Trainer::MaxLevel() const {
    uintptr_t e;
    int maxLevel = 0, count = 0;
    if (!Entity(e) || !Read(e + kMaxLevel, maxLevel) || !Read(e + kLevelTable + kLevelCount, count)) return 0;
    return std::min(maxLevel, count);
}

bool Trainer::SetLevel(int level) {
    uintptr_t e;
    if (!expOff_ || !Entity(e)) {
        lastError_ = i18n::T(i18n::S::ErrProgress);
        return false;
    }
    const int top = MaxLevel();
    if (top < 1 || top > 999) {
        lastError_ = i18n::T(i18n::S::ErrProgress);
        return false;
    }
    level = std::clamp(level, 1, top);
    const uintptr_t entry = e + kLevelTable + kLevelEntries + (level - 1) * kLevelEntrySize;
    int32_t exp = 0, hpB = 0, hpA = 0;
    if (!Read(entry, exp) || !Read(entry + 4, hpB) || !Read(e + kMaxHpA, hpA) || exp < 0 || hpB <= 0) {
        lastError_ = i18n::T(i18n::S::ErrProgress);
        return false;
    }
    const int32_t maxHp = hpA + hpB;
    const bool ok = WriteVal(base_ + expOff_, exp) && WriteVal(e + kMaxHpB, hpB) && WriteVal(e + kHealth, maxHp) &&
                    WriteVal(e + kHealthMirror, maxHp) && WriteVal(e + kLevel, level);
    logx::Write("set level %d: exp %d, max HP %d - %s", level, exp, maxHp, ok ? "ok" : "FAILED");
    if (!ok) lastError_ = i18n::Format(i18n::S::ErrWrite, "level");
    return ok;
}

// The inventory block starts right after money. It is only accepted when every active item slot looks like one.
bool Trainer::ReadInventoryBlock(std::vector<uint8_t>& out) const {
    uintptr_t money = 0;
    if (!process_ || !fundsPtrOff_ || !Read(base_ + fundsPtrOff_, money) || !money) return false;
    out.resize(inv::kBlockSize);
    SIZE_T got = 0;
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(money + kItems), out.data(), out.size(), &got) ||
        got != out.size())
        return false;
    for (int i = 0; i < inv::View::kItemSlots; ++i) {
        uint32_t status;
        int32_t count;
        std::memcpy(&status, out.data() + i * inv::kItemStride + 4, 4);
        std::memcpy(&count, out.data() + i * inv::kItemStride + 8, 4);
        if ((status != kHeld && status != kFree) || count < -1 || count > 99999) return false;
    }
    return true;
}

bool Trainer::WriteInventoryBytes(size_t offset, const void* data, size_t n) {
    uintptr_t money = 0;
    if (offset + n > static_cast<size_t>(inv::kBlockSize) || !process_ || !fundsPtrOff_ ||
        !Read(base_ + fundsPtrOff_, money) || !money)
        return false;
    SIZE_T done = 0;
    const bool ok = WriteProcessMemory(process_, reinterpret_cast<LPVOID>(money + kItems + offset), data, n, &done) &&
                    done == n;
    if (!ok) logx::Write("live inventory: write of %zu bytes at +%zX FAILED", n, offset);
    return ok;
}

bool Trainer::SetFundsMax() {
    uintptr_t p = 0;
    int funds = 0;
    if (!ReadFunds(funds) || !Read(base_ + fundsPtrOff_, p) || !p) {
        lastError_ = i18n::T(i18n::S::ErrMoney);
        return false;
    }
    return AddFunds(9999999 - funds);
}

}  // namespace game
