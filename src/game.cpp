#include "game.h"

#include "i18n.h"
#include "log.h"

#include <tlhelp32.h>

#include <algorithm>
#include <cstdlib>
#include <cstring>

namespace game {
namespace {

// The Steam build ships two executables; the Compat one is for older GPUs.
constexpr const wchar_t* kProcessNames[] = {L"NieRAutomata.exe", L"NieRAutomataCompat.exe"};
constexpr float kAttachRetrySec = 1.0f;
constexpr float kResolveRetrySec = 2.0f;
constexpr int kResolveRetries = 15;

// Money: the game itself does `mov rax,[global]; add [rax],ebx; mov rax,[global]; jns ...`
// (from pooperShooter's "Inf Money"). Its rip-relative operand gives the data shift of a new build.
constexpr const char* kFundsCodeSig = "48 8B 05 ?? ?? ?? ?? 01 18 48 8B 05 ?? ?? ?? ?? 79 08";
constexpr uintptr_t kFundsCodeOld = 0x80066A;
constexpr uintptr_t kFundsPtrOld = 0xF56180;
// Damage sites in the 2021 build (damage.cpp finds them by signature).
constexpr uintptr_t kRobotsOld = 0x66D478;
constexpr uintptr_t kAnimalsOld = 0x4FDF3E;

std::vector<uint8_t> Hex(const char* s) {
    std::vector<uint8_t> out;
    for (int v : Pattern(s)) out.push_back(static_cast<uint8_t>(v));
    return out;
}

// Code signatures are only searched in executable pages, so data that happens to match can't be patched.
bool ExecutableCode(const MEMORY_BASIC_INFORMATION& mbi) {
    if (mbi.State != MEM_COMMIT || (mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS))) return false;
    return (mbi.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)) != 0;
}

}  // namespace

std::vector<int> Pattern(const char* s) {
    std::vector<int> out;
    while (*s) {
        if (*s == ' ') { ++s; continue; }
        if (s[0] == '?') { out.push_back(-1); s += (s[1] == '?') ? 2 : 1; continue; }
        char buf[3] = {s[0], s[1], 0};
        out.push_back(static_cast<int>(std::strtoul(buf, nullptr, 16)));
        s += 2;
    }
    return out;
}

namespace {

// Signature part: found by a unique match, falls back to relocation if the signature fails.
PatchPart Sig(const char* sig, int skip, uintptr_t oldOff, const char* orig, const char* patched) {
    return PatchPart{sig, skip, oldOff, Pattern(orig), Hex(patched)};
}
// Old CE-table signature that already worked in game with "first match" semantics.
PatchPart SigFirst(const char* sig, uintptr_t oldOff, const char* orig, const char* patched) {
    PatchPart p = Sig(sig, 0, oldOff, orig, patched);
    p.firstMatch = true;
    return p;
}
PatchPart Optional(PatchPart p) {
    p.optional = true;
    return p;
}
// Relocated part: 2021 offset shifted by the nearest anchors, accepted only on exact original bytes.
PatchPart Reloc(uintptr_t oldOff, const char* orig, const char* patched) {
    return PatchPart{nullptr, 0, oldOff, Pattern(orig), Hex(patched)};
}

}  // namespace

