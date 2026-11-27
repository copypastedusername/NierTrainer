#include "saves.h"

#include <windows.h>
#include <shlobj.h>

#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <fstream>

#include "log.h"
#include "storage.h"

namespace fs = std::filesystem;

namespace saves {
namespace {

constexpr const char* kFiles[] = {"SlotData_0.dat", "SlotData_1.dat", "SlotData_2.dat", "GameData.dat", "SystemData.dat"};
constexpr size_t kSlotSize = 235980;  // SlotData_N.dat of this build
constexpr size_t kNameAt = 0x34, kNameChars = 35, kPlaytimeAt = 0x24, kMoneyAt = 197996;
constexpr size_t kMaxAuto = 20;

std::string Narrow(const std::wstring& w) {
    if (w.empty()) return {};
    int n = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
    std::string s(n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), s.data(), n, nullptr, nullptr);
    return s;
}

std::string FileTimeText(const fs::path& p, bool withYear) {
    WIN32_FILE_ATTRIBUTE_DATA a{};
    if (!GetFileAttributesExW(p.c_str(), GetFileExInfoStandard, &a)) return {};
    FILETIME local;
    SYSTEMTIME t;
    FileTimeToLocalFileTime(&a.ftLastWriteTime, &local);
    FileTimeToSystemTime(&local, &t);
    char b[32];
    if (withYear) std::snprintf(b, sizeof(b), "%02u.%02u.%04u %02u:%02u", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute);
    else std::snprintf(b, sizeof(b), "%02u.%02u %02u:%02u", t.wDay, t.wMonth, t.wHour, t.wMinute);
    return b;
}

Slot ReadSlot(const fs::path& dir, int index) {
    Slot s;
    s.index = index;
    const fs::path p = dir / kFiles[index];
    std::ifstream f(p, std::ios::binary);
    if (!f) return s;
    std::vector<char> d((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
    if (d.size() < kMoneyAt + 4) return s;
    s.exists = true;
    std::memcpy(&s.playSeconds, d.data() + kPlaytimeAt, 4);
    std::memcpy(&s.money, d.data() + kMoneyAt, 4);
    std::wstring name;
    for (size_t i = 0; i < kNameChars; ++i) {
        wchar_t c;
        std::memcpy(&c, d.data() + kNameAt + i * 2, 2);
        if (!c) break;
        name.push_back(c);
    }
    s.name = Narrow(name);
    s.savedAt = FileTimeText(p, false);
    (void)kSlotSize;
    return s;
}

std::vector<Slot> ReadSlots(const fs::path& dir) {
    std::vector<Slot> out;
    for (int i = 0; i < 3; ++i) out.push_back(ReadSlot(dir, i));
    return out;
}

const char* Suffix(Kind k) {
    switch (k) {
        case Kind::Auto: return " auto";
        case Kind::BeforeRestore: return " before-restore";
        case Kind::BeforeEdit: return " before-edit";
        default: return "";
    }
}

fs::file_time_type Newest(const fs::path& dir) {
    fs::file_time_type t{};
    std::error_code ec;
    for (const char* f : kFiles) {
        auto w = fs::last_write_time(dir / f, ec);
        if (!ec && w > t) t = w;
    }
    return t;
}

}  // namespace

fs::path SaveDir() {
    PWSTR docs = nullptr;
    fs::path p;
    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_Documents, 0, nullptr, &docs))) p = fs::path(docs) / "My Games" / "NieR_Automata";
    CoTaskMemFree(docs);
    return p;
}

fs::path BackupRoot() { return storage::Dir() / "save_backups"; }

std::vector<Slot> CurrentSlots() { return ReadSlots(SaveDir()); }

