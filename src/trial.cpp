// Trial skip for the arena trials (DLC "Trial of Sand", quest q092, and the other ColosseumAction arenas).
//
// The game finishes a wave when every enemy of it is dead, then starts the next one and finally scores the
// trial. So the skip kills the live enemies through the game's own death path and lets everything else run
// as designed (Ghidra, Nov 2026 build):
//   ColosseumAction update   — runs every frame while an arena is active; we hook `mov rdi,rcx; xor r15d,r15d`.
//   EnemyGenerator.setDieRtn — for each enemy handle: resolve(handle) -> entity, cast(entity) -> enemy,
//                              enemy->vtbl[0x550]() (= request death).
//   death request (vtbl+550) — itself checks isAction(enemy, 0xA9) "already dying"; we skip those so a
//                              dying enemy is never pushed into a second death state.
// The hook walks the global entity slot table (the same table `resolve` reads), so it doesn't need to know the
// quest's generators. It only runs inside the arena update, so nothing outside a trial is touched.
//
// "Kill everything around" runs the same pass outside the arenas. Its hook sits at the entry of the engine's
// per-frame OS update (message pump, main thread): it runs once a frame before the game logic, while the
// worker threads that update the entities are idle, which is the safe moment to change an enemy's state.
// The player is skipped. Animals (boars, moose: classes Baa000/Baa010 <- BaAnimal) are not EmBase, so the
// enemy cast drops them; for them the pass does what the animal hit handler does on a lethal hit
// (FUN_1405132f0): HP to 0, then setAction(0x13) unless the action is already 0x0F or 0x13-0x15.

#include <algorithm>
#include <cstring>
#include <functional>

#include "game.h"
#include "asm.h"
#include "i18n.h"
#include "log.h"

namespace game {
namespace {

constexpr const char* kHookSig = "48 8B F9 45 33 FF 44 89 7D ?? 8B 41 48 FF C8 83 F8 0A";
const std::vector<uint8_t> kHookOrig = {0x48, 0x8B, 0xF9, 0x45, 0x33, 0xFF};
// Inside setDieRtn: lea rcx,[rbx+8] ; call resolve ; mov rcx,rax ; call cast ; test rax,rax ; jz ; ... call [rdx+550]
constexpr const char* kDieSig =
    "48 8D 4B 08 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? 48 85 C0 74 ?? 48 8B 10 48 8B C8 FF 92 50 05 00 00";
// Enemy death request (vtbl+550): push rbx ; sub rsp,30 ; mov edx,A9 ; mov rbx,rcx ; call isAction ; ...
constexpr const char* kKillFnSig = "40 53 48 83 EC 30 BA A9 00 00 00 48 8B D9 E8 ?? ?? ?? ?? 85 C0 C7 44 24 20 00 00 00 00";
// Handle resolver: ... cmp ecx,[rip+bound] ; jae ; shl rcx,4 ; add rcx,[rip+table] ...
constexpr const char* kResolverSig = "8B 11 85 D2 74 35 8B C2 C1 F8 08 0F B7 C8 3B 0D ?? ?? ?? ?? 73 25 48 C1 E1 04 48 03 0D";

// Engine per-frame OS update (Hw): mov [rsp+18],rbp ; push rsi ; sub rsp,50 ; cookie ; cmp [rip+..],0 ; mov esi,r8d
constexpr const char* kPumpSig =
    "48 89 6C 24 18 56 48 83 EC 50 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 44 24 48 83 3D ?? ?? ?? ?? 00 41 8B F0";
const std::vector<uint8_t> kPumpOrig = {0x48, 0x89, 0x6C, 0x24, 0x18};
// The same two sites with our jump still in place: a trainer that was killed or crashed never took it out.
constexpr const char* kHookLeftSig = "E9 ?? ?? ?? ?? 90 44 89 7D ?? 8B 41 48 FF C8 83 F8 0A";
constexpr const char* kPumpLeftSig =
    "E9 ?? ?? ?? ?? 56 48 83 EC 50 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 44 24 48 83 3D ?? ?? ?? ?? 00 41 8B F0";

// The engine's per-class cast helpers all look like this (obj -> obj if it is kind of <info>, else 0):
//   push rbx ; sub rsp,20 ; mov rbx,rcx ; test rcx,rcx ; je ; mov rax,[rcx] ; call [rax+18] ; mov rcx,rax ;
//   lea rdx,[rip+info] ; call isKindOf
// The one whose class info is named "BaAnimal" is the animal cast.
constexpr const char* kClassCastSig =
    "40 53 48 83 EC 20 48 8B D9 48 85 C9 74 26 48 8B 01 FF 50 18 48 8B C8 48 8D 15 ?? ?? ?? ?? E8";
constexpr uintptr_t kClassInfoName = 0x28;  // class info: [0] parent, [+28] name

constexpr size_t kCaveSize = 0x1000;
constexpr uintptr_t kCode = 0x10;  // [mem+0] = request flag, code after it

int32_t Rel32At(const std::vector<uint8_t>& code, size_t at) {
    int32_t v;
    std::memcpy(&v, &code[at], 4);
    return v;
}

std::vector<uint8_t> JumpTo(uintptr_t from, uintptr_t to, size_t len) {
    std::vector<uint8_t> j = {0xE9};
    int32_t r = static_cast<int32_t>(static_cast<int64_t>(to) - static_cast<int64_t>(from + 5));
    uint8_t t[4];
    std::memcpy(t, &r, 4);
    j.insert(j.end(), t, t + 4);
    while (j.size() < len) j.push_back(0x90);
    return j;
}

}  // namespace

// A jump at `site` into a cave of ours from an earlier run (killed or crashed, so it never cleaned up): the
// cave ends with the original bytes and a jump back to site+len. Put the original bytes back right away; the
// cave stays allocated in the game and is reused when the hook is needed again.
bool Trainer::ClearLeftHook(uintptr_t site, const std::vector<uint8_t>& orig, uintptr_t& mem) {
    std::vector<uint8_t> jmp(5), code(kCaveSize - kCode);
    SIZE_T n = 0;
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(site), jmp.data(), jmp.size(), &n) || jmp[0] != 0xE9)
        return false;
    const uintptr_t c = site + 5 + Rel32At(jmp, 1);
    if (!ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(c), code.data(), code.size(), &n) || n != code.size())
        return false;
    for (size_t i = 0; i + orig.size() + 5 <= code.size(); ++i) {
        if (!std::equal(orig.begin(), orig.end(), code.begin() + i) || code[i + orig.size()] != 0xE9) continue;
        const size_t at = i + orig.size();
        if (c + at + 5 + Rel32At(code, at + 1) != site + orig.size()) continue;
        if (!Write(site, orig)) return false;
        mem = c - kCode;
        logx::Write("removed a hook left by an earlier run at +%llX", static_cast<unsigned long long>(site - base_));
        return true;
    }
    return false;
}