Trainer::Trainer() {
    Get(PatchId::DoubleJump) = {"double jump", "",
                   {SigFirst("83 BB A8 14 00 00 02", 0x47E251, "83 BB A8 14 00 00 02", "83 BB A8 14 00 00 7F")}};
    Get(PatchId::AirDash) = {"air dash", "",
                   {SigFirst("75 1E 39 83 98 0A 01 00", 0x47E37B, "75 1E", "EB 1E")}};
    Get(PatchId::PodCooldown) = {"pod cooldown", "",
                   {Sig("0F C6 C0 00 F3 0F 11 84 C3 34 6A 01 00 F3 0F 11 84 C3 30 6A 01 00 41 83 FF 01", 4, 0x4FAFFD,
                        "F3 0F 11 84 C3 34 6A 01 00", "90 90 90 90 90 90 90 90 90")}};
    Get(PatchId::MenuAnywhere) = {"menu anywhere", "",
                   {Sig("85 C0 74 14 48 8B 03 48 8B CB FF 90 50 03 00 00 85 C0 74 04 33 C9 EB 05 B9 04 00 00 00", 2,
                        0x839342, "74 14", "90 90"),
                    Reloc(0x83924E, "0F 82 04 01 00 00", "90 90 90 90 90 90"),
                    Reloc(0x83923E, "0F 82 14 01 00 00", "90 90 90 90 90 90"),
                    Reloc(0x839234, "0F 85 1E 01 00 00", "90 90 90 90 90 90")}};
    Get(PatchId::FastDrownWarp) = {"fast drown recovery", "",
                   {Sig("48 8B CF E8 ?? ?? ?? ?? E9 E0 35 00 00 48 8B CF E8 ?? ?? ?? ?? E9 D3 35 00 00 "
                        "48 8B CF E8 ?? ?? ?? ?? E9 C6 35 00 00",
                        0x10, 0x503A12, "E8 ?? ?? ?? ??", "EB 2F 90 90 90")}};
    Get(PatchId::PascalAI) = {"pascal ai", "",
                   {Sig("E9 48 07 00 00 48 8B CF E8 ?? ?? ?? ?? F6 87 C4 05 00 00 02 0F 85 33 07 00 00", 8, 0x7125AF,
                        "E8 ?? ?? ?? ??", "90 90 90 90 90")}};
    // From NieRHook (MIT): no surrounding code is known, so relocation + exact bytes only.
    Get(PatchId::SaveAnywhere) = {"save anywhere", "",
                   {Sig("0F 94 C0 C3 CC CC CC CC CC 83", 0, 0x38C7C7, "0F 94 C0", "B0 01 90")}};
    Get(PatchId::InfConsumables) = {"consumables", "",
                   {Sig("41 B8 FF FF FF FF 8B D3 48 8B", 0, 0x84410C, "41 B8 FF FF FF FF", "45 31 C0 90 90 90"),
                    Sig("41 B8 FF FF FF FF E8 ?? ?? ?? ?? 4C", 0, 0x7D604D, "41 B8 FF FF FF FF", "45 31 C0 90 90 90")}};
    Get(PatchId::InfBuffs) = {"buffs", "", {Sig("48 8B C4 55 48 8D 68 98 48 81 EC 60 01 00 00 48 C7 44 24 28", 0, 0x519DC0, "48 8B C4", "C3 90 90")}};
    // From pooperShooter's table: `sub [rbx+10668],edi` (player HP -= damage) -> `xor eax,eax` + nops.
    // xor keeps SF=0 so the following jns skips the "HP below zero" clamp.
    Get(PatchId::Godmode) = {"godmode", "",
                    {Sig("29 BB 68 06 01 00 8B 83 68 06 01 00 79 0A", 0, 0x432F18, "29 BB 68 06 01 00",
                         "31 C0 90 90 90 90"),
                     // Second player-damage path that the 2026 recompile produced (jns +0C variant).
                     Optional(Sig("29 BB 68 06 01 00 8B 83 68 06 01 00 79 0C", 0, 0, "29 BB 68 06 01 00",
                                  "31 C0 90 90 90 90")),
                     // Trial of Sand 6 ("no hit"): inside the hit-event dispatcher, after its own
                     // q092_trial/6 check, jump over the COLOSSEUM_FAILED send (the rest of the dispatcher
                     // still runs, so normal gameplay is untouched).
                     Optional(Sig("84 DB 0F 84 CE 00 00 00 BA CB E3 94 D6 48 8D 4C 24 38 E8 ?? ?? ?? ?? 44 89 74 24 48",
                                  8, 0, "BA CB E3 94 D6", "E9 28 00 00 00"))}};
    // NAPT "Keep Slow Walk After Talking to NPCs": `je` -> `jmp` over the loop that ends slow walking.
    Get(PatchId::KeepSlowWalk) = {"keep slow walk", "",
                                  {Sig("48 3B DD 74 53 0F 1F 80 00 00 00 00", 3, 0x34A4F7, "74 53", "EB 53")}};
    // NAPT "No Clip": collision flag only (walk through walls, gravity still on).
    Get(PatchId::NoCollision) = {"no collision", "",
                    {SigFirst("41 BD 01 00 00 00 75", 0x4E1431, "41 BD 01 00 00 00", "41 BD 00 00 00 00")}};
}

