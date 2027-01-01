// Shared inventory layout for both save slot files (offset 0x30570) and live game memory (money + 4).

use crate::chips;

pub const ITEM_STRIDE: usize = 12;
pub const ITEM_SLOTS: usize = 256;
pub const WEAPONS_AT: usize = 512 * ITEM_STRIDE; // 0x1800
pub const WEAPON_STRIDE: usize = 0x14;
pub const WEAPON_SLOTS: usize = 80;
pub const SAFE_WEAPON_SLOTS: usize = 79; // 0..78; slot 79 overlaps Bare Fists kill count
pub const PODS_AT: usize = WEAPONS_AT + WEAPON_SLOTS * WEAPON_STRIDE; // 0x1E40
pub const POD_STRIDE: usize = 8;
pub const POD_SLOTS: usize = 32;
pub const CHIP_CAPACITY_AT: usize = 0x1F48; // money + 0x1F4C
pub const CHIP_CAPACITY_MAX_BITS: u32 = 0xEF; // bits 0,1,2,3,5,6,7 -> 40 + 88 = 128 slots
pub const BASE_CHIP_CAPACITY: i32 = 40;
pub const MAX_CHIP_CAPACITY: i32 = 128;
pub const CHIPS_AT: usize = 0x1F4C; // money + 0x1F50
pub const CHIP_STRIDE: usize = 48;
pub const CHIP_SLOTS: usize = 300;
pub const BLOCK_SIZE: usize = CHIPS_AT + CHIP_SLOTS * CHIP_STRIDE; // 0x578C (22,412 bytes)
pub const HELD: u32 = 0x70000;
pub const FREE: u32 = 0xFFFF_FFFF;
pub const CHIP_MAX_LEVEL: i32 = 8;
pub const CHIP_MIN_WEIGHT: i32 = 1;
pub const CHIP_MAX_WEIGHT: i32 = 30;
pub const FUNDS_MAX: i32 = 9_999_999;

// Slot offsets inside SlotData_N.dat
pub const SAVE_NAME_AT: usize = 0x34;
pub const SAVE_NAME_CHARS: usize = 35;
pub const SAVE_PLAYTIME_AT: usize = 0x24;
pub const SAVE_MONEY_AT: usize = 0x3056C;
pub const SAVE_ITEMS_AT: usize = 0x30570;
pub const SAVE_EXP_AT: usize = 0x3871C;
pub const SAVE_MIN_SIZE: usize = 0x39700;
pub const SAVE_SLOT_SIZE: usize = 0x399CC;

