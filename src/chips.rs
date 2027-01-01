// Plug-in chip types and Pod programs (from QCNX/NieR-Save-Editor, MIT).
// A levelled chip stores base_code + level and base_id + level.

#[derive(Debug, Clone, Copy)]
pub struct ChipType {
    pub base_code: i32,
    pub base_id: i32,
    pub type_id: i32,
    pub weight: i32,
    pub levels: bool, // 0..8
    pub name: &'static str,
}

pub const TYPES: &[ChipType] = &[
    ChipType { base_code: 0x00000000, base_id: 0x00000bb9, type_id: 0x01, weight: 4, levels: true, name: "Weapon Attack Up" },
    ChipType { base_code: 0x00000009, base_id: 0x00000bc2, type_id: 0x02, weight: 4, levels: true, name: "Down Attack Up" },
    ChipType { base_code: 0x00000012, base_id: 0x00000bcb, type_id: 0x03, weight: 4, levels: true, name: "Critical Up" },
    ChipType { base_code: 0x0000001b, base_id: 0x00000bd4, type_id: 0x04, weight: 4, levels: true, name: "Ranged Attack Up" },
    ChipType { base_code: 0x000000a3, base_id: 0x00000bdd, type_id: 0x05, weight: 4, levels: true, name: "Fast Cooldown" },
    ChipType { base_code: 0x00000049, base_id: 0x00000be6, type_id: 0x06, weight: 4, levels: true, name: "Melee Defense Up" },
    ChipType { base_code: 0x00000052, base_id: 0x00000bef, type_id: 0x07, weight: 4, levels: true, name: "Ranged Defense Up" },
    ChipType { base_code: 0x0000005b, base_id: 0x00000bf8, type_id: 0x08, weight: 4, levels: true, name: "Anti Chain Damage" },
    ChipType { base_code: 0x0000006d, base_id: 0x00000c01, type_id: 0x09, weight: 4, levels: true, name: "Max HP Up" },
    ChipType { base_code: 0x00000076, base_id: 0x00000c0a, type_id: 0x0a, weight: 4, levels: true, name: "Offensive Heal" },
    ChipType { base_code: 0x0000007f, base_id: 0x00000c13, type_id: 0x0b, weight: 4, levels: true, name: "Deadly Heal" },
    ChipType { base_code: 0x00000088, base_id: 0x00000c1c, type_id: 0x0c, weight: 4, levels: true, name: "Auto Heal" },
    ChipType { base_code: 0x000000ac, base_id: 0x00000c25, type_id: 0x0d, weight: 4, levels: true, name: "Evade Range Up" },
    ChipType { base_code: 0x000000b5, base_id: 0x00000c2e, type_id: 0x0e, weight: 4, levels: true, name: "Moving Speed Up" },
    ChipType { base_code: 0x000000be, base_id: 0x00000c37, type_id: 0x0f, weight: 4, levels: true, name: "Drop Rate Up" },
    ChipType { base_code: 0x000000c7, base_id: 0x00000c40, type_id: 0x10, weight: 4, levels: true, name: "EXP Gain Up" },
    ChipType { base_code: 0x00000024, base_id: 0x00000c49, type_id: 0x11, weight: 4, levels: true, name: "Shock Wave" },
    ChipType { base_code: 0x0000002d, base_id: 0x00000c52, type_id: 0x12, weight: 4, levels: true, name: "Last Stand" },
    ChipType { base_code: 0x00000091, base_id: 0x00000c5b, type_id: 0x13, weight: 4, levels: true, name: "Damage Absorb" },
    ChipType { base_code: 0x000000d0, base_id: 0x00000c64, type_id: 0x14, weight: 4, levels: true, name: "Vengeance" },
    ChipType { base_code: 0x0000009a, base_id: 0x00000c6d, type_id: 0x15, weight: 4, levels: true, name: "Reset" },
    ChipType { base_code: 0x000000d9, base_id: 0x00000c76, type_id: 0x16, weight: 4, levels: true, name: "Overclock" },
    ChipType { base_code: 0x00000064, base_id: 0x00000c7f, type_id: 0x17, weight: 4, levels: true, name: "Resilience" },
    ChipType { base_code: 0x00000036, base_id: 0x00000c91, type_id: 0x18, weight: 4, levels: true, name: "Counter" },
    ChipType { base_code: 0x000000e2, base_id: 0x00000c9a, type_id: 0x19, weight: 4, levels: true, name: "Taunt Up" },
    ChipType { base_code: 0x0000003f, base_id: 0x00000ca3, type_id: 0x1a, weight: 4, levels: true, name: "Charge Attack" },
    ChipType { base_code: 0x000000eb, base_id: 0x00000cac, type_id: 0x1b, weight: 4, levels: true, name: "Auto Use Item" },
    ChipType { base_code: 0x000000fd, base_id: 0x00000cbe, type_id: 0x1d, weight: 4, levels: true, name: "Hijack Boost" },
    ChipType { base_code: 0x00000106, base_id: 0x00000cd9, type_id: 0x1e, weight: 4, levels: true, name: "Stun" },
    ChipType { base_code: 0x0000010f, base_id: 0x00000ce2, type_id: 0x1f, weight: 4, levels: true, name: "Combust" },
    ChipType { base_code: 0x00000118, base_id: 0x00000cfd, type_id: 0x22, weight: 4, levels: true, name: "Heal Drops Up" },
    ChipType { base_code: 0x000000f5, base_id: 0x00000c88, type_id: 0x23, weight: 6, levels: false, name: "Item Scan" },
    ChipType { base_code: 0x00000121, base_id: 0x00000d06, type_id: 0x26, weight: 6, levels: false, name: "Death Rattle" },
    ChipType { base_code: 0x00000123, base_id: 0x00000d07, type_id: 0x27, weight: 2, levels: false, name: "HUD HP Gauge" },
    ChipType { base_code: 0x0000012d, base_id: 0x00000d08, type_id: 0x28, weight: 3, levels: false, name: "HUD Sound Waves" },
    ChipType { base_code: 0x00000126, base_id: 0x00000d09, type_id: 0x29, weight: 2, levels: false, name: "HUD Enemy Data" },
    ChipType { base_code: 0x00000122, base_id: 0x00000d0a, type_id: 0x2a, weight: 2, levels: false, name: "OS" },
    ChipType { base_code: 0x000000f6, base_id: 0x00000d0b, type_id: 0x2c, weight: 6, levels: false, name: "Evasive System" },
    ChipType { base_code: 0x00000048, base_id: 0x00000d0c, type_id: 0x2d, weight: 6, levels: false, name: "Continuous Combo" },
    ChipType { base_code: 0x000000f7, base_id: 0x00000d0d, type_id: 0x2e, weight: 6, levels: false, name: "Bullet Detonation" },
    ChipType { base_code: 0x000000f4, base_id: 0x00000d0e, type_id: 0x2f, weight: 6, levels: false, name: "Auto Collect Items" },
    ChipType { base_code: 0x00000125, base_id: 0x00000d0f, type_id: 0x30, weight: 2, levels: false, name: "HUD Skill Gauge" },
    ChipType { base_code: 0x00000129, base_id: 0x00000d10, type_id: 0x31, weight: 2, levels: false, name: "HUD Text Log" },
    ChipType { base_code: 0x00000127, base_id: 0x00000d11, type_id: 0x32, weight: 2, levels: false, name: "HUD Mini Map" },
    ChipType { base_code: 0x00000124, base_id: 0x00000d12, type_id: 0x33, weight: 1, levels: false, name: "HUD EXP Gauge" },
    ChipType { base_code: 0x0000012a, base_id: 0x00000d13, type_id: 0x34, weight: 1, levels: false, name: "HUD Save Points" },
    ChipType { base_code: 0x0000012c, base_id: 0x00000d14, type_id: 0x35, weight: 3, levels: false, name: "HUD Damage Values" },
    ChipType { base_code: 0x00000128, base_id: 0x00000d15, type_id: 0x36, weight: 1, levels: false, name: "HUD Objectives" },
    ChipType { base_code: 0x0000012e, base_id: 0x00000d16, type_id: 0x37, weight: 3, levels: false, name: "HUD Control" },
    ChipType { base_code: 0x0000012b, base_id: 0x00000d19, type_id: 0x3a, weight: 3, levels: false, name: "HUD Fishing Spots" },
    ChipType { base_code: 0x000000f8, base_id: 0x00000d1a, type_id: 0x3b, weight: 1, levels: false, name: "Auto Attack" },
    ChipType { base_code: 0x000000f9, base_id: 0x00000d1b, type_id: 0x3c, weight: 1, levels: false, name: "Auto Fire" },
    ChipType { base_code: 0x000000fa, base_id: 0x00000d1c, type_id: 0x3d, weight: 1, levels: false, name: "Auto Evade" },
    ChipType { base_code: 0x000000fb, base_id: 0x00000d1d, type_id: 0x3e, weight: 1, levels: false, name: "Auto Program" },
    ChipType { base_code: 0x000000fc, base_id: 0x00000d1e, type_id: 0x3f, weight: 1, levels: false, name: "Auto Weapon Switch" },
];