Trainer::~Trainer() {
    RestoreAll();
    Detach();
}

void Trainer::Tick(float dt) {
    if (process_) {
        DWORD code = 0;
        if (!GetExitCodeProcess(process_, &code) || code != STILL_ACTIVE) Detach();
    }
    if (!process_) {
        attachRetry_ -= dt;
        if (attachRetry_ > 0) return;
        attachRetry_ = kAttachRetrySec;
        if (!Attach()) return;
        ResolveAll();
    }

    // The exe may still be unpacking code right after launch: retry missing patches for a while.
    if (resolveTries_ < kResolveRetries) {
        resolveTimer_ -= dt;
        bool anyMissing = std::any_of(std::begin(patches_), std::end(patches_),
                                      [](const Patch& p) { return p.state == PatchState::Missing; });
        if ((anyMissing || !damage_.available || !trial_.resolved) && resolveTimer_ <= 0) {
            resolveTimer_ = kResolveRetrySec;
            ++resolveTries_;
            ResolveAll();
        }
    }

    // The player entity only exists once a save is loaded.
    if (!entityPtrOff_) {
        playerRetry_ -= dt;
        if (playerRetry_ <= 0) {
            playerRetry_ = 5.0f;
            ResolvePlayer();
        }
    }

    GodmodeTick();
    TrialTick(dt);
    TeleportTick(dt);

    if (teleportRestore_ >= 0) {
        teleportRestore_ -= dt;
        if (teleportRestore_ < 0) {
            Set(PatchId::NoCollision, false);
            Vec3 now{};
            if (ReadPos(now)) logx::Write("  collision back on, player at %.2f %.2f %.2f", now.x, now.y, now.z);
        }
    }
}

bool Trainer::Attach() {
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snap == INVALID_HANDLE_VALUE) return false;
    PROCESSENTRY32W pe{sizeof(pe)};
    DWORD pid = 0;
    for (BOOL ok = Process32FirstW(snap, &pe); ok; ok = Process32NextW(snap, &pe)) {
        for (const wchar_t* name : kProcessNames) {
            if (_wcsicmp(pe.szExeFile, name) == 0) { pid = pe.th32ProcessID; exeName_ = name; }
        }
        if (pid) break;
    }
    CloseHandle(snap);
    if (!pid) { lastError_.clear(); return false; }

    HANDLE proc = OpenProcess(PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION |
                                  PROCESS_QUERY_INFORMATION | SYNCHRONIZE, FALSE, pid);
    if (!proc) {
        lastError_ = i18n::T(i18n::S::ErrNoAccess);
        return false;
    }

    HANDLE msnap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
    MODULEENTRY32W me{sizeof(me)};
    bool found = false;
    if (msnap != INVALID_HANDLE_VALUE) {
        for (BOOL ok = Module32FirstW(msnap, &me); ok; ok = Module32NextW(msnap, &me)) {
            if (_wcsicmp(me.szModule, exeName_.c_str()) == 0) { found = true; break; }
        }
        CloseHandle(msnap);
    }
    if (!found) { CloseHandle(proc); return false; }  // still starting up

    process_ = proc;
    pid_ = pid;
    base_ = reinterpret_cast<uintptr_t>(me.modBaseAddr);
    size_ = me.modBaseSize;
    LONG lfanew = 0;
    peTimestamp_ = 0;
    if (Read(base_ + offsetof(IMAGE_DOS_HEADER, e_lfanew), lfanew)) {
        Read(base_ + lfanew + offsetof(IMAGE_NT_HEADERS64, FileHeader) + offsetof(IMAGE_FILE_HEADER, TimeDateStamp),
             peTimestamp_);
    }
    logx::Write("attached to %ls pid %lu, base %llX, size %zX, PE timestamp %08lX", exeName_.c_str(), pid,
                static_cast<unsigned long long>(base_), size_, peTimestamp_);
    lastError_.clear();
    resolveTries_ = 0;
    resolveTimer_ = kResolveRetrySec;
    playerRetry_ = 0;
    return true;
}