std::vector<Backup> ListBackups() {
    std::vector<Backup> out;
    std::error_code ec;
    for (const auto& e : fs::directory_iterator(BackupRoot(), ec)) {
        if (!e.is_directory()) continue;
        const std::string n = e.path().filename().string();
        if (n.size() < 19) continue;  // "YYYY-MM-DD HH-MM-SS"
        Backup b;
        b.dir = e.path();
        b.kind = n.find("before-edit") != std::string::npos      ? Kind::BeforeEdit
                 : n.find("before-restore") != std::string::npos ? Kind::BeforeRestore
                 : n.find("auto") != std::string::npos        ? Kind::Auto
                                                               : Kind::Manual;
        b.when = n.substr(8, 2) + "." + n.substr(5, 2) + "." + n.substr(0, 4) + " " + n.substr(11, 2) + ":" +
                 n.substr(14, 2) + ":" + n.substr(17, 2);
        b.slots = ReadSlots(b.dir);
        out.push_back(std::move(b));
    }
    std::sort(out.begin(), out.end(), [](const Backup& a, const Backup& b) { return a.dir.filename() > b.dir.filename(); });
    return out;
}

bool MakeBackup(Kind kind, std::string& error) {
    const fs::path src = SaveDir();
    std::error_code ec;
    if (src.empty() || !fs::exists(src / "SlotData_0.dat", ec) && !fs::exists(src / "GameData.dat", ec)) {
        error = "no saves";
        return false;
    }
    SYSTEMTIME t;
    GetLocalTime(&t);
    char name[64];
    std::snprintf(name, sizeof(name), "%04u-%02u-%02u %02u-%02u-%02u%s", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute,
                  t.wSecond, Suffix(kind));
    const fs::path dst = BackupRoot() / name;
    fs::create_directories(dst, ec);
    if (ec) { error = ec.message(); return false; }
    int copied = 0;
    for (const char* f : kFiles) {
        if (!fs::exists(src / f, ec)) continue;
        fs::copy_file(src / f, dst / f, fs::copy_options::overwrite_existing, ec);
        if (ec) { error = ec.message(); logx::Write("save backup FAILED: %s", error.c_str()); return false; }
        ++copied;
    }
    logx::Write("save backup %s: %d files", name, copied);
    return copied > 0;
}

bool Restore(const Backup& b, std::string& error) {
    std::string e2;
    if (!MakeBackup(Kind::BeforeRestore, e2)) logx::Write("restore: could not back up the current saves (%s)", e2.c_str());
    const fs::path dst = SaveDir();
    std::error_code ec;
    int copied = 0;
    for (const char* f : kFiles) {
        if (!fs::exists(b.dir / f, ec)) continue;
        fs::copy_file(b.dir / f, dst / f, fs::copy_options::overwrite_existing, ec);
        if (ec) { error = ec.message(); logx::Write("restore FAILED: %s", error.c_str()); return false; }
        ++copied;
    }
    logx::Write("restored %d files from %s", copied, b.dir.filename().string().c_str());
    return copied > 0;
}

bool Remove(const Backup& b, std::string& error) {
    std::error_code ec;
    if (b.dir.parent_path() != BackupRoot()) { error = "not a backup folder"; return false; }  // never anything else
    fs::remove_all(b.dir, ec);
    if (ec) { error = ec.message(); return false; }
    logx::Write("backup removed: %s", b.dir.filename().string().c_str());
    return true;
}

namespace {
// EXP needed for level 1..99 (the game's level table, read from the running game).
constexpr int kExpTable[99] = {
    0, 48, 139, 294, 525, 843, 1259, 1782, 2421, 3184, 4080, 5116, 6300, 7638, 9139, 10809, 12654, 14682, 16898,
    19309, 21920, 24739, 27770, 31019, 34493, 38196, 42134, 46312, 50736, 55412, 60343, 65536, 70994, 76724, 82730,
    89017, 95590, 102453, 109611, 117070, 124832, 132904, 141288, 149991, 159016, 168368, 178051, 188068, 198426,
    209127, 220177, 231578, 243336, 255454, 267937, 280788, 294011, 307611, 321591, 335956, 350709, 365854, 381395,
    397336, 413680, 430431, 447594, 465171, 483167, 501585, 520429, 539702, 559408, 579552, 600135, 621162, 642637,
    664562, 686942, 709780, 733079, 756843, 781075, 805779, 830958, 856615, 882754, 909379, 936491, 964096, 992196,
    1020794, 1049894, 1079499, 1109612, 1140237, 1171376, 1203033, 1235211};
}  // namespace

