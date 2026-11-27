#pragma once
// One layout, two places it lives: the save slot file (from byte 198000) and the running game's memory (right
// after money). Offsets below are from the first item slot.
//   items    256 active + 256 dropped-body slots x 12  {id, 0x70000 held | -1 free, count}
//   weapons  80 x 0x14                                 {id, level 1..4, new, new story, kills}
//   pods     32 x 8                                    {1, program id | -1}; slot = index in chips::kPods + 1
//   chips    300 x 48 (from +0x1F4C)                   {code+lv, id+lv, type, lv, weight, set A/B/C slot,
//                                                       body A/B/C slot, flag}; free = all -1, flag 0

#include <algorithm>
#include <cstddef>
#include <cstdint>

#include "chips.h"

namespace inv {

constexpr int kItemStride = 12;
constexpr int kWeaponsAt = 512 * kItemStride;
constexpr int kWeaponStride = 0x14;
constexpr int kPodsAt = kWeaponsAt + 80 * kWeaponStride;  // 0x1E40
constexpr int kPodStride = 8, kPodSlots = 32;
constexpr int kChipsAt = 0x1F4C;
constexpr int kChipStride = 48, kChipSlots = 300;
constexpr int kBlockSize = kChipsAt + kChipSlots * kChipStride;
constexpr uint32_t kHeld = 0x70000;
constexpr int kChipMaxLevel = 8;

class View {
public:
    virtual ~View() = default;
    static constexpr int kItemSlots = 256, kWeaponSlots = 80;

    // --- storage: the only part a source implements
    virtual int I32(size_t at) const = 0;
    virtual void Put(size_t at, const void* p, size_t n) = 0;

    // --- items
    int ItemId(int i) const { return I32(i * kItemStride); }
    bool ItemHeld(int i) const { return static_cast<uint32_t>(I32(i * kItemStride + 4)) == kHeld; }
    int ItemCount(int i) const { return I32(i * kItemStride + 8); }
    void SetItemCount(int i, int count) {  // 0 frees the slot
        const int slot[3] = {count <= 0 ? -1 : ItemId(i), count <= 0 ? -1 : static_cast<int>(kHeld),
                             count <= 0 ? -1 : std::min(count, 99)};
        Put(i * kItemStride, slot, sizeof(slot));
    }
    bool GiveItem(int id, int count) {  // raise a held stack or take a free slot; false when full
        int free = -1;
        for (int i = 0; i < kItemSlots; ++i) {
            if (ItemHeld(i) && ItemId(i) == id) {
                const int c = std::max(ItemCount(i), std::min(count, 99));
                Put(i * kItemStride + 8, &c, 4);
                return true;
            }
            if (free < 0 && !ItemHeld(i)) free = i;
        }
        if (free < 0) return false;
        const int slot[3] = {id, static_cast<int>(kHeld), std::min(count, 99)};
        Put(free * kItemStride, slot, sizeof(slot));
        return true;
    }

    // --- weapons
    int WeaponId(int i) const { return I32(kWeaponsAt + i * kWeaponStride); }
    int WeaponLevel(int i) const { return I32(kWeaponsAt + i * kWeaponStride + 4); }
    void SetWeaponLevel(int i, int level) { Put(kWeaponsAt + i * kWeaponStride + 4, &level, 4); }

    // --- pod programs
    bool HasPod(int k) const { return I32(kPodsAt + (k + 1) * kPodStride + 4) == chips::kPods[k].id; }
    void GivePod(int k) {
        const int rec[2] = {1, chips::kPods[k].id};
        Put(kPodsAt + (k + 1) * kPodStride, rec, sizeof(rec));
    }

    // --- plug-in chips
    bool ChipUsed(int i) const { return I32(kChipsAt + i * kChipStride) != -1; }
    int ChipsUsed() const {
        int n = 0;
        for (int i = 0; i < kChipSlots; ++i) n += ChipUsed(i);
        return n;
    }
    bool HasChip(const chips::Type& t, int level) const {
        const int code = t.baseCode + (t.levels ? level : 0);
        for (int i = 0; i < kChipSlots; ++i)
            if (I32(kChipsAt + i * kChipStride) == code && I32(kChipsAt + i * kChipStride + 8) == t.type) return true;
        return false;
    }
    bool GiveChip(const chips::Type& t, int level) {  // into a free slot, not equipped; false when full
        level = t.levels ? std::clamp(level, 0, kChipMaxLevel) : 0;
        for (int i = 0; i < kChipSlots; ++i) {
            if (ChipUsed(i)) continue;
            const int rec[12] = {t.baseCode + level, t.baseId + level, t.type, level, t.weight, -1, -1, -1, -1, -1, -1, 0};
            Put(kChipsAt + i * kChipStride, rec, sizeof(rec));
            return true;
        }
        return false;
    }
};

}  // namespace inv