void Trainer::Detach() {
    if (process_) logx::Write("detached from pid %lu", pid_);
    if (process_) CloseHandle(process_);
    process_ = nullptr;
    pid_ = 0;
    base_ = size_ = 0;
    teleportRestore_ = -1;
    godmode_ = false;  // a new game process starts clean
    damage_ = DamageState{};  // the caves died with the process
    trial_ = TrialState{};
    expOff_ = 0;
    tp_ = TeleportState{};
    playerHandleOff_ = slotBoundOff_ = slotTableOff_ = cameraTargetOff_ = 0;
    anchors_.clear();
    fundsPtrOff_ = entityPtrOff_ = 0;
    dataDeltas_.clear();

    for (auto& p : patches_) {
        p.state = PatchState::Unresolved;
        for (auto& part : p.parts) { part.addr = 0; part.saved.clear(); }
    }
}

// ---------------------------------------------------------------------------------------------
// Resolution: pass 1 finds every signature (these become anchors), pass 2 relocates the rest.

void Trainer::ResolveAll() {
    for (auto& p : patches_) {
        if (p.state == PatchState::On || p.state == PatchState::Off) continue;
        for (auto& part : p.parts)
            if (part.sig && !part.addr) ResolveSigPart(part);
    }

    anchors_.clear();
    for (const auto& p : patches_)
        for (const auto& part : p.parts)
            if (part.sig && part.addr && part.oldOff) anchors_.push_back({part.oldOff, part.addr - base_});
    ResolveDamage();
    ResolveTrial();
    ResolveProgress();
    if (damage_.robots.site) anchors_.push_back({kRobotsOld, damage_.robots.site - base_});
    if (damage_.animals.site) anchors_.push_back({kAnimalsOld, damage_.animals.site - base_});
    ResolveDataAnchors();

    for (auto& p : patches_) {
        if (p.state == PatchState::On || p.state == PatchState::Off) continue;
        std::vector<Anchor> local;
        bool ok = true;
        for (auto& part : p.parts) {
            if (!part.addr && part.oldOff) ResolveRelocPart(part, local);
            if (part.addr) local.push_back({part.oldOff ? part.oldOff : part.addr - base_, part.addr - base_});
            else if (!part.optional) ok = false;
        }
        if (!ok) { p.state = PatchState::Missing; continue; }
        p.state = MatchesBytes(p.parts[0].addr, p.parts[0].patched) &&
                          p.parts[0].patched != p.parts[0].saved
                      ? PatchState::On
                      : PatchState::Off;
    }
    ResolvePlayer();
    const std::string report = Report(false);
    if (report != lastReport_) {  // retries repeat every few seconds: log only what changed
        lastReport_ = report;
        logx::Write("resolve pass:\n%s", report.c_str());
    }
}

bool Trainer::AcceptAt(PatchPart& part, uintptr_t addr) {
    if (addr < base_ || addr + part.orig.size() > base_ + size_) return false;
    MEMORY_BASIC_INFORMATION mbi{};
    if (!VirtualQueryEx(process_, reinterpret_cast<LPCVOID>(addr), &mbi, sizeof(mbi)) || !ExecutableCode(mbi))
        return false;
    std::vector<uint8_t> cur(part.orig.size());
    SIZE_T n = 0;
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(addr), cur.data(), cur.size(), &n) || n != cur.size())
        return false;
    bool isOrig = true, origExact = true;
    for (size_t i = 0; i < cur.size(); ++i) {
        if (part.orig[i] < 0) origExact = false;
        else if (cur[i] != part.orig[i]) isOrig = false;
    }
    if (isOrig) {
        part.saved = cur;
    } else if (cur == part.patched && origExact) {
        // Left patched by an earlier run that didn't exit cleanly: we still know the original.
        part.saved.assign(part.orig.begin(), part.orig.end());
    } else {
        return false;
    }
    part.addr = addr;
    return true;
}

