#pragma once
// Game save backups: Documents\My Games\NieR_Automata\{SlotData_0..2, GameData, SystemData}.dat are copied to
// %APPDATA%\NierTrainer\save_backups\<date time>[ kind]\, and can be put back.

#include <cstdint>
#include <filesystem>
#include <string>
#include <vector>

#include "inventory.h"

namespace saves {

struct Slot {
    int index = 0;           // 0..2 (shown as 1..3)
    bool exists = false;
    std::string name;        // player name in the save
    uint32_t playSeconds = 0;
    int money = 0;
    std::string savedAt;     // "28.11 19:34" (file time)
};

enum class Kind { Manual, Auto, BeforeRestore, BeforeEdit };

struct Backup {
    std::filesystem::path dir;
    std::string when;        // "28.11.2026 20:41:05"
    Kind kind = Kind::Manual;
    std::vector<Slot> slots;
};

std::filesystem::path SaveDir();
std::filesystem::path BackupRoot();
std::vector<Slot> CurrentSlots();
std::vector<Backup> ListBackups();  // newest first
bool MakeBackup(Kind kind, std::string& error);
bool Restore(const Backup& b, std::string& error);  // backs up the current saves first
bool Remove(const Backup& b, std::string& error);
void AutoBackupIfChanged();  // on start: a backup when the saves are newer than the newest backup

// One SlotData_N.dat in memory, edited in place (layout of this build, same as F-SERVO's save editor):
// name UTF-16 @0x34, money @0x3056C, items @0x30570 (256 active + 256 dropped-body slots of {id, 0x70000 | -1,
// count}), weapons after them (80 x {id, level, new, new story, kills}), EXP @0x3871C (the level comes from it).
class SlotFile : public inv::View {
public:
    bool Load(int index, std::string& error);
    bool Save(std::string& error);  // backs the saves up first
    bool Loaded() const { return !d_.empty(); }
    int Index() const { return index_; }

    std::string Name() const;
    void SetName(const std::string& utf8);
    int Money() const { return Raw(kMoney); }
    void SetMoney(int v) { SetRaw(kMoney, v); }
    int Exp() const { return Raw(kExp); }
    int Level() const;  // from EXP
    void SetLevel(int level);

    // inv::View storage: offsets from the first item slot (file byte 0x30570)
    int I32(size_t at) const override { return Raw(kItems + at); }
    void Put(size_t at, const void* p, size_t n) override;


private:
    static constexpr size_t kName = 0x34, kNameChars = 35, kMoney = 0x3056C, kItems = 0x30570,
                            kExp = 0x3871C, kMinSize = 0x39700;
    int Raw(size_t at) const;
    void SetRaw(size_t at, int v);
    int index_ = -1;
    std::vector<uint8_t> d_;
};

}  // namespace saves