void Trainer::ResolveTrial() {
    if (trial_.resolved) return;
    auto unique = [this](const char* sig) {
        auto hits = ScanModule(Pattern(sig), 2);
        return hits.size() == 1 ? hits[0] : 0;
    };
    uintptr_t hook = unique(kHookSig), die = unique(kDieSig), kill = unique(kKillFnSig), res = unique(kResolverSig);
    bool hookLeft = false;
    if (!hook) hookLeft = (hook = unique(kHookLeftSig)) != 0;
    if (!hook || !die || !kill || !res || (!hookLeft && !MatchesBytes(hook, kHookOrig))) return;
    if (hookLeft && !ClearLeftHook(hook, kHookOrig, trial_.mem)) return;
    std::vector<uint8_t> d(0x24), k(0x14), r(0x21);
    SIZE_T n = 0;
    auto readAll = [&](uintptr_t at, std::vector<uint8_t>& buf) {
        return ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(at), buf.data(), buf.size(), &n) && n == buf.size();
    };
    if (!readAll(die, d) || !readAll(kill, k) || !readAll(res, r)) return;
    trial_.hookSite = hook;
    trial_.resolveFn = die + 9 + Rel32At(d, 5);
    trial_.castFn = die + 17 + Rel32At(d, 13);
    trial_.isActionFn = kill + 19 + Rel32At(k, 15);
    trial_.boundGlobal = res + 0x14 + Rel32At(r, 0x10);
    trial_.tableGlobal = res + 0x21 + Rel32At(r, 0x1D);
    trial_.resolved = trial_.resolveFn == res;  // the resolver called by setDieRtn must be the one we decoded
    if (!trial_.resolved) return;
    for (uintptr_t cast : ScanModule(Pattern(kClassCastSig), 64)) {
        std::vector<uint8_t> c(0x1E);
        char name[9] = {};
        uintptr_t namePtr = 0;
        if (!readAll(cast, c)) continue;
        const uintptr_t info = cast + 0x1E + Rel32At(c, 0x1A);
        if (Read(info + kClassInfoName, namePtr) && namePtr &&
            ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(namePtr), name, sizeof(name), &n) &&
            std::memcmp(name, "BaAnimal", 9) == 0) {
            trial_.animalCastFn = cast;
            break;
        }
    }
    if (const uintptr_t pump = unique(kPumpSig); pump && MatchesBytes(pump, kPumpOrig)) {
        trial_.pumpSite = pump;
    } else if (const uintptr_t left = unique(kPumpLeftSig); left && ClearLeftHook(left, kPumpOrig, trial_.fieldMem)) {
        trial_.pumpSite = left;
    }
}