pub fn chip_cap_from_bits(bits: u32) -> i32 {
    const BONUS: [i32; 8] = [8, 8, 8, 8, 0, 16, 16, 24]; // bit 4 unused by the game
    let mut cap = BASE_CHIP_CAPACITY;
    for (b, &bonus) in BONUS.iter().enumerate() {
        if (bits & (1u32 << b)) != 0 {
            cap += bonus;
        }
    }
    cap
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ChipInfo {
    pub slot: usize,
    pub code: i32,
    pub id: i32,
    pub type_id: i32,
    pub level: i32,
    pub weight: i32,
    pub set_a: i32,
    pub set_b: i32,
    pub set_c: i32,
    pub body_a: i32,
    pub body_b: i32,
    pub body_c: i32,
    pub flag: i32,
}

impl ChipInfo {
    pub fn equipped(&self) -> bool {
        self.set_a != -1
            || self.set_b != -1
            || self.set_c != -1
            || self.body_a != -1
            || self.body_b != -1
            || self.body_c != -1
    }

    pub fn sets_label(&self) -> String {
        let mut s = String::new();
        if self.set_a != -1 || self.body_a != -1 {
            s.push('A');
        }
        if self.set_b != -1 || self.body_b != -1 {
            s.push('B');
        }
        if self.set_c != -1 || self.body_c != -1 {
            s.push('C');
        }
        s
    }
}

pub trait InventoryView {
    fn i32_at(&self, at: usize) -> i32;
    fn put(&mut self, at: usize, data: &[u8]);

    // --- items
    fn item_id(&self, i: usize) -> i32 {
        if i < ITEM_SLOTS { self.i32_at(i * ITEM_STRIDE) } else { -1 }
    }

    fn item_held(&self, i: usize) -> bool {
        i < ITEM_SLOTS && (self.i32_at(i * ITEM_STRIDE + 4) as u32) == HELD
    }

    fn item_count(&self, i: usize) -> i32 {
        if i < ITEM_SLOTS { self.i32_at(i * ITEM_STRIDE + 8) } else { 0 }
    }

    fn find_item_slot(&self, id: i32) -> Option<usize> {
        (0..ITEM_SLOTS).find(|&i| self.item_held(i) && self.item_id(i) == id)
    }

    fn set_item_count(&mut self, i: usize, count: i32) {
        if i >= ITEM_SLOTS {
            return;
        }
        let clamped = count.min(99);
        let slot: [i32; 3] = if clamped <= 0 {
            [-1, -1, -1]
        } else {
            [self.item_id(i), HELD as i32, clamped]
        };
        let mut buf = [0u8; 12];
        for (k, &v) in slot.iter().enumerate() {
            buf[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        self.put(i * ITEM_STRIDE, &buf);
    }

    fn give_item(&mut self, id: i32, count: i32) -> bool {
        if count <= 0 {
            return false;
        }
        let want = count.min(99);
        let mut free: Option<usize> = None;
        for i in 0..ITEM_SLOTS {
            if self.item_held(i) && self.item_id(i) == id {
                if self.item_count(i) >= want {
                    return true;
                }
                self.put(i * ITEM_STRIDE + 8, &want.to_le_bytes());
                return true;
            }
            if free.is_none() && !self.item_held(i) {
                free = Some(i);
            }
        }
        let Some(slot_idx) = free else {
            return false;
        };
        let mut buf = [0u8; 12];
        buf[0..4].copy_from_slice(&id.to_le_bytes());
        buf[4..8].copy_from_slice(&(HELD as i32).to_le_bytes());
        buf[8..12].copy_from_slice(&want.to_le_bytes());
        self.put(slot_idx * ITEM_STRIDE, &buf);
        true
    }

    // --- weapons (slots 0..78 only on unlock so slot 79 Bare Fists kill counter is untouched)
    fn weapon_id(&self, i: usize) -> i32 {
        if i < WEAPON_SLOTS { self.i32_at(WEAPONS_AT + i * WEAPON_STRIDE) } else { -1 }
    }

    fn weapon_level(&self, i: usize) -> i32 {
        if i < WEAPON_SLOTS { self.i32_at(WEAPONS_AT + i * WEAPON_STRIDE + 4) } else { 0 }
    }

    fn find_weapon_slot(&self, id: i32) -> Option<usize> {
        if id < 1000 {
            return None;
        }
        (0..WEAPON_SLOTS).find(|&i| self.weapon_id(i) == id)
    }

    fn has_weapon(&self, id: i32) -> bool {
        self.find_weapon_slot(id).is_some()
    }

    fn set_weapon_level(&mut self, i: usize, level: i32) {
        if i >= WEAPON_SLOTS || self.weapon_id(i) < 1000 {
            return;
        }
        let clamped = level.clamp(1, 4);
        if self.weapon_level(i) == clamped {
            return;
        }
        self.put(WEAPONS_AT + i * WEAPON_STRIDE + 4, &clamped.to_le_bytes());
    }

    fn unlock_weapon(&mut self, id: i32, level: i32) -> bool {
        if id < 1000 {
            return false;
        }
        let clamped = level.clamp(1, 4);
        if let Some(existing) = self.find_weapon_slot(id) {
            if self.weapon_level(existing) < clamped {
                self.set_weapon_level(existing, clamped);
            }
            return true;
        }
        for i in 0..SAFE_WEAPON_SLOTS {
            if self.weapon_id(i) == -1 {
                let rec = [id, clamped, 0, 0, 0];
                let mut buf = [0u8; 20];
                for (k, &v) in rec.iter().enumerate() {
                    buf[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
                }
                self.put(WEAPONS_AT + i * WEAPON_STRIDE, &buf);
                return true;
            }
        }
        false
    }

    // --- pod programs
    fn has_pod(&self, k: usize) -> bool {
        chips::PODS
            .get(k)
            .map(|p| self.i32_at(PODS_AT + (k + 1) * POD_STRIDE + 4) == p.id)
            .unwrap_or(false)
    }

    fn give_pod(&mut self, k: usize) {
        let Some(p) = chips::PODS.get(k) else {
            return;
        };
        let mut buf = [0u8; 8];
        buf[0..4].copy_from_slice(&1i32.to_le_bytes());
        buf[4..8].copy_from_slice(&p.id.to_le_bytes());
        self.put(PODS_AT + (k + 1) * POD_STRIDE, &buf);
    }

    // --- chip storage capacity bitmask (40 base -> 128 max with bits 0xEF)
    fn chip_capacity_bits(&self) -> u32 {
        self.i32_at(CHIP_CAPACITY_AT) as u32
    }

    fn chip_capacity(&self) -> i32 {
        chip_cap_from_bits(self.chip_capacity_bits())
    }

    fn unlock_max_chip_capacity(&mut self) -> bool {
        let cur = self.chip_capacity_bits();
        let next = cur | CHIP_CAPACITY_MAX_BITS;
        if next != cur {
            self.put(CHIP_CAPACITY_AT, &next.to_le_bytes());
        }
        true
    }

    // --- plug-in chips
    fn chip_used(&self, i: usize) -> bool {
        i < CHIP_SLOTS && self.i32_at(CHIPS_AT + i * CHIP_STRIDE) != -1
    }

    fn chips_used(&self) -> usize {
        (0..CHIP_SLOTS).filter(|&i| self.chip_used(i)).count()
    }

    fn read_chip(&self, slot: usize) -> Option<ChipInfo> {
        if slot >= CHIP_SLOTS {
            return None;
        }
        let base = CHIPS_AT + slot * CHIP_STRIDE;
        let code = self.i32_at(base);
        if code == -1 {
            return None;
        }
        Some(ChipInfo {
            slot,
            code,
            id: self.i32_at(base + 4),
            type_id: self.i32_at(base + 8),
            level: self.i32_at(base + 12),
            weight: self.i32_at(base + 16),
            set_a: self.i32_at(base + 20),
            set_b: self.i32_at(base + 24),
            set_c: self.i32_at(base + 28),
            body_a: self.i32_at(base + 32),
            body_b: self.i32_at(base + 36),
            body_c: self.i32_at(base + 40),
            flag: self.i32_at(base + 44),
        })
    }

    fn has_chip(&self, t: &chips::ChipType, level: i32) -> bool {
        let lv = if t.levels { level.clamp(0, CHIP_MAX_LEVEL) } else { 0 };
        let code = t.base_code + lv;
        (0..CHIP_SLOTS).any(|i| {
            let base = CHIPS_AT + i * CHIP_STRIDE;
            self.i32_at(base) == code && self.i32_at(base + 8) == t.type_id
        })
    }

    fn set_chip_weight(&mut self, slot: usize, weight: i32) -> bool {
        if !self.chip_used(slot) {
            return false;
        }
        let clamped = weight.clamp(CHIP_MIN_WEIGHT, CHIP_MAX_WEIGHT);
        self.put(CHIPS_AT + slot * CHIP_STRIDE + 16, &clamped.to_le_bytes());
        true
    }

    fn set_chip_level(&mut self, slot: usize, t: &chips::ChipType, level: i32) -> bool {
        let Some(info) = self.read_chip(slot) else {
            return false;
        };
        if info.type_id != t.type_id {
            return false;
        }
        let lv = if t.levels { level.clamp(0, CHIP_MAX_LEVEL) } else { 0 };
        let hdr = [t.base_code + lv, t.base_id + lv, t.type_id, lv];
        let mut buf = [0u8; 16];
        for (k, &v) in hdr.iter().enumerate() {
            buf[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        self.put(CHIPS_AT + slot * CHIP_STRIDE, &buf);
        true
    }

    fn delete_chip(&mut self, slot: usize, clear_equipped_refs: bool) -> bool {
        let Some(info) = self.read_chip(slot) else {
            return false;
        };
        if info.equipped() && !clear_equipped_refs {
            return false;
        }
        let empty = [-1i32, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0];
        let mut buf = [0u8; 48];
        for (k, &v) in empty.iter().enumerate() {
            buf[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        self.put(CHIPS_AT + slot * CHIP_STRIDE, &buf);
        true
    }

    fn give_chip(&mut self, t: &chips::ChipType, level: i32, weight_override: Option<i32>) -> bool {
        let lv = if t.levels { level.clamp(0, CHIP_MAX_LEVEL) } else { 0 };
        let weight = weight_override
            .map(|w| w.clamp(CHIP_MIN_WEIGHT, CHIP_MAX_WEIGHT))
            .unwrap_or(t.weight);
        for i in 0..CHIP_SLOTS {
            if self.chip_used(i) {
                continue;
            }
            let rec = [
                t.base_code + lv,
                t.base_id + lv,
                t.type_id,
                lv,
                weight,
                -1,
                -1,
                -1,
                -1,
                -1,
                -1,
                0,
            ];
            let mut buf = [0u8; 48];
            for (k, &v) in rec.iter().enumerate() {
                buf[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            self.put(CHIPS_AT + i * CHIP_STRIDE, &buf);
            return true;
        }
        false
    }
}
