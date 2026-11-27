#pragma once
// Process access and memory patches for NieR:Automata.
// Sources: NAPT 1.2 (aloyark, Jasper), NieRHook (Asiern, MIT), NieR_Automata.CT (pooperShooter).
// Their offsets are for the 2021 build. The Nov 2026 Steam build (new languages) shifted code and
// data, so every location is found by signature or relocated from signature "anchors" and verified.

#include <windows.h>

#include <cstdint>
#include <functional>
#include <string>
#include <vector>

namespace game {

struct Asm;

enum class PatchId {
    DoubleJump, AirDash, PodCooldown, MenuAnywhere, FastDrownWarp, PascalAI,
    SaveAnywhere, InfConsumables, InfBuffs, Godmode, NoCollision, KeepSlowWalk, Count
};
constexpr int kPatchCount = static_cast<int>(PatchId::Count);

enum class PatchState { Unresolved, Off, On, Missing };

struct PatchPart {
    const char* sig;            // unique signature (may contain ??), nullptr = relocate oldOff only
    int skip;                   // patch starts at sig match + skip
    uintptr_t oldOff;           // offset in the 2021 build (for relocation and reports)
    std::vector<int> orig;      // expected original bytes, -1 = any (captured at resolve)
    std::vector<uint8_t> patched;
    uintptr_t addr = 0;
    std::vector<uint8_t> saved; // actual original bytes, restored on disable
    bool firstMatch = false;    // accept the first hit (old CE-table signatures proven in game)
    bool optional = false;      // may be absent on some builds without failing the patch
};

struct Patch {
    const char* name;
    const char* hint;
    std::vector<PatchPart> parts;
    PatchState state = PatchState::Unresolved;
};

struct Vec3 { float x, y, z; };

struct SavedPos {
    bool valid = false;
    Vec3 pos{};
};

// "41 BD ?? 00" -> bytes, -1 for wildcards
std::vector<int> Pattern(const char* s);

class Trainer {
public:
    Trainer();
    ~Trainer();
    Trainer(const Trainer&) = delete;
    Trainer& operator=(const Trainer&) = delete;

    // Called every frame: (re)attaches to the game, resolves patches, runs timed work.
    void Tick(float dt);

    bool Attached() const { return process_ != nullptr; }
    DWORD Pid() const { return pid_; }
    const std::string& LastError() const { return lastError_; }

    Patch& Get(PatchId id) { return patches_[static_cast<int>(id)]; }
    bool Toggle(PatchId id);
    bool Set(PatchId id, bool on);
    // Put every resolved site back to its original bytes and verify it; false if any site differs.
    bool RestoreAll();

    // player.cpp
    bool PlayerFound() const { return entityPtrOff_ != 0; }
    bool ReadPos(Vec3& out) const;
    bool SavePos(int slot);
    bool Teleport(int slot);
    bool TeleportTo(const Vec3& pos);
    const SavedPos& Slot(int slot) const { return slots_[slot]; }
    // Returns false if the code patch could not be applied (the HP refill alone is then active).
    bool SetGodmode(bool on);
    bool Godmode() const { return godmode_; }
    bool ReadHp(int& hp, int& maxHp) const;
    bool ReadHpAt(uintptr_t e, int& hp, int& maxHp) const;
    bool ReadFunds(int& funds) const;
    bool AddFunds(int amount);

    // damage.cpp — enemy damage multiplier
    static constexpr int kDamageSteps[] = {1, 2, 3, 4, 5, 10};
    bool DamageAvailable() const { return damage_.available; }
    int DamageMultiplier() const { return damage_.multiplier; }
    bool SetDamageMultiplier(int m);
    // One-hit kill: the hook subtracts a huge value instead of the hit (pooperShooter "Insta Kill").
    bool OneHitKill() const { return damage_.kill; }
    bool SetOneHitKill(bool on);

    // trial.cpp — arena trial skip (kills live enemies through the game's own death path)
    bool TrialAvailable() const { return trial_.resolved; }
    bool KillWave();             // one pass over the current wave
    bool SetAutoTrial(bool on);  // every wave dies as it spawns
    bool AutoTrial() const { return trial_.autoSkip; }
    // Kill every enemy and animal currently loaded, outside the arenas too (the player is skipped).
    bool KillAllAvailable() const { return trial_.resolved && trial_.pumpSite && playerHandleOff_; }
    bool KillAll();

    // progress.cpp — level, inventory, weapons
    bool ProgressAvailable() const { return expOff_ != 0; }
    bool ReadLevel(int& level, int& exp) const;
    int MaxLevel() const;
    bool SetLevel(int level);
    // The inventory + weapons block (inv::kBlockSize bytes, see inventory.h) of the running game.
    bool ReadInventoryBlock(std::vector<uint8_t>& out) const;
    bool WriteInventoryBytes(size_t offset, const void* data, size_t n);
    bool SetFundsMax();

    // report.cpp — plain-text diagnostics for the clipboard
    std::string Report(bool live = true) const;  // live: current HP / position too
    // name, start, size of every code cave this trainer put into the game (for crash reports)
    std::vector<std::pair<std::string, std::pair<uintptr_t, size_t>>> Caves() const;

private:
    struct Anchor { uintptr_t oldOff, newOff; };

