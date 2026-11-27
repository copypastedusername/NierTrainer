// Enemy damage multiplier (from pooperShooter's NieR_Automata.CT, "Damage Cheats").
//
// The game subtracts damage from an enemy's HP ([entity+858]) in two places:
//   robots:  NieRAutomata.exe+66D478  sub [rdi+858],ebx        (29 9F 58 08 00 00)
//   animals: NieRAutomata.exe+4FDF3E  sub eax,edi ; comiss ... (2B C7 0F 2F D0)
// Each site jumps to a small cave that multiplies the damage register by an int stored
// in the cave, runs the original instructions and jumps back. Changing x2 -> x4 only
// rewrites that int. The player's HP lives at +10668, so these sites don't touch it.

#include <cstring>

#include "game.h"
#include "i18n.h"
#include "log.h"

namespace game {
namespace {

constexpr const char* kRobotsAob = "29 9F 58 08 00 00 8B";
constexpr const char* kAnimalsAob = "2B C7 0F 2F D0";
const std::vector<uint8_t> kRobotsOrig = {0x29, 0x9F, 0x58, 0x08, 0x00, 0x00};
const std::vector<uint8_t> kAnimalsOrig = {0x2B, 0xC7, 0x0F, 0x2F, 0xD0};

constexpr size_t kCaveSize = 0x1000;
constexpr uintptr_t kRobotsCode = 0x10;
constexpr uintptr_t kAnimalsCode = 0x40;
constexpr int64_t kRel32Limit = 0x7FFF0000;
constexpr int kMaxMultiplier = 10;

void PutRel32(std::vector<uint8_t>& out, uintptr_t from_next, uintptr_t to) {
    int32_t rel = static_cast<int32_t>(static_cast<int64_t>(to) - static_cast<int64_t>(from_next));
    uint8_t b[4];
    std::memcpy(b, &rel, 4);
    out.insert(out.end(), b, b + 4);
}

bool InRel32(uintptr_t a, uintptr_t b) {
    int64_t d = static_cast<int64_t>(a) - static_cast<int64_t>(b);
    return d > -kRel32Limit && d < kRel32Limit;
}

}  // namespace

void Trainer::ResolveDamage() {
    if (damage_.resolved) return;
    auto find = [this](const char* aob, const std::vector<uint8_t>& orig) -> uintptr_t {
        // First match, as in the CE table this comes from (confirmed working in game).
        auto hits = ScanModule(Pattern(aob), 1);
        return !hits.empty() && MatchesBytes(hits[0], orig) ? hits[0] : 0;
    };
    // Each site on its own: one found early must not stop the search for the other.
    if (!damage_.robots.site) damage_.robots.site = find(kRobotsAob, kRobotsOrig);
    if (!damage_.animals.site) damage_.animals.site = find(kAnimalsAob, kAnimalsOrig);
    damage_.available = damage_.robots.site || damage_.animals.site;
    damage_.resolved = damage_.robots.site && damage_.animals.site;  // keep retrying the missing one
}

uintptr_t Trainer::AllocNear(uintptr_t target, size_t size) {
    constexpr uintptr_t kGranularity = 0x10000;
    auto tryRange = [&](uintptr_t start, bool up) -> uintptr_t {
        uintptr_t a = start & ~(kGranularity - 1);
        for (int i = 0; i < 4096 && InRel32(a, target); ++i) {
            MEMORY_BASIC_INFORMATION mbi{};
            if (!VirtualQueryEx(process_, reinterpret_cast<LPCVOID>(a), &mbi, sizeof(mbi))) return 0;
            uintptr_t regionBase = reinterpret_cast<uintptr_t>(mbi.BaseAddress);
            if (mbi.State == MEM_FREE) {
                uintptr_t cand = (regionBase + kGranularity - 1) & ~(kGranularity - 1);
                if (cand + size <= regionBase + mbi.RegionSize && InRel32(cand, target)) {
                    void* p = VirtualAllocEx(process_, reinterpret_cast<LPVOID>(cand), size, MEM_RESERVE | MEM_COMMIT,
                                             PAGE_EXECUTE_READWRITE);
                    if (p) return reinterpret_cast<uintptr_t>(p);
                }
            }
            if (up) a = regionBase + mbi.RegionSize;
            else if (regionBase <= kGranularity) return 0;
            else a = (regionBase - 1) & ~(kGranularity - 1);
        }
        return 0;
    };
    uintptr_t p = tryRange(base_ + size_, true);
    if (!p && base_ > kGranularity) p = tryRange(base_ - kGranularity, false);
    return p;
}

namespace {

// One mode word at [mem]: -1 = one-hit kill, otherwise the multiplier. Read once per hit, so a hit never
// sees a half-switched mode.
//   cmp dword [rip+mode],-1 ; jne +7 ; mov <reg>,<kill> ; jmp +7 ; imul <reg>,[rip+mode] ; <original> ; jmp back
std::vector<uint8_t> HookCode(uintptr_t c, uintptr_t mem, uint8_t movOpcode, uint32_t killValue, uint8_t imulModrm,
                              const std::vector<uint8_t>& orig, uintptr_t back) {
    std::vector<uint8_t> code = {0x83, 0x3D};
    PutRel32(code, c + 7, mem);
    code.insert(code.end(), {0xFF, 0x75, 0x07, movOpcode});
    uint8_t kv[4];
    std::memcpy(kv, &killValue, 4);
    code.insert(code.end(), kv, kv + 4);
    code.insert(code.end(), {0xEB, 0x07, 0x0F, 0xAF, imulModrm});
    PutRel32(code, c + code.size() + 4, mem);
    code.insert(code.end(), orig.begin(), orig.end());
    code.push_back(0xE9);
    PutRel32(code, c + code.size() + 4, back);
    return code;
}

}  // namespace

bool Trainer::InstallDamage() {
    if (!damage_.mem) {
        uintptr_t hookSite = damage_.robots.site ? damage_.robots.site : damage_.animals.site;
        damage_.mem = AllocNear(hookSite, kCaveSize);
        if (!damage_.mem) { lastError_ = i18n::T(i18n::S::ErrNoAlloc); return false; }
    }
    const uintptr_t mem = damage_.mem;
    if (!WriteVal(mem, ModeWord())) return false;

    struct Site {
        DamageHook* hook;
        uintptr_t code;
        uint8_t movOpcode;
        uint32_t killValue;
        uint8_t imulModrm;
        const std::vector<uint8_t>* orig;
    };
    // ebx = damage at the robot site, edi at the animal site; kill values as in the CE table's Insta Kill.
    Site sites[] = {{&damage_.robots, mem + kRobotsCode, 0xBB, 999999, 0x1D, &kRobotsOrig},
                    {&damage_.animals, mem + kAnimalsCode, 0xBF, 999999999, 0x3D, &kAnimalsOrig}};

    // 1) Write every stub first: nothing jumps into the cave until all of its code is in place.
    for (const Site& s : sites) {
        if (!s.hook->site || s.hook->installed) continue;
        if (!InRel32(s.hook->site, s.code)) { lastError_ = i18n::T(i18n::S::ErrNoAlloc); return false; }
        auto code = HookCode(s.code, mem, s.movOpcode, s.killValue, s.imulModrm, *s.orig, s.hook->site + s.orig->size());
        if (!Write(s.code, code)) return false;
        s.hook->cave = s.code;
    }
    // 2) Publish the jumps; on failure undo the ones already written.
    for (const Site& s : sites) {
        if (!s.hook->site || s.hook->installed) continue;
        std::vector<uint8_t> jmp = {0xE9};
        PutRel32(jmp, s.hook->site + 5, s.code);
        while (jmp.size() < s.orig->size()) jmp.push_back(0x90);
        if (!Write(s.hook->site, jmp)) {
            UninstallDamage();
            lastError_ = i18n::Format(i18n::S::ErrWrite, "damage");
            return false;
        }
        s.hook->installed = true;
    }
    damage_.installed = damage_.robots.installed || damage_.animals.installed;
    return true;
}

void Trainer::UninstallDamage() {
    // The cave stays allocated: a game thread may still be inside it for a few instructions.
    if (damage_.robots.installed && Write(damage_.robots.site, kRobotsOrig)) damage_.robots.installed = false;
    if (damage_.animals.installed && Write(damage_.animals.site, kAnimalsOrig)) damage_.animals.installed = false;
    if (damage_.mem) WriteVal(damage_.mem, 1);
    damage_.installed = damage_.robots.installed || damage_.animals.installed;
}

int Trainer::ModeWord() const {
    if (damage_.kill) return -1;
    return damage_.multiplier < 1 ? 1 : damage_.multiplier;
}

bool Trainer::ApplyDamageState() {
    if (damage_.multiplier <= 1 && !damage_.kill) {
        if (damage_.installed) UninstallDamage();
        return true;
    }
    if (!damage_.available) {
        lastError_ = i18n::T(i18n::S::ErrDamageMissing);
        return false;
    }
    const bool complete = (!damage_.robots.site || damage_.robots.installed) &&
                          (!damage_.animals.site || damage_.animals.installed);
    if (!complete) return InstallDamage();
    return WriteVal(damage_.mem, ModeWord());
}

bool Trainer::SetDamageMultiplier(int m) {
    logx::Write("damage x%d", m);
    if (!process_) return false;
    // Multiplier and one-hit kill are exclusive: choosing x2+ turns the kill off.
    const int prevMult = damage_.multiplier;
    const bool prevKill = damage_.kill;
    damage_.multiplier = m < 1 ? 1 : (m > kMaxMultiplier ? kMaxMultiplier : m);  // keeps imul far from overflow
    if (damage_.multiplier > 1) damage_.kill = false;
    if (ApplyDamageState()) return true;
    damage_.multiplier = prevMult;
    damage_.kill = prevKill;
    return false;
}

bool Trainer::SetOneHitKill(bool on) {
    logx::Write("one-hit kill %s", on ? "on" : "off");
    if (!process_) return false;
    // Turning the kill on resets the multiplier to x1 (the two are exclusive).
    const bool prevKill = damage_.kill;
    const int prevMult = damage_.multiplier;
    damage_.kill = on;
    if (on) damage_.multiplier = 1;
    if (ApplyDamageState()) return true;
    damage_.kill = prevKill;
    damage_.multiplier = prevMult;
    return false;
}

}  // namespace game