bool Trainer::InstallFieldKill() {
    if (trial_.fieldInstalled) return true;
    if (!KillAllAvailable()) { lastError_ = i18n::T(i18n::S::NotFoundVersion); return false; }
    if (!trial_.fieldMem) {
        trial_.fieldMem = AllocNear(trial_.pumpSite, kCaveSize);
        if (!trial_.fieldMem) { lastError_ = i18n::T(i18n::S::ErrNoAlloc); return false; }
    }
    const uintptr_t mem = trial_.fieldMem, c = mem + kCode, handle = base_ + playerHandleOff_;
    Asm a(c);
    const int tail = a.label();
    // No player (title, loading): leave the request set, so it fires once one exists or expires (TrialTick).
    a.bytes({0x48, 0xB8}); a.imm64(handle);                                  // mov rax,&controlled handle
    a.bytes({0x83, 0x38, 0x00}); a.bytes({0x0F, 0x84}); a.rel(tail);        // cmp dword [rax],0 ; je tail
    a.bytes({0xF0, 0x0F, 0xBA, 0x35}); a.relAbs(mem, 1); a.bytes({0x00});   // lock btr dword [rip+request],0
    a.bytes({0x0F, 0x83}); a.rel(tail);                                      // jnc tail (no request)
    EmitKillPass(a, [&a, handle] {
        a.bytes({0x48, 0xBA}); a.imm64(handle);                              // mov rdx,&controlled handle
        a.bytes({0x3B, 0x02});                                               // cmp eax,[rdx]
    }, trial_.animalCastFn);
    a.bind(tail);
    a.b.insert(a.b.end(), kPumpOrig.begin(), kPumpOrig.end());               // mov [rsp+18],rbp
    a.bytes({0xE9}); a.relAbs(trial_.pumpSite + kPumpOrig.size());           // back
    if (!a.finish() || a.b.size() > kCaveSize - kCode) return false;
    if (!WriteVal(mem, 0) || !Write(c, a.b)) return false;
    if (!Write(trial_.pumpSite, JumpTo(trial_.pumpSite, c, kPumpOrig.size()))) return false;
    trial_.fieldInstalled = true;
    return true;
}

