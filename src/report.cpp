// Plain-text diagnostics: what was found where, so a failure on a new build can be fixed remotely.

#include <cstdio>

#include "game.h"

namespace game {
namespace {

std::string Hex(uintptr_t v) {
    char b[32];
    std::snprintf(b, sizeof(b), "%llX", static_cast<unsigned long long>(v));
    return b;
}

std::string Signed(intptr_t v) { return (v < 0 ? "-" : "+") + Hex(static_cast<uintptr_t>(v < 0 ? -v : v)); }

const char* StateName(PatchState s) {
    switch (s) {
        case PatchState::On: return "ON";
        case PatchState::Off: return "off";
        case PatchState::Missing: return "MISSING";
        default: return "unresolved";
    }
}

}  // namespace

std::string Trainer::Report(bool live) const {
    std::string r = "NierTrainer report\n";
    if (!process_) return r + "game: not attached\n";
    r += "module size " + Hex(size_) + ", PE timestamp " + Hex(peTimestamp_) + "\n";
    r += "anchors (2021 -> now):";
    for (const auto& a : anchors_) r += " " + Hex(a.oldOff) + "->" + Hex(a.newOff);
    r += "\nfunds ptr " + (fundsPtrOff_ ? Hex(fundsPtrOff_) : std::string("not found"));
    r += ", data deltas:";
    for (intptr_t d : dataDeltas_) r += " " + Signed(d);
    r += "\nplayer handle " + (playerHandleOff_ ? Hex(playerHandleOff_) + " (slots " + Hex(slotTableOff_) + "/" +
                                                      Hex(slotBoundOff_) + ", camera " + Hex(cameraTargetOff_) + ")"
                                                : std::string("not found"));
    Vec3 pos{};
    int hp = 0, maxHp = 0;
    if (live && ReadPos(pos) && ReadHp(hp, maxHp)) {
        char b[160];
        std::snprintf(b, sizeof(b), ", hp %d/%d, pos %.2f %.2f %.2f", hp, maxHp, pos.x, pos.y, pos.z);
        r += b;
    }
    r += "\ndamage: robots " + (damage_.robots.site ? Hex(damage_.robots.site - base_) : std::string("-")) +
         ", animals " + (damage_.animals.site ? Hex(damage_.animals.site - base_) : std::string("-")) + ", x" +
         std::to_string(damage_.multiplier) + "\n";
    r += "trial skip: " + std::string(trial_.resolved ? Hex(trial_.hookSite - base_) : "-") +
         (trial_.installed ? " installed" : "") + ", kill all: " +
         (trial_.pumpSite ? Hex(trial_.pumpSite - base_) : std::string("-")) +
         (trial_.fieldInstalled ? " installed" : "") + ", animals: " +
         (trial_.animalCastFn ? Hex(trial_.animalCastFn - base_) : std::string("-")) + "\n";
    for (const auto& p : patches_) {
        r += std::string(StateName(p.state)) + "  " + p.name + ":";
        for (const auto& part : p.parts) {
            r += " " + Hex(part.oldOff) + "->" + (part.addr ? Hex(part.addr - base_) : std::string("?"));
            if (!part.addr && part.oldOff + 16 < size_) {
                uint8_t bytes[8] = {};
                SIZE_T n = 0;
                ReadProcessMemory(process_, reinterpret_cast<LPCVOID>(base_ + part.oldOff), bytes, sizeof(bytes), &n);
                r += "[";
                for (size_t i = 0; i < n; ++i) {
                    char b[4];
                    std::snprintf(b, sizeof(b), i ? " %02X" : "%02X", bytes[i]);
                    r += b;
                }
                r += "]";
            }
        }
        r += "\n";
    }
    return r;
}

std::vector<std::pair<std::string, std::pair<uintptr_t, size_t>>> Trainer::Caves() const {
    std::vector<std::pair<std::string, std::pair<uintptr_t, size_t>>> out;
    if (damage_.mem) out.push_back({"damage cave", {damage_.mem, 0x1000}});
    if (trial_.mem) out.push_back({"trial cave", {trial_.mem, 0x1000}});
    if (trial_.fieldMem) out.push_back({"kill-all cave", {trial_.fieldMem, 0x1000}});
    return out;
}

}  // namespace game