#[derive(Debug, Clone, Copy)]
pub struct Pod {
    pub id: i32,
    pub name: &'static str,
}

// Order matters: a program's slot in the save is its index here + 1.
pub const PODS: &[Pod] = &[
    Pod { id: 2001, name: "R010: Laser" },
    Pod { id: 2002, name: "R020: Mirage" },
    Pod { id: 2003, name: "R030: Hammer" },
    Pod { id: 2004, name: "R040: Blade" },
    Pod { id: 2005, name: "R050: Spear" },
    Pod { id: 2006, name: "R070: M Shield" },
    Pod { id: 2007, name: "A060: P Shield" },
    Pod { id: 2008, name: "A080: Wave" },
    Pod { id: 2009, name: "A090: Wire" },
    Pod { id: 2010, name: "A100: Decoy" },
    Pod { id: 2011, name: "A110: Slow" },
    Pod { id: 2012, name: "A120: Repair" },
    Pod { id: 2015, name: "A130: Bomb" },
    Pod { id: 2019, name: "A140: Gravity" },
    Pod { id: 2021, name: "A150: Volt" },
    Pod { id: 2022, name: "A160: Missile" },
    Pod { id: 2024, name: "A170: Scanner" },
];

pub fn find_type_by_id(type_id: i32) -> Option<(usize, &'static ChipType)> {
    TYPES.iter().enumerate().find(|(_, t)| t.type_id == type_id)
}