// One pass over the entity slot table: every live enemy that is not already dying gets the game's own death
// request. `skipPlayer` emits a `cmp eax,<controlled handle>` (eax = slot handle). Saves and restores the
// volatile registers and xmm0-5; rbx, rsi and rbp are used and restored too. With `animalCast` set, animals
// die as well (see the top of the file).
void Trainer::EmitKillPass(Asm& a, const std::function<void()>& skipPlayer, uintptr_t animalCast) const {
    const int loop = a.label(), next = a.label(), done = a.label(), animal = a.label();
    a.bytes({0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x53, 0x56, 0x55});  // push volatiles,rbx,rsi,rbp
    a.bytes({0x48, 0x89, 0xE5});                                      // mov rbp,rsp
    a.bytes({0x48, 0x83, 0xE4, 0xF0});                                // and rsp,-16
    a.bytes({0x48, 0x81, 0xEC}); a.imm32(0x90);                       // sub rsp,0x90 (shadow, 5th arg, xmm0-5)
    for (uint8_t i = 0; i < 6; ++i) a.bytes({0xF3, 0x0F, 0x7F, static_cast<uint8_t>(0x44 | (i << 3)), 0x24, static_cast<uint8_t>(0x28 + i * 16)});
    a.bytes({0x31, 0xDB});                                            // xor ebx,ebx
    a.bind(loop);
    a.bytes({0x48, 0xB8}); a.imm64(trial_.boundGlobal);               // mov rax,&bound
    a.bytes({0x3B, 0x18});                                            // cmp ebx,[rax]
    a.bytes({0x0F, 0x83}); a.rel(done);                               // jae done
    a.bytes({0x48, 0xB8}); a.imm64(trial_.tableGlobal);               // mov rax,&table
    a.bytes({0x48, 0x8B, 0x08});                                      // mov rcx,[rax]
    a.bytes({0x48, 0x85, 0xC9}); a.bytes({0x0F, 0x84}); a.rel(done);  // no table -> done
    a.bytes({0x89, 0xD8, 0x48, 0xC1, 0xE0, 0x04, 0x48, 0x01, 0xC1});  // mov eax,ebx ; shl rax,4 ; add rcx,rax (&slot)
    a.bytes({0x8B, 0x01});                                            // mov eax,[rcx] (handle)
    a.bytes({0x85, 0xC0}); a.bytes({0x0F, 0x84}); a.rel(next);        // empty slot -> next
    skipPlayer(); a.bytes({0x0F, 0x84}); a.rel(next);                 // the machine the player controls -> next
    a.bytes({0xC1, 0xE8, 0x08, 0x0F, 0xB7, 0xC0, 0x39, 0xD8});        // shr eax,8 ; movzx eax,ax ; cmp eax,ebx
    a.bytes({0x0F, 0x85}); a.rel(next);                               // handle of another slot -> next
    a.callAbs(trial_.resolveFn);                                      // rax = entity (validated by the game)
    a.bytes({0x48, 0x85, 0xC0}); a.bytes({0x0F, 0x84}); a.rel(next);
    a.bytes({0x48, 0x89, 0xC6});                                      // mov rsi,rax (entity)
    a.bytes({0x48, 0x89, 0xC1}); a.callAbs(trial_.castFn);            // rax = enemy or 0
    a.bytes({0x48, 0x85, 0xC0}); a.bytes({0x0F, 0x84}); a.rel(animalCast ? animal : next);
    a.bytes({0x48, 0x89, 0xC6});                                      // mov rsi,rax
    a.bytes({0x48, 0x89, 0xF1, 0xBA}); a.imm32(0xA9);                 // mov rcx,rsi ; mov edx,0xA9
    a.callAbs(trial_.isActionFn);                                     // already dying (A9)?
    a.bytes({0x85, 0xC0}); a.bytes({0x0F, 0x85}); a.rel(next);
    a.bytes({0x48, 0x89, 0xF1, 0xBA}); a.imm32(0xAC);
    a.callAbs(trial_.isActionFn);                                     // dead / removing (AC)?
    a.bytes({0x85, 0xC0}); a.bytes({0x0F, 0x85}); a.rel(next);
    a.bytes({0x48, 0x89, 0xF1, 0x48, 0x8B, 0x06, 0xFF, 0x90}); a.imm32(0x550);  // rcx=enemy ; call [vtbl+550]
    a.bytes({0xE9}); a.rel(next);
    a.bind(animal);
    if (animalCast) {
        a.bytes({0x48, 0x8B, 0x4E, 0x60});                            // mov rcx,[rsi+60] (behavior)
        a.bytes({0x48, 0x85, 0xC9}); a.bytes({0x0F, 0x84}); a.rel(next);
        a.callAbs(animalCast);                                        // rax = animal or 0
        a.bytes({0x48, 0x85, 0xC0}); a.bytes({0x0F, 0x84}); a.rel(next);
        a.bytes({0x48, 0x89, 0xC6});                                  // mov rsi,rax
        a.bytes({0x8B, 0x86}); a.imm32(0x670);                        // mov eax,[rsi+670] (action)
        a.bytes({0x83, 0xF8, 0x0F}); a.bytes({0x0F, 0x84}); a.rel(next);              // cmp eax,0F ; je next
        a.bytes({0x83, 0xE8, 0x13, 0x83, 0xF8, 0x02}); a.bytes({0x0F, 0x86}); a.rel(next);  // 13..15: dying already
        a.bytes({0xC7, 0x86}); a.imm32(0x858); a.imm32(0);            // mov dword [rsi+858],0 (HP)
        a.bytes({0x48, 0xC7, 0x44, 0x24, 0x20}); a.imm32(0);          // mov qword [rsp+20],0 (5th arg)
        a.bytes({0x48, 0x89, 0xF1, 0xBA}); a.imm32(0x13);             // mov rcx,rsi ; mov edx,13
        a.bytes({0x45, 0x31, 0xC0, 0x45, 0x31, 0xC9});                // xor r8d,r8d ; xor r9d,r9d
        a.bytes({0x48, 0x8B, 0x06, 0xFF, 0x90}); a.imm32(0x90);       // call [vtbl+90] (setAction)
    }
    a.bind(next);
    a.bytes({0xFF, 0xC3, 0xE9}); a.rel(loop);                         // inc ebx ; jmp loop
    a.bind(done);
    for (uint8_t i = 0; i < 6; ++i) a.bytes({0xF3, 0x0F, 0x6F, static_cast<uint8_t>(0x44 | (i << 3)), 0x24, static_cast<uint8_t>(0x28 + i * 16)});
    a.bytes({0x48, 0x89, 0xEC});                                      // mov rsp,rbp
    a.bytes({0x5D, 0x5E, 0x5B, 0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58});  // pops
}

