#include "i18n.h"

#include <windows.h>

#include <cstdarg>
#include <cstdio>

#include "game.h"

namespace i18n {
namespace {

Lang g_lang = Lang::En;

struct Pair { const char* en; const char* ru; };

struct Entry { S key; const char* en; const char* ru; };

constexpr Entry kStrings[] = {
    {S::PageCharacter, "Character", "Персонаж"},
    {S::PagePosition, "Position", "Позиция"},
    {S::PageWorld, "World", "Мир"},
    {S::PageKeys, "Settings", "Настройки"},
    {S::PageCombat, "Combat", "Бой"},
    {S::PageMovement, "Movement", "Движение"},
    {S::PageTeleports, "Teleports", "Телепорты"},
    {S::CapCustomPoints, "Your points", "Свои точки"},
    {S::CapWarps, "Ready-made points", "Готовые точки"},
    {S::WarpNote, "Speedrun points are spots for tricks, some of them at the edge of the map or beyond it. Each belongs to its own area; used from elsewhere it can drop you out of the level.",
     "Спидран-точки — места для трюков, некоторые на краю карты или за ней. У каждой своя зона: из другой может выкинуть за карту."},
    {S::TeleportedTo, "Teleported: %s", "Телепорт: %s"},
    {S::CapTrials, "Arenas", "Арены"},
    {S::KillWave, "Kill the wave", "Добить волну"},
    {S::KillWaveHint, "Instantly kills every enemy in the trial", "Моментально убивает всех врагов на испытании"},
    {S::KillButton, "Use", "Использовать"},
    {S::WaveKilled, "Killing the wave…", "Добиваю волну…"},
    {S::AutoTrial, "Auto-skip trial", "Автоскип испытания"},
    {S::AutoTrialHint, "Every wave dies as soon as it spawns", "Каждая волна умирает сразу после появления"},
    {S::AutoTrialOn, "Auto-skip — on", "Автоскип — вкл"},
    {S::AutoTrialOff, "Auto-skip — off", "Автоскип — выкл"},
    {S::KillAll, "Kill everything around", "Убить всех вокруг"},
    {S::KillAllHint, "Every enemy and animal nearby dies at once", "Все враги и животные рядом умирают разом"},
    {S::AllKilled, "Killing everything around…", "Убиваю всех вокруг…"},
    {S::TitleSuffix, "trainer", "трейнер"},
    {S::WindowTitle, "NieR:Automata — trainer", "NieR:Automata — трейнер"},
    {S::D3DError, "Could not create a Direct3D 11 device.", "Не удалось создать устройство Direct3D 11."},
    {S::StatusConnected, "Connected · PID %lu · %d active", "Подключено · PID %lu · включено %d"},
    {S::StatusNoPlayer, "Connected · player not found — load a save", "Подключено · нет персонажа — загрузи сейв"},
    {S::StatusWaiting, "Waiting for NieRAutomata.exe", "Жду запуска NieRAutomata.exe"},
    {S::GameNotRunning, "Game is not running", "Игра не запущена"},
    {S::NotInThisVersion, "%s: not available in this game version", "%s: нет в этой версии"},
    {S::ToggledOn, "%s — on", "%s — вкл"},
    {S::ToggledOff, "%s — off", "%s — выкл"},
    {S::NotFoundVersion, "Not found in this game version", "Недоступно в этой версии"},
    {S::PointSaved, "Point %d saved", "Точка %d сохранена"},
    {S::PointEmpty, "Point %d is empty", "Точка %d пуста"},
    {S::Teleported, "Teleported to point %d", "Телепорт в точку %d"},
    {S::CopyFailed, "Could not copy", "Не удалось скопировать"},
    {S::ReportCopied, "Report copied — paste it into your issue", "Отчёт скопирован — вставь в баг-репорт"},
    {S::Godmode, "Godmode", "Бессмертие"},
    {S::GodmodeHintHp, "HP %d / %d · damage is blocked", "HP %d / %d · урон не проходит"},
    {S::GodmodeHint, "The game never lowers your HP", "HP не падает"},
    {S::GodmodeOn, "Godmode — on", "Бессмертие — вкл"},
    {S::GodmodeOff, "Godmode — off", "Бессмертие — выкл"},
    {S::OneHitKill, "One-hit kill", "Ваншот"},
    {S::OneHitKillHint, "Any hit finishes the enemy", "Любое попадание убивает врага"},
    {S::OneHitKillOn, "One-hit kill — on", "Ваншот — вкл"},
    {S::OneHitKillOff, "One-hit kill — off", "Ваншот — выкл"},
    {S::Damage, "Damage", "Урон"},
    {S::DamageMultiplier, "Damage multiplier", "Множитель урона"},
    {S::DamageHint, "Enemies only · %s — next", "Только по врагам · %s — смена"},
    {S::DamageNormal, "Damage — normal", "Урон — обычный"},
    {S::DamageX, "Damage ×%d", "Урон ×%d"},
    {S::Money, "Money", "Деньги"},
    {S::MoneyAdded, "Money +%s", "Деньги +%s"},
    {S::LoadSave, "Load a save", "Загрузи сейв"},
    {S::PointN, "Point %d", "Точка %d"},
    {S::Empty, "Empty", "Пусто"},
    {S::SaveButton, "Save", "Сохранить"},
    {S::GoButton, "Teleport", "Телепорт"},
    {S::CapCombat, "Combat", "Бой"},
    {S::CapMovement, "Movement", "Движение"},
    {S::CapAbilities, "Abilities", "Способности"},
    {S::CapNow, "Now", "Координаты"},
    {S::AxisY, "Y · height", "Y · высота"},
    {S::CapSavedPoints, "Saved points", "Сохранённые точки"},
    {S::TeleportNote, "A teleport happens while the game is running: from a menu or the trainer window, as soon as you are back in the game. Points last until the trainer is closed.",
     "Телепорт срабатывает, когда игра идёт: из меню или окна трейнера — как только вернёшься в игру. Точки хранятся до закрытия трейнера."},
    {S::CapItems, "Items and upgrades", "Предметы и прокачка"},
    {S::CapWorld, "World and story", "Мир и сюжет"},
    {S::CapKeys, "Click a key to rebind · Esc — cancel · Backspace — clear",
     "Клик по клавише для смены · Esc — отмена · Backspace — отвязать"},
    {S::CapOther, "Other · Insert — show or hide over the game", "Прочее · Insert — показать/скрыть оверлей"},
    {S::CapTrouble, "If something doesn't work", "Если что-то не работает"},
    {S::Sound, "Sound on toggle", "Звук при переключении"},
    {S::SoundHint, "High — on, low — off", "Высокий тон — вкл, низкий — выкл"},
    {S::Language, "Language", "Язык"},
    {S::LanguageHint, "Interface language", "Язык интерфейса"},
    {S::CopyReport, "Copy report", "Скопировать отчёт"},
    {S::TurnOffAll, "Turn everything off", "Выключить всё"},
    {S::AllOff, "All patches off", "Все патчи выключены"},
    {S::Unload, "Unload and exit", "Выгрузить и выйти"},
    {S::PressKey, "Press a key…", "Нажми клавишу…"},
    {S::ActSave1, "Save point 1", "Сохранить точку 1"},
    {S::ActTeleport1, "Teleport to point 1", "Телепорт в точку 1"},
    {S::ActSave2, "Save point 2", "Сохранить точку 2"},
    {S::ActTeleport2, "Teleport to point 2", "Телепорт в точку 2"},
    {S::ActDamageCycle, "Damage: next multiplier", "Сменить множитель урона"},
    {S::UpdateAvailable, "Update %s is available", "Доступно обновление %s"},
    {S::UpdateButton, "Update", "Обновить"},
    {S::UpdateDownloading, "Downloading update…", "Загрузка обновления…"},
    {S::UpdateFailed, "Update failed: %s", "Не удалось обновить: %s"},
    {S::CheckUpdates, "Check for updates on start", "Проверка обновлений при запуске"},
    {S::CheckUpdatesHint, "Version %s · GitHub releases", "Версия %s · релизы на GitHub"},
    {S::ErrNoAccess, "No access to the game process", "Нет доступа к процессу игры"},
    {S::ErrWrite, "Could not write: %s", "Не удалось записать: %s"},
    {S::ErrNoAlloc, "Could not allocate memory in the game", "Не удалось выделить память в игре"},
    {S::ErrDamageMissing, "Damage: code not found in this version", "Урон: код не найден в этой версии"},
    {S::ErrCoords, "Coordinates unavailable — load a save", "Координаты недоступны — загрузи сейв"},
    {S::ErrMoney, "Money unavailable — load a save", "Деньги недоступны — загрузи сейв"},
    {S::CrashDumps, "Crash dumps", "Дампы крашей"},
    {S::CrashDumpsHint, "If the game crashes, a dump and NierTrainer.log are saved to %APPDATA%\\NierTrainer",
     "При краше игры дамп и NierTrainer.log сохранятся в %APPDATA%\\NierTrainer"},
    {S::CrashDumpsActive, "Watching the game · dumps: %d", "Слежу за игрой · дампов: %d"},
    {S::WarpsLocations, "Locations", "Локации"},
    {S::WarpsRedDots, "Speedrun · RedDots", "Спидран · RedDots"},
    {S::WarpsAEnding, "Speedrun · A ending", "Спидран · концовка A"},
    {S::PageProgress, "Upgrades", "Прокачка"},
    {S::CapInventory, "Inventory", "Инвентарь"},
    {S::Level, "Level", "Уровень"},
    {S::LevelHint, "%d · EXP %s", "%d · опыт %s"},
    {S::LevelUp, "+1", "+1"},
    {S::LevelMax, "Max", "Макс."},
    {S::LevelSet, "Level %d", "Уровень %d"},
    {S::Materials, "Materials", "Материалы"},
    {S::MaterialsHint, "Every upgrade material ×99", "Все материалы для улучшений ×99"},
    {S::Consumables, "Recovery and buffs", "Лечилки и баффы"},
    {S::ConsumablesHint, "Every recovery item and buff ×99", "Все лечилки и баффы ×99"},
    {S::Weapons, "Weapons", "Оружие"},
    {S::WeaponsHint, "Every weapon you have → level 4", "Всё полученное оружие → уровень 4"},
    {S::GiveButton, "Give", "Выдать"},
    {S::UpgradeButton, "Max out", "Прокачать"},
    {S::ItemsGiven, "Items given: %d", "Выдано предметов: %d"},
    {S::WeaponsMaxed, "Weapons raised to level 4: %d", "Оружия на 4-м уровне: %d"},
    {S::InventoryFull, "Inventory is full", "Инвентарь заполнен"},
    {S::ErrProgress, "Load a save first", "Сначала загрузи сейв"},
    {S::MoneyMax, "Max", "Макс."},
    {S::MoneyMaxed, "Money: 9 999 999", "Деньги: 9 999 999"},
    {S::CapSaves, "Saves", "Сейвы"},
    {S::Saves, "Game saves", "Сейвы игры"},
    {S::SavesHint, "Backups and restore", "Бэкапы и восстановление"},
    {S::OpenButton, "Open", "Открыть"},
    {S::BackButton, "← Back", "← Назад"},
    {S::SavesNow, "Saves now", "Сейвы сейчас"},
    {S::MakeBackup, "Back up now", "Сделать бэкап"},
    {S::OpenFolder, "Open folder", "Открыть папку"},
    {S::CapBackups, "Backups", "Бэкапы"},
    {S::SlotN, "Slot %d", "Слот %d"},
    {S::SlotEmpty, "Empty", "Пусто"},
    {S::SlotLine, "%s · %s · %s G · %s", "%s · %s · %s G · %s"},
    {S::Playtime, "%d h %02d min", "%d ч %02d мин"},
    {S::BackupKindAuto, "auto", "авто"},
    {S::BackupKindBefore, "before a restore", "перед восстановлением"},
    {S::RestoreButton, "Restore", "Вернуть"},
    {S::DeleteButton, "Delete", "Удалить"},
    {S::SureButton, "Sure?", "Точно?"},
    {S::BackupDone, "Backup made", "Бэкап сделан"},
    {S::RestoreDone, "Restored. Load the save in the game", "Восстановлено. Загрузи сейв в игре"},
    {S::DeleteDone, "Backup deleted", "Бэкап удалён"},
    {S::SaveError, "Saves: %s", "Сейвы: %s"},
    {S::NoBackups, "No backups yet", "Бэкапов пока нет"},
    {S::SavesNote, "The game only writes a save when you save at an access point or in the menu. A restore puts the files back; then load the save in the game (if it still shows the old one, restart the game). The current saves are backed up before every restore. A backup is also made when the trainer starts if the saves changed (the last 20 are kept).",
     "Игра пишет сейв, только когда сохраняешься на точке доступа или в меню. Восстановление возвращает файлы; потом загрузи сейв в игре (если покажет старый — перезапусти игру). Перед каждым восстановлением текущие сейвы сохраняются в бэкап. При запуске трейнера бэкап делается сам, если сейвы изменились (хранятся последние 20)."},
    {S::CheckNow, "Check for updates now", "Проверить обновления"},
    {S::CheckNowHint, "Compares this exe with the latest release", "Сравнивает этот exe с последним релизом"},
    {S::CheckButton, "Check", "Проверить"},
    {S::CheckChecking, "Checking…", "Проверяю…"},
    {S::CheckUpToDate, "This is the latest version", "Установлена последняя версия"},
    {S::CheckFailed, "Check failed: %s", "Не удалось проверить: %s"},
    {S::CheckAvailable, "Update %s is available", "Доступно обновление %s"},
    {S::PageSaves, "Saves", "Сейвы"},
    {S::EditButton, "Edit", "Изменить"},
    {S::EditorBack, "← Saves", "← К сейвам"},
    {S::EditorWrite, "Write to slot %d", "Записать в слот %d"},
    {S::EditorName, "Name", "Имя"},
    {S::EditorExp, "EXP %d", "опыт %d"},
    {S::AllMaterials, "All materials ×99", "Все материалы ×99"},
    {S::AllConsumables, "Recovery and buffs ×99", "Лечилки и баффы ×99"},
    {S::AddItem, "Add ×99", "Добавить ×99"},
    {S::AllWeaponsMax, "All to level 4", "Все на 4"},
    {S::EditorNoWeapons, "No weapons in this save", "В этом сейве нет оружия"},
    {S::EditorNote, "The running game keeps its own copy of the save. After writing, load this slot from the menu (System → Load) and do not save the current game over it. The saves are backed up before every write.",
     "Запущенная игра держит свою копию сейва. После записи загрузи этот слот из меню (Система → Загрузить) и не сохраняй текущую игру поверх. Перед каждой записью сейвы сохраняются в бэкап."},
    {S::EditorSaved, "Slot %d written. Load it in the game", "Слот %d записан. Загрузи его в игре"},
    {S::EditorFull, "Inventory is full", "Инвентарь заполнен"},
    {S::WeaponLevelN, "Lv %d", "Ур. %d"},
    {S::BackupKindEdit, "before an edit", "перед правкой"},
    {S::PageTrials, "Trials", "Испытания"},
    {S::CapArenaWarps, "Teleport to an arena", "Телепорт к арене"},
    {S::CapPods, "Pod programs", "Программы пода"},
    {S::GiveAllPods, "Give all programs", "Выдать все программы"},
    {S::PodHave, "Have it", "Есть"},
    {S::CapChips, "Plug-in chips", "Плагин-чипы"},
    {S::ChipsUsed, "Chips: %d of 300 slots", "Чипов: %d из 300 ячеек"},
    {S::GiveAllChips, "Every chip +8", "Все чипы +8"},
    {S::AddChip, "Add +8", "Добавить +8"},
    {S::ChipsFull, "No free chip slots", "Нет свободных ячеек для чипов"},
    {S::CapCosmetics, "Outfits and accessories", "Одежда и аксессуары"},
    {S::CosmeticsHint, "Outfits, hair colours, masks, valves, Pod skins, Emil bullets", "Костюмы, цвета волос, маски, вентили, скины пода, патроны Эмиля"},
    {S::GiveAll, "Give all", "Выдать всё"},
    {S::ChipsGiven, "Chips added: %d", "Добавлено чипов: %d"},
    {S::PodsGiven, "Pod programs given: %d", "Выдано программ: %d"},
    {S::RiskTitle, "This can break your game", "Это может сломать игру"},
    {S::RiskItem, "«%s» is a story or key item. Giving it outside the story can break the quest line, game scripts and this save: quests may not start or finish, events may play out of order. Back up the saves first with the button below.",
     "«%s» — сюжетный или ключевой предмет. Если выдать его вне сюжета, может сломаться линия квестов, скрипты игры и этот сейв: квесты не начнутся или не завершатся, события пойдут не по порядку. Сначала сделай бэкап сейвов кнопкой ниже."},
    {S::RiskChipOs, "A second OS chip is not something the game ever makes. It can break the chip menu, the game scripts and this save. Back up the saves first with the button below.",
     "Второго чипа OS в игре не бывает. Он может сломать меню чипов, скрипты игры и этот сейв. Сначала сделай бэкап сейвов кнопкой ниже."},
    {S::RiskCancel, "Cancel", "Отмена"},
    {S::RiskConfirm, "Give anyway", "Всё равно выдать"},
    {S::RiskBackup, "Back up the saves", "Сделать бэкап сейвов"},
    {S::RiskBackedUp, "Backup made", "Бэкап сделан"},
    {S::UpdateModalText, "Download and install it now?", "Скачать и установить сейчас?"},
    {S::UpdateLater, "Later", "Позже"},
    {S::UpdateNow, "Download", "Скачать"},
    {S::UpdateTitle, "An update is available", "Доступно обновление"},
};
static_assert(sizeof(kStrings) / sizeof(kStrings[0]) == static_cast<size_t>(S::Count), "string table out of sync");

// Entry i must be the text of key i: a string added at the wrong place does not compile.
constexpr bool InOrder() {
    for (size_t i = 0; i < sizeof(kStrings) / sizeof(kStrings[0]); ++i)
        if (static_cast<size_t>(kStrings[i].key) != i) return false;
    return true;
}
static_assert(InOrder(), "string table order differs from enum S");

struct PatchText { Pair name, hint; };

// Order of game::PatchId.
constexpr PatchText kPatches[] = {
    {{"Infinite double jump", "Бесконечные прыжки"},
     {"Jump in the air as often as you like", "Прыгай в воздухе сколько угодно"}},
    {{"Infinite air dash", "Бесконечные рывки в воздухе"}, {"No limit on dashes in the air", "Рывки в воздухе без лимита"}},
    {{"No pod cooldown", "Под без КД"}, {"Pod programs are always ready", "Программы пода всегда готовы"}},
    {{"System menu anywhere", "Системное меню везде"},
     {"Open the system menu everywhere", "Системное меню открывается везде"}},
    {{"Fast drown recovery", "Быстрый подъём в воде"},
     {"Get up in place instead of drowning", "Не тонешь — встаёшь на месте"}},
    {{"No Pascal AI", "Без ИИ Паскаля"},
     {"Turns off part of Pascal's behaviour", "Частично отключает ИИ Паскаля"}},
    {{"Save anywhere", "Сохранение где угодно"},
     {"Save outside access points", "Сохраняться можно вне точек доступа"}},
    {{"Infinite consumables", "Бесконечные расходники"},
     {"Recovery and support items aren't used up", "Лечилки и предметы поддержки не тратятся"}},
    {{"Endless buffs", "Вечные баффы"}, {"Item effects never expire", "Эффекты предметов не спадают"}},
    {{"Godmode", "Бессмертие"}, {"", ""}},
    {{"No collision", "Без коллизии"},
     {"Walk through objects", "Ходи сквозь объекты"}},
    {{"Keep slow walk", "Сохранять медленный шаг"},
     {"After talking to NPCs (Eat Ass elevator practice)", "После диалога с NPC (отработка лифта Eat Ass)"}},
};
static_assert(sizeof(kPatches) / sizeof(kPatches[0]) == static_cast<size_t>(game::kPatchCount),
              "patch text table out of sync");

const char* Pick(const Pair& p) { return g_lang == Lang::Ru ? p.ru : p.en; }

}  // namespace

void SetLang(Lang lang) { g_lang = lang; }
Lang GetLang() { return g_lang; }

Lang SystemLang() { return PRIMARYLANGID(GetUserDefaultUILanguage()) == LANG_RUSSIAN ? Lang::Ru : Lang::En; }

const char* T(S s) {
    const Entry& e = kStrings[static_cast<int>(s)];
    return g_lang == Lang::Ru ? e.ru : e.en;
}

std::string Format(S s, ...) {
    char buf[512];
    va_list args;
    va_start(args, s);
    std::vsnprintf(buf, sizeof(buf), T(s), args);
    va_end(args);
    return buf;
}

const char* PatchName(int id) { return Pick(kPatches[id].name); }
const char* PatchHint(int id) { return Pick(kPatches[id].hint); }

}  // namespace i18n