bool SlotFile::Load(int index, std::string& error) {
    d_.clear();
    index_ = index;
    std::ifstream f(SaveDir() / kFiles[index], std::ios::binary);
    if (!f) { error = "cannot open the save"; return false; }
    std::vector<uint8_t> d((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
    if (d.size() < kMinSize) { error = "unexpected save size"; return false; }
    d_ = std::move(d);
    return true;
}

bool SlotFile::Save(std::string& error) {
    if (d_.empty()) { error = "nothing loaded"; return false; }
    std::string e2;
    if (!MakeBackup(Kind::BeforeEdit, e2)) logx::Write("slot edit: could not back up first (%s)", e2.c_str());
    const fs::path p = SaveDir() / kFiles[index_];
    const fs::path tmp = p.string() + ".tmp";
    {
        std::ofstream f(tmp, std::ios::binary | std::ios::trunc);
        if (!f.write(reinterpret_cast<const char*>(d_.data()), static_cast<std::streamsize>(d_.size()))) {
            error = "cannot write the save";
            return false;
        }
    }
    std::error_code ec;
    fs::rename(tmp, p, ec);  // whole file at once
    if (ec) { error = ec.message(); fs::remove(tmp, ec); return false; }
    logx::Write("slot %d edited: money %d, exp %d", index_ + 1, Money(), Exp());
    return true;
}

int SlotFile::Raw(size_t at) const {
    int v = 0;
    if (at + 4 <= d_.size()) std::memcpy(&v, d_.data() + at, 4);
    return v;
}

void SlotFile::SetRaw(size_t at, int v) {
    if (at + 4 <= d_.size()) std::memcpy(d_.data() + at, &v, 4);
}

std::string SlotFile::Name() const {
    std::wstring w;
    for (size_t i = 0; i < kNameChars && kName + i * 2 + 2 <= d_.size(); ++i) {
        wchar_t c;
        std::memcpy(&c, d_.data() + kName + i * 2, 2);
        if (!c) break;
        w.push_back(c);
    }
    return Narrow(w);
}

void SlotFile::SetName(const std::string& utf8) {
    std::wstring w(utf8.size(), L'\0');
    w.resize(MultiByteToWideChar(CP_UTF8, 0, utf8.data(), static_cast<int>(utf8.size()), w.data(), static_cast<int>(w.size())));
    if (w.size() > kNameChars - 1) w.resize(kNameChars - 1);
    std::memset(d_.data() + kName, 0, kNameChars * 2);
    std::memcpy(d_.data() + kName, w.data(), w.size() * 2);
}

int SlotFile::Level() const {
    const int exp = Exp();
    int level = 1;
    for (int i = 0; i < 99; ++i)
        if (exp >= kExpTable[i]) level = i + 1;
    return level;
}

void SlotFile::SetLevel(int level) {
    level = std::clamp(level, 1, 99);
    SetRaw(kExp, kExpTable[level - 1]);
}

void SlotFile::Put(size_t at, const void* p, size_t n) {
    if (kItems + at + n <= d_.size()) std::memcpy(d_.data() + kItems + at, p, n);
}

void AutoBackupIfChanged() {
    const fs::path src = SaveDir();
    std::error_code ec;
    if (src.empty() || !fs::exists(src, ec)) return;
    const auto saves = Newest(src);
    auto list = ListBackups();
    if (!list.empty() && Newest(list.front().dir) >= saves) return;  // nothing new since the last backup
    std::string err;
    MakeBackup(Kind::Auto, err);
    list = ListBackups();
    size_t autos = 0;
    for (const auto& b : list) {
        if (b.kind != Kind::Auto) continue;
        if (++autos > kMaxAuto) Remove(b, err);
    }
}

}  // namespace saves