bool Trainer::InstallTrial() {
    if (trial_.installed) return true;
    if (!trial_.resolved) { lastError_ = i18n::T(i18n::S::NotFoundVersion); return false; }
    if (!trial_.mem) {
        trial_.mem = AllocNear(trial_.hookSite, kCaveSize);
        if (!trial_.mem) { lastError_ = i18n::T(i18n::S::ErrNoAlloc); return false; }
    }
    const uintptr_t mem = trial_.mem, c = mem + kCode;
    Asm a(c);
    const int tail = a.label();
    // Only during the battle phase of this arena: action state 6 and action+0x50 == 0 (rcx = ColosseumAction).
    a.bytes({0x83, 0x79, 0x48, 0x06}); a.bytes({0x0F, 0x85}); a.rel(tail);   // cmp dword [rcx+48],6 ; jne tail
    a.bytes({0x83, 0x79, 0x50, 0x00}); a.bytes({0x0F, 0x85}); a.rel(tail);   // cmp dword [rcx+50],0 ; jne tail
    a.bytes({0xF0, 0x0F, 0xBA, 0x35}); a.relAbs(mem, 1); a.bytes({0x00});   // lock btr dword [rip+request],0
    a.bytes({0x0F, 0x83}); a.rel(tail);                                      // jnc tail (no request)
    a.bytes({0x48, 0x89, 0xCF});                                             // mov rdi,rcx (action; the replay sets rdi anyway)
    EmitKillPass(a, [&a] { a.bytes({0x3B, 0x47, 0x70}); }, 0);  // cmp eax,[rdi+70]: the machine the player controls
    a.bind(tail);
    a.b.insert(a.b.end(), kHookOrig.begin(), kHookOrig.end());        // mov rdi,rcx ; xor r15d,r15d
    a.bytes({0xE9}); a.relAbs(trial_.hookSite + kHookOrig.size());    // back
    if (!a.finish() || a.b.size() > kCaveSize - kCode) return false;

    if (!WriteVal(mem, 0) || !Write(c, a.b)) return false;
    if (!Write(trial_.hookSite, JumpTo(trial_.hookSite, c, kHookOrig.size()))) return false;
    trial_.installed = true;
    return true;
}

void Trainer::UninstallTrial() {
    trial_.autoSkip = false;
    if (trial_.mem) WriteVal(trial_.mem, 0);
    if (trial_.installed && Write(trial_.hookSite, kHookOrig)) trial_.installed = false;
    if (trial_.fieldMem) WriteVal(trial_.fieldMem, 0);
    if (trial_.fieldInstalled && Write(trial_.pumpSite, kPumpOrig)) trial_.fieldInstalled = false;
}

bool Trainer::KillWave() {
    logx::Write("kill wave request");
    if (!process_) return false;
    if (!InstallTrial()) return false;
    trial_.pendingSec = kTrialRequestTtl;
    return WriteVal(trial_.mem, 1);
}

bool Trainer::KillAll() {
    logx::Write("kill all request");
    if (!process_) return false;
    if (!InstallFieldKill()) return false;
    trial_.fieldPendingSec = kTrialRequestTtl;
    return WriteVal(trial_.fieldMem, 1);
}

bool Trainer::SetAutoTrial(bool on) {
    logx::Write("auto trial %s", on ? "on" : "off");
    if (!process_) return false;
    if (on && !InstallTrial()) return false;
    trial_.autoSkip = on;
    trial_.autoTimer = 0;
    if (!on && trial_.mem) WriteVal(trial_.mem, 0);
    return true;
}

void Trainer::TrialTick(float dt) {
    // The pump runs every frame, menus included; a request left unconsumed (no player) expires.
    if (trial_.fieldPendingSec > 0) {
        trial_.fieldPendingSec -= dt;
        if (trial_.fieldPendingSec <= 0 && trial_.fieldMem) WriteVal(trial_.fieldMem, 0);
    }
    if (!trial_.installed) return;
    if (trial_.autoSkip) {
        // Re-arm twice a second: each pass kills whatever is alive; the next wave dies as soon as it spawns.
        trial_.autoTimer -= dt;
        if (trial_.autoTimer <= 0) {
            trial_.autoTimer = kTrialAutoPeriod;
            WriteVal(trial_.mem, 1);
        }
        return;
    }
    // A single request that the arena never consumed (pressed outside a trial) must not fire on the next one.
    if (trial_.pendingSec > 0) {
        trial_.pendingSec -= dt;
        if (trial_.pendingSec <= 0) WriteVal(trial_.mem, 0);
    }
}

}  // namespace game
