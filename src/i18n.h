#pragma once
// Interface strings in English and Russian. Language defaults to the Windows UI language.

#include <string>

namespace i18n {

enum class Lang { En, Ru };

void SetLang(Lang lang);
Lang GetLang();
Lang SystemLang();

enum class S {
    PageCharacter, PagePosition, PageWorld, PageKeys, PageCombat, PageMovement, PageTeleports,
    CapCustomPoints, CapWarps, WarpNote, TeleportedTo,
    CapTrials, KillWave, KillWaveHint, KillButton, WaveKilled, AutoTrial, AutoTrialHint, AutoTrialOn, AutoTrialOff,
    KillAll, KillAllHint, AllKilled,
    TitleSuffix, WindowTitle, D3DError,
    StatusConnected, StatusNoPlayer, StatusWaiting,
    GameNotRunning, NotInThisVersion, ToggledOn, ToggledOff, NotFoundVersion,
    PointSaved, PointEmpty, Teleported, CopyFailed, ReportCopied,
    Godmode, GodmodeHintHp, GodmodeHint, GodmodeOn, GodmodeOff,
    OneHitKill, OneHitKillHint, OneHitKillOn, OneHitKillOff,
    Damage, DamageMultiplier, DamageHint, DamageNormal, DamageX,
    Money, MoneyAdded, LoadSave,
    PointN, Empty, SaveButton, GoButton,
    CapCombat, CapMovement, CapAbilities, CapNow, AxisY, CapSavedPoints, TeleportNote,
    CapItems, CapWorld, CapKeys, CapOther, CapTrouble,
    Sound, SoundHint, Language, LanguageHint, CopyReport,
    TurnOffAll, AllOff, Unload, PressKey,
    ActSave1, ActTeleport1, ActSave2, ActTeleport2, ActDamageCycle,
    UpdateAvailable, UpdateButton, UpdateDownloading, UpdateFailed, CheckUpdates, CheckUpdatesHint,
    ErrNoAccess, ErrWrite, ErrNoAlloc, ErrDamageMissing, ErrCoords, ErrMoney,
    CrashDumps, CrashDumpsHint, CrashDumpsActive,
    WarpsLocations, WarpsRedDots, WarpsAEnding,
    PageProgress, CapInventory, Level, LevelHint, LevelUp, LevelMax, LevelSet, Materials, MaterialsHint,
    Consumables, ConsumablesHint, Weapons, WeaponsHint, GiveButton, UpgradeButton, ItemsGiven, WeaponsMaxed,
    InventoryFull, ErrProgress, MoneyMax, MoneyMaxed,
    CapSaves, Saves, SavesHint, OpenButton, BackButton, SavesNow, MakeBackup, OpenFolder, CapBackups,
    SlotN, SlotEmpty, SlotLine, Playtime, BackupKindAuto, BackupKindBefore, RestoreButton, DeleteButton,
    SureButton, BackupDone, RestoreDone, DeleteDone, SaveError, NoBackups, SavesNote,
    CheckNow, CheckNowHint, CheckButton, CheckChecking, CheckUpToDate, CheckFailed, CheckAvailable,
    PageSaves, EditButton, EditorBack, EditorWrite, EditorName, EditorExp, AllMaterials, AllConsumables,
    AddItem, AllWeaponsMax, EditorNoWeapons, EditorNote, EditorSaved, EditorFull, WeaponLevelN,
    BackupKindEdit, PageTrials, CapArenaWarps,
    CapPods, GiveAllPods, PodHave, CapChips, ChipsUsed, GiveAllChips, AddChip, ChipsFull, CapCosmetics,
    CosmeticsHint, GiveAll, ChipsGiven, PodsGiven,
    RiskTitle, RiskItem, RiskChipOs, RiskCancel, RiskConfirm, RiskBackup, RiskBackedUp,
    UpdateModalText, UpdateLater, UpdateNow, UpdateTitle,
    Count
};

const char* T(S s);
std::string Format(S s, ...);  // printf-style with the translated format string

// Patch texts by game::PatchId index.
const char* PatchName(int id);
const char* PatchHint(int id);

}  // namespace i18n