bool Trainer::ResolveSigPart(PatchPart& part) {
    std::vector<int> pat = Pattern(part.sig);
    auto hits = ScanModule(pat, 2);
    if (hits.empty()) {  // maybe currently patched: search the patched form
        for (size_t i = 0; i < part.patched.size() && part.skip + i < pat.size(); ++i)
            pat[part.skip + i] = part.patched[i];
        hits = ScanModule(pat, 2);
    }
    if (hits.empty() || (hits.size() > 1 && !part.firstMatch)) return false;
    return AcceptAt(part, hits[0] + part.skip);
}

bool Trainer::ResolveRelocPart(PatchPart& part, const std::vector<Anchor>& local) {
    std::vector<uintptr_t> tried;
    auto attempt = [&](intptr_t delta) {
        uintptr_t a = base_ + part.oldOff + delta;
        if (std::find(tried.begin(), tried.end(), a) != tried.end()) return false;
        tried.push_back(a);
        return AcceptAt(part, a);
    };
    if (attempt(0)) return true;  // 2021 build
    for (const auto& an : local)  // other parts of the same patch: same function, same shift
        if (attempt(static_cast<intptr_t>(an.newOff - an.oldOff))) return true;
    std::vector<Anchor> sorted = anchors_;
    std::sort(sorted.begin(), sorted.end(), [&](const Anchor& a, const Anchor& b) {
        auto dist = [&](const Anchor& x) {
            return x.oldOff > part.oldOff ? x.oldOff - part.oldOff : part.oldOff - x.oldOff;
        };
        return dist(a) < dist(b);
    });
    for (const auto& an : sorted)
        if (attempt(static_cast<intptr_t>(an.newOff - an.oldOff))) return true;
    return false;
}

void Trainer::ResolveDataAnchors() {
    if (fundsPtrOff_) return;
    dataDeltas_ = {0};
    auto hits = ScanModule(Pattern(kFundsCodeSig), 4);
    if (hits.empty()) return;
    // The 2026 build has this code twice; accept only if every copy decodes to the same global.
    uintptr_t global = 0;
    for (uintptr_t h : hits) {
        int32_t rel = 0;
        if (!Read(h + 3, rel)) return;
        uintptr_t g = h + 7 + rel;
        if (global && g != global) return;
        global = g;
    }
    fundsPtrOff_ = global - base_;
    if (hits.size() == 1) anchors_.push_back({kFundsCodeOld, hits[0] - base_});  // a duplicate is no anchor
    intptr_t d = static_cast<intptr_t>(fundsPtrOff_) - static_cast<intptr_t>(kFundsPtrOld);
    if (d != 0) dataDeltas_.push_back(d);
}

std::vector<uintptr_t> Trainer::ScanModule(const std::vector<int>& pattern, size_t maxHits) const {
    std::vector<uintptr_t> hits;
    const uintptr_t end = base_ + size_;
    std::vector<uint8_t> buf;
    MEMORY_BASIC_INFORMATION mbi{};
    for (uintptr_t a = base_; a < end && hits.size() < maxHits;) {
        if (!VirtualQueryEx(process_, reinterpret_cast<LPCVOID>(a), &mbi, sizeof(mbi))) break;
        uintptr_t regionEnd = std::min(reinterpret_cast<uintptr_t>(mbi.BaseAddress) + mbi.RegionSize, end);
        if (ExecutableCode(mbi) && regionEnd > a) {
            buf.resize(regionEnd - a);
            SIZE_T got = 0;
            if (ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(a), buf.data(), buf.size(), &got) &&
                got >= pattern.size()) {
                for (size_t i = 0; i + pattern.size() <= got && hits.size() < maxHits; ++i) {
                    size_t j = 0;
                    while (j < pattern.size() && (pattern[j] < 0 || buf[i + j] == pattern[j])) ++j;
                    if (j == pattern.size()) hits.push_back(a + i);
                }
            }
        }
        a = regionEnd;
    }
    return hits;
}

