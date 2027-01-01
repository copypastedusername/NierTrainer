use crate::{chips, items, names_ru};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemCategory {
    Recovery,
    Buffs,
    Materials,
    Cosmetics,
    StoryKey,
    FishJunk,
    RecordsMisc,
}

impl ItemCategory {
    pub const ALL: [ItemCategory; 7] = [
        ItemCategory::Recovery,
        ItemCategory::Buffs,
        ItemCategory::Materials,
        ItemCategory::Cosmetics,
        ItemCategory::StoryKey,
        ItemCategory::FishJunk,
        ItemCategory::RecordsMisc,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ItemCategory::Recovery => "recovery",
            ItemCategory::Buffs => "buffs",
            ItemCategory::Materials => "materials",
            ItemCategory::Cosmetics => "cosmetics",
            ItemCategory::StoryKey => "story_key",
            ItemCategory::FishJunk => "fish_junk",
            ItemCategory::RecordsMisc => "records_misc",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "recovery" => Some(Self::Recovery),
            "buffs" => Some(Self::Buffs),
            "materials" => Some(Self::Materials),
            "cosmetics" => Some(Self::Cosmetics),
            "story_key" => Some(Self::StoryKey),
            "fish_junk" => Some(Self::FishJunk),
            "records_misc" => Some(Self::RecordsMisc),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponKind {
    SmallSword,
    LargeSword,
    Spear,
    CombatBracers,
    Special,
}

impl WeaponKind {
    pub fn as_str(self) -> &'static str {
        match self {
            WeaponKind::SmallSword => "small_sword",
            WeaponKind::LargeSword => "large_sword",
            WeaponKind::Spear => "spear",
            WeaponKind::CombatBracers => "combat_bracers",
            WeaponKind::Special => "special",
        }
    }
}

pub const MATERIAL_IDS: &[i32] = &[
    510, 515, 516, 517, 518, 520, 521, 525, 526, 530, 531, 535, 536, 540, 545, 546, 550, 551, 555,
    560, 570, 571, 572, 573, 580, 581, 582, 600, 601, 602, 603, 610, 621, 622, 623, 624, 625, 626,
    627, 628, 629, 630, 631, 632, 633, 634, 635, 636, 637, 638, 639, 640, 641, 642, 643, 644, 645,
    646, 680, 686, 687, 688, 690,
];

pub const CONSUMABLE_IDS: &[i32] = &[
    0, 1, 2, 3, 50, 60, 70, 75, 80, 90, 100, 102, 110, 112, 120, 122, 130, 132, 140, 142, 150, 152,
    160, 162,
];

pub const OS_CHIP_TYPE: i32 = 0x2A;

pub fn categorize_item(id: i32) -> ItemCategory {
    if id < 100 {
        ItemCategory::Recovery
    } else if id < 500 {
        ItemCategory::Buffs
    } else if (500..=689).contains(&id) {
        ItemCategory::Materials
    } else if id >= 8000 {
        ItemCategory::FishJunk
    } else if (920..=936).contains(&id) {
        ItemCategory::RecordsMisc
    } else if id == 875 || (690..=859).contains(&id) {
        ItemCategory::StoryKey
    } else if (870..=899).contains(&id) || (950..=999).contains(&id) {
        ItemCategory::Cosmetics
    } else {
        ItemCategory::RecordsMisc
    }
}

pub fn category_item_count(cat: ItemCategory) -> usize {
    items::ITEMS.iter().filter(|e| categorize_item(e.id) == cat).count()
}

pub fn risky_item(id: i32) -> bool {
    (690..=693).contains(&id) || (700..=852).contains(&id) || id == 875
}

pub fn categorize_weapon(id: i32) -> WeaponKind {
    if (1000..1200).contains(&id) {
        WeaponKind::SmallSword
    } else if (1200..1400).contains(&id) {
        WeaponKind::LargeSword
    } else if (1400..1600).contains(&id) {
        WeaponKind::Spear
    } else if (1600..1800).contains(&id) {
        WeaponKind::CombatBracers
    } else {
        WeaponKind::Special
    }
}

pub fn item_name_en(id: i32) -> &'static str {
    items::find(items::ITEMS, id).unwrap_or("")
}

pub fn item_name_ru(id: i32) -> &'static str {
    names_ru::find(names_ru::ITEMS, id).unwrap_or_else(|| item_name_en(id))
}

pub fn weapon_name_en(id: i32) -> &'static str {
    items::find(items::WEAPONS, id).unwrap_or("")
}

pub fn weapon_name_ru(id: i32) -> &'static str {
    names_ru::find(names_ru::WEAPONS, id).unwrap_or_else(|| weapon_name_en(id))
}

pub fn chip_name_ru(t: &chips::ChipType) -> &'static str {
    names_ru::find(names_ru::CHIPS, t.base_id).unwrap_or(t.name)
}

pub fn pod_name_ru(k: usize) -> &'static str {
    chips::PODS
        .get(k)
        .map(|p| names_ru::find(names_ru::PODS, p.id).unwrap_or(p.name))
        .unwrap_or("")
}

pub fn fold_utf8(s: &str) -> String {
    s.to_lowercase()
}

pub fn contains_folded(haystack: &str, needle_folded: &str) -> bool {
    if needle_folded.is_empty() {
        return true;
    }
    if haystack.is_empty() {
        return false;
    }
    fold_utf8(haystack).contains(needle_folded)
}
