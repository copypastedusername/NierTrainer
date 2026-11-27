#pragma once
// Trainer menu: owns game access + hotkeys, draws the ImGui window each frame.

#include <windows.h>

#include <functional>
#include <string>
#include <vector>

#include "crashwatch.h"
#include "game.h"
#include "live_inventory.h"
#include "saves.h"
#include "hotkeys.h"
#include "update.h"
#include "warps.h"

class App {
public:
    void Init();
    // Hotkeys + game tick; runs even while the window is minimized.
    void Update(float dt);
    // Draws one frame. Returns false when the user asked to unload and quit.
    bool Draw(HWND hwnd);
    bool Shutdown();  // restore every patch; false if some game code could not be restored
    bool QuitRequested() const { return quit_; }
    // Update handoff, driven by the main loop (it owns the single-instance mutex).
    bool UpdateReady() const { return updater_.GetState() == update::State::Ready; }
    bool CommitUpdate(std::string& error) { return updater_.CommitAndRestart(error); }
    void UpdateFailed(const std::string& error);

    // Window chrome hit testing (client coords, physical px).
    bool InTitleDrag(int x, int y) const;

    static constexpr float kWidth = 600, kHeight = 660, kTitleH = 46;

private:
    void DrawTitleBar(HWND hwnd);
    void DrawStatus();
    void DrawUpdateBanner();
    void DrawCombatPage();
    void DrawMovementPage();
    void DrawTeleportPage();
    void DrawWorldPage();
    void DrawProgressPage();
    void DrawTrialsPage();
    void DrawSavesPage();
    void DrawSlotEditor();
    void InventoryEditor(inv::View& v);
    void RefreshSaves();
    void CheckNowRow();
    void LevelRow();
    bool ActionRow(const char* id, const char* title, const char* hint, const char* button, bool enabled);
    void DrawKeysPage();
    void DrawFooter();

    // Rows
    void PatchRow(game::PatchId id, hotkeys::Action action, bool first);
    void GodmodeRow();
    void FundsRow();
    void DamageRow();
    void KillRow();
    void TrialRows();
    void DoKillWave();
    void DoKillAll();
    void KillAllRow();
    void ToggleAutoTrial();
    void ToggleKill();
    void SetDamage(int index);
    void ToggleGodmode();
    void SlotRow(int slot, bool first);
    void WarpRow(const warps::Warp& w, bool first);
    void KeyRow(const char* title, hotkeys::Action action, bool first);
    bool BoolRow(const char* id, const char* title, const char* hint, bool on, bool first);

    void Notify(const std::string& text, bool positive);
    void Feedback(bool on);
    void TogglePatch(game::PatchId id);
    void CopyReport();
    void LanguageRow();
    void ApplyWindowTitle();
    void LoadSettings();
    void SaveSettings() const;

    game::Trainer trainer_;
    LiveInventory live_{trainer_};  // the running game's items and weapons
    hotkeys::Manager keys_;
    int page_ = 0;
    int route_ = 0;  // built-in warps: 0 = RedDots, 1 = A Ending
    bool sound_ = true;
    HWND hwnd_ = nullptr;
    bool quit_ = false;
    bool checkUpdates_ = true;
    bool manualCheck_ = false;           // a manual check is running: report its result
    std::vector<saves::Slot> saveSlots_;
    std::vector<saves::Backup> backups_;
    double savesRefreshAt_ = 0;
    saves::SlotFile edit_;              // slot open in the save editor
    char nameBuf_[80] = {};
    int addItem_ = 0;
    int addChip_ = 0;                   // index in chips::kTypes
    std::string riskText_;              // a risky action waits for confirmation in a full-window warning
    std::function<void()> riskAction_;
    bool riskBackedUp_ = false;
    void AskRisky(std::string text, std::function<void()> action);
    void DrawRiskModal();
    void DrawUpdateModal();
    bool updateModalShown_ = false;  // the full-window update notice appears once per start                   // index in items::kItems
    std::string pendingDelete_;          // backup folder awaiting a second click
    double pendingDeleteUntil_ = 0;
    bool crashDumps_ = false;
    crash::Watch crashWatch_;
    bool installTried_ = false;
    update::Updater updater_;
    std::string toast_;
    bool toastPositive_ = true;
    float toastTime_ = 0;
    float titleButtonsX_ = 0;  // physical px where the min/close buttons begin
};