uintptr_t Trainer::ScanUnique(const char* sig) const {
    auto hits = ScanModule(Pattern(sig), 2);
    return hits.size() == 1 ? hits[0] : 0;
}

bool Trainer::Matches(uintptr_t addr, const std::vector<int>& pattern) const {
    std::vector<uint8_t> got(pattern.size());
    SIZE_T n = 0;
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(addr), got.data(), got.size(), &n) || n != got.size())
        return false;
    for (size_t i = 0; i < got.size(); ++i)
        if (pattern[i] >= 0 && got[i] != pattern[i]) return false;
    return true;
}

bool Trainer::MatchesBytes(uintptr_t addr, const std::vector<uint8_t>& bytes) const {
    std::vector<uint8_t> got(bytes.size());
    SIZE_T n = 0;
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(addr), got.data(), got.size(), &n)) return false;
    return n == bytes.size() && got == bytes;
}

bool Trainer::Write(uintptr_t addr, const std::vector<uint8_t>& bytes) {
    auto* p = reinterpret_cast<LPVOID>(addr);
    DWORD old = 0;
    if (!VirtualProtectEx(process_, p, bytes.size(), PAGE_EXECUTE_READWRITE, &old)) return false;
    SIZE_T n = 0;
    BOOL ok = WriteProcessMemory(process_, p, bytes.data(), bytes.size(), &n);
    VirtualProtectEx(process_, p, bytes.size(), old, &old);
    FlushInstructionCache(process_, p, bytes.size());
    return ok && n == bytes.size();
}

// ---------------------------------------------------------------------------------------------

bool Trainer::Set(PatchId id, bool on) {
    Patch& p = Get(id);
    if (!process_ || (p.state != PatchState::On && p.state != PatchState::Off)) return false;
    if (id == PatchId::NoCollision) teleportRestore_ = -1;  // a user toggle wins over a pending restore
    // All parts or none: if one write fails, put the parts already written back.
    std::vector<PatchPart*> done;
    for (auto& part : p.parts) {
        if (!part.addr) continue;
        if (!Write(part.addr, on ? part.patched : part.saved)) {
            for (PatchPart* d : done) Write(d->addr, on ? d->saved : d->patched);
            lastError_ = i18n::Format(i18n::S::ErrWrite, p.name);
            logx::Write("%s %s: write FAILED", p.name, on ? "on" : "off");
            return false;
        }
        done.push_back(&part);
    }
    p.state = on ? PatchState::On : PatchState::Off;
    logx::Write("%s %s", p.name, on ? "on" : "off");
    return true;
}

bool Trainer::Toggle(PatchId id) { return Set(id, Get(id).state != PatchState::On); }

bool Trainer::RestoreAll() {
    godmode_ = false;  // stop the HP refill first
    teleportRestore_ = -1;
    if (!process_) return true;
    UninstallTrial();
    bool ok = SetOneHitKill(false) && SetDamageMultiplier(1) && !damage_.installed && !trial_.installed &&
              !trial_.fieldInstalled;
    // Every resolved site, whatever the patch state says: a partially failed toggle may have left bytes behind.
    for (auto& p : patches_) {
        for (auto& part : p.parts) {
            if (!part.addr || part.saved.empty()) continue;
            if (!MatchesBytes(part.addr, part.saved)) Write(part.addr, part.saved);
            if (!MatchesBytes(part.addr, part.saved)) ok = false;
        }
        if (p.state == PatchState::On) p.state = PatchState::Off;
    }
    if (!ok) lastError_ = i18n::Format(i18n::S::ErrWrite, "restore");
    logx::Write("restore all: %s", ok ? "ok" : "FAILED");
    return ok;
}

}  // namespace game