    bool Attach();
    void Detach();
    void ResolveAll();
    bool ResolveSigPart(PatchPart& part);
    bool ResolveRelocPart(PatchPart& part, const std::vector<Anchor>& local);
    bool AcceptAt(PatchPart& part, uintptr_t addr);
    void ResolveDataAnchors();
    std::vector<uintptr_t> ScanModule(const std::vector<int>& pattern, size_t maxHits) const;
    uintptr_t ScanUnique(const char* sig) const;
    bool Write(uintptr_t addr, const std::vector<uint8_t>& bytes);
    bool Matches(uintptr_t addr, const std::vector<int>& pattern) const;
    bool MatchesBytes(uintptr_t addr, const std::vector<uint8_t>& bytes) const;

    // player.cpp
    void ResolvePlayer();
    bool Entity(uintptr_t& out) const;
    bool ValidPlayer(uintptr_t e) const;
    void GodmodeTick();
    void TeleportTick(float dt);
    enum class TeleportPhase { Idle, Waiting, Checking };
    struct TeleportState {
        TeleportPhase phase = TeleportPhase::Idle;
        Vec3 target{};
        uintptr_t entity = 0;
        float waitSec = 0, checkSec = 0;
        bool drifted = false;
    };
    bool PlayerUpdated(uintptr_t e);
    void ApplyTeleport(uintptr_t e);
    TeleportState tp_;
    uintptr_t playerHandleOff_ = 0, slotBoundOff_ = 0, slotTableOff_ = 0, cameraTargetOff_ = 0;

    template <typename T>
    bool Read(uintptr_t a, T& v) const {
        SIZE_T n = 0;
        return process_ && ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(a), &v, sizeof(T), &n) &&
               n == sizeof(T);
    }
    template <typename T>
    bool WriteVal(uintptr_t a, const T& v) {
        SIZE_T n = 0;
        return process_ && WriteProcessMemory(process_, reinterpret_cast<LPVOID>(a), &v, sizeof(T), &n) &&
               n == sizeof(T);
    }

    // damage.cpp
    struct DamageHook {
        uintptr_t site = 0;  // instruction that subtracts damage from enemy HP
        uintptr_t cave = 0;  // our code inside the cave
        bool installed = false;  // the jump at `site` is live
    };
    struct DamageState {
        bool resolved = false, available = false, installed = false, kill = false;
        int multiplier = 1;
        uintptr_t mem = 0;  // 4 KB cave in the game: [0] = mode (-1 kill, else multiplier), then hook code
        DamageHook robots, animals;
    };
    void ResolveDamage();
    struct TrialState {
        bool resolved = false, installed = false, autoSkip = false;
        uintptr_t hookSite = 0, mem = 0;
        uintptr_t resolveFn = 0, castFn = 0, isActionFn = 0, boundGlobal = 0, tableGlobal = 0;
        float pendingSec = 0, autoTimer = 0;
        uintptr_t pumpSite = 0, fieldMem = 0;  // kill everything: hook at the engine's per-frame OS update
        uintptr_t animalCastFn = 0;            // engine cast to BaAnimal (boars, moose); 0 = animals are skipped
        bool fieldInstalled = false;
        float fieldPendingSec = 0;
    };
    void ResolveTrial();
    void ResolveProgress();
    uintptr_t expOff_ = 0;  // global EXP (from the game's set-level function)
    bool InstallTrial();
    bool InstallFieldKill();
    bool ClearLeftHook(uintptr_t site, const std::vector<uint8_t>& orig, uintptr_t& mem);
    void EmitKillPass(Asm& a, const std::function<void()>& skipPlayer, uintptr_t animalCast) const;
    void UninstallTrial();
    void TrialTick(float dt);
    static constexpr float kTrialRequestTtl = 1.0f;
    static constexpr float kTrialAutoPeriod = 0.5f;
    bool InstallDamage();
    bool ApplyDamageState();
    int ModeWord() const;
    void UninstallDamage();
    uintptr_t AllocNear(uintptr_t target, size_t size);

    HANDLE process_ = nullptr;
    DWORD pid_ = 0;
    uintptr_t base_ = 0;
    size_t size_ = 0;
    DWORD peTimestamp_ = 0;
    std::wstring exeName_;
    float attachRetry_ = 0;
    float resolveTimer_ = 0;
    int resolveTries_ = 0;
    std::string lastError_;
    std::string lastReport_;  // last resolve report written to the log
    Patch patches_[kPatchCount];
    std::vector<Anchor> anchors_;  // code: 2021 offset -> current offset

    // data
    uintptr_t fundsPtrOff_ = 0;    // global holding a pointer to money
    std::vector<intptr_t> dataDeltas_;
    uintptr_t entityPtrOff_ = 0;   // global holding the controlled player handle
    float playerRetry_ = 0;

    // player state
    bool godmode_ = false;
    SavedPos slots_[2];
    float teleportRestore_ = -1;   // seconds until the temporary no-collision is turned off

    DamageState damage_;
    TrialState trial_;
};

}  // namespace game
