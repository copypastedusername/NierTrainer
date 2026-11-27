#pragma once
// Plug-in chip types and Pod programs (from QCNX/NieR-Save-Editor, MIT: src/save/pluginChips.ts,
// src/save/podPrograms.ts, src/data/chips.json, pods.json). A levelled chip stores baseCode+level and baseId+level.

namespace chips {

struct Type {
    int baseCode, baseId, type, weight;
    bool levels;  // 0..8
    const char* name;
};

inline constexpr Type kTypes[] = {
    {0x00000000, 0x00000bb9, 0x01, 4, true, "Weapon Attack Up"},
    {0x00000009, 0x00000bc2, 0x02, 4, true, "Down Attack Up"},
    {0x00000012, 0x00000bcb, 0x03, 4, true, "Critical Up"},
    {0x0000001b, 0x00000bd4, 0x04, 4, true, "Ranged Attack Up"},
    {0x000000a3, 0x00000bdd, 0x05, 4, true, "Fast Cooldown"},
    {0x00000049, 0x00000be6, 0x06, 4, true, "Melee Defense Up"},
    {0x00000052, 0x00000bef, 0x07, 4, true, "Ranged Defense Up"},
    {0x0000005b, 0x00000bf8, 0x08, 4, true, "Anti Chain Damage"},
    {0x0000006d, 0x00000c01, 0x09, 4, true, "Max Hp Up"},
    {0x00000076, 0x00000c0a, 0x0a, 4, true, "Offensive Heal"},
    {0x0000007f, 0x00000c13, 0x0b, 4, true, "Deadly Heal"},
    {0x00000088, 0x00000c1c, 0x0c, 4, true, "Auto Heal"},
    {0x000000ac, 0x00000c25, 0x0d, 4, true, "Evade Range Up"},
    {0x000000b5, 0x00000c2e, 0x0e, 4, true, "Moving Speed Up"},
    {0x000000be, 0x00000c37, 0x0f, 4, true, "Drop Rate Up"},
    {0x000000c7, 0x00000c40, 0x10, 4, true, "Exp Gain Up"},
    {0x00000024, 0x00000c49, 0x11, 4, true, "Shock Wave"},
    {0x0000002d, 0x00000c52, 0x12, 4, true, "Last Stand"},
    {0x00000091, 0x00000c5b, 0x13, 4, true, "Damage Absord"},
    {0x000000d0, 0x00000c64, 0x14, 4, true, "Vengeance"},
    {0x0000009a, 0x00000c6d, 0x15, 4, true, "Reset"},
    {0x000000d9, 0x00000c76, 0x16, 4, true, "Overclock"},
    {0x00000064, 0x00000c7f, 0x17, 4, true, "Resilience"},
    {0x00000036, 0x00000c91, 0x18, 4, true, "Counter"},
    {0x000000e2, 0x00000c9a, 0x19, 4, true, "Taunt Up"},
    {0x0000003f, 0x00000ca3, 0x1a, 4, true, "Charge Attack"},
    {0x000000eb, 0x00000cac, 0x1b, 4, true, "Auto Use Item"},
    {0x000000fd, 0x00000cbe, 0x1d, 4, true, "Hijack Boost"},
    {0x00000106, 0x00000cd9, 0x1e, 4, true, "Stun"},
    {0x0000010f, 0x00000ce2, 0x1f, 4, true, "Combust"},
    {0x00000118, 0x00000cfd, 0x22, 4, true, "Heal Drops Up"},
    {0x000000f5, 0x00000c88, 0x23, 6, false, "Item Scan"},
    {0x00000121, 0x00000d06, 0x26, 6, false, "Death Rattle"},
    {0x00000123, 0x00000d07, 0x27, 2, false, "HUD Hp Guage"},
    {0x0000012d, 0x00000d08, 0x28, 3, false, "HUD Sound Waves"},
    {0x00000126, 0x00000d09, 0x29, 2, false, "HUD Enemy Data"},
    {0x00000122, 0x00000d0a, 0x2a, 2, false, "OS"},
    {0x000000f6, 0x00000d0b, 0x2c, 6, false, "Evasive System"},
    {0x00000048, 0x00000d0c, 0x2d, 6, false, "Continuous Combo"},
    {0x000000f7, 0x00000d0d, 0x2e, 6, false, "Bullet Detonation"},
    {0x000000f4, 0x00000d0e, 0x2f, 6, false, "Auto Collect Items"},
    {0x00000125, 0x00000d0f, 0x30, 2, false, "HUD Skill Guage"},
    {0x00000129, 0x00000d10, 0x31, 2, false, "HUD Text Log"},
    {0x00000127, 0x00000d11, 0x32, 2, false, "HUD Mini Map"},
    {0x00000124, 0x00000d12, 0x33, 1, false, "HUD Exp Guage"},
    {0x0000012a, 0x00000d13, 0x34, 1, false, "HUD Save Points"},
    {0x0000012c, 0x00000d14, 0x35, 3, false, "HUD Damage Values"},
    {0x00000128, 0x00000d15, 0x36, 1, false, "HUD Objectives"},
    {0x0000012e, 0x00000d16, 0x37, 3, false, "HUD Control"},
    {0x0000012b, 0x00000d19, 0x3a, 3, false, "HUD Fishing Spots"},
    {0x000000f8, 0x00000d1a, 0x3b, 1, false, "Auto Attack"},
    {0x000000f9, 0x00000d1b, 0x3c, 1, false, "Auto Fire"},
    {0x000000fa, 0x00000d1c, 0x3d, 1, false, "Auto Evade"},
    {0x000000fb, 0x00000d1d, 0x3e, 1, false, "Auto Program"},
    {0x000000fc, 0x00000d1e, 0x3f, 1, false, "Auto Weapon Switch"},
};

struct Pod {
    int id;
    const char* name;
};

// Order matters: a program's slot in the save is its index here + 1.
inline constexpr Pod kPods[] = {
    {2001, "R010: Laser"},
    {2002, "R020: Mirage"},
    {2003, "R030: Hammer"},
    {2004, "R040: Blade"},
    {2005, "R050: Spear"},
    {2006, "R070: M Shield"},
    {2007, "A060: P Shield"},
    {2008, "A080: Wave"},
    {2009, "A090: Wire"},
    {2010, "A100: Decoy"},
    {2011, "A110: Slow"},
    {2012, "A120: Repair"},
    {2015, "A130: Bomb"},
    {2019, "A140: Gravity"},
    {2021, "A150: Volt"},
    {2022, "A160: Missile"},
    {2024, "A170: Scanner"},
};

}  // namespace chips
