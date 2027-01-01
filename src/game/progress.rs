// Upgrades: level, inventory, weapons, money. Pure data writes verified against Pl0000::setLevel.

use std::ffi::c_void;

use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};

use super::mem::ModuleSnapshot;
use super::player::{HEALTH_MIRROR_OFF, HEALTH_OFF, MAX_HP_A_OFF, MAX_HP_B_OFF};
use super::Trainer;
use crate::inventory::{BLOCK_SIZE, FREE, FUNDS_MAX, HELD, ITEM_SLOTS, ITEM_STRIDE};
use crate::log_write;

pub const SET_LEVEL_SIG: &str =
    "48 89 5C 24 08 57 48 83 EC 20 8B FA 48 8B D9 3B 91 6C 2B 00 00 7F ?? 48 81 C1 78 20 00 00 E8 ?? ?? ?? ?? \
     48 8B CB 44 8B 00 44 89 05 ?? ?? ?? ?? 8B 40 04 89 83 5C 08 00 00";

const LEVEL_OFF: usize = 0x14BC;
const MAX_LEVEL_OFF: usize = 0x2B6C;
const LEVEL_TABLE_OFF: usize = 0x2078;
const LEVEL_COUNT_OFF: usize = 0xAF4;
const LEVEL_ENTRIES_OFF: usize = 0x20;
const LEVEL_ENTRY_SIZE: usize = 0x1C;
const ITEMS_OFF: usize = 4; // offset from money address

impl Trainer {
    pub fn progress_available(&self) -> bool {
        self.exp_off != 0
    }

    pub(super) fn resolve_progress(&mut self, snap: &ModuleSnapshot) {
        if self.exp_off != 0 {
            return;
        }
        let hit = snap.scan_unique(SET_LEVEL_SIG);
        if hit == 0 {
            return;
        }
        let mut rel_buf = [0u8; 4];
        if !snap.read_at(hit + 0x2C, &mut rel_buf) {
            return;
        }
        let rel = i32::from_le_bytes(rel_buf);
        self.exp_off = ((hit as i64 + 0x30 + rel as i64) as usize).saturating_sub(self.base);
        log_write!(
            "upgrades: set-level fn +{:X}, EXP global +{:X}",
            hit - self.base,
            self.exp_off
        );
    }

    pub fn read_level(&self) -> Option<(i32, i32)> {
        if self.exp_off == 0 {
            return None;
        }
        let e = self.entity()?;
        let level: i32 = self.read_val(e + LEVEL_OFF)?;
        let exp: i32 = self.read_val(self.base + self.exp_off)?;
        if (1..=999).contains(&level) {
            Some((level, exp))
        } else {
            None
        }
    }

    pub fn max_level(&self) -> i32 {
        let Some(e) = self.entity() else {
            return 0;
        };
        let (Some(max_lv), Some(count)) = (
            self.read_val::<i32>(e + MAX_LEVEL_OFF),
            self.read_val::<i32>(e + LEVEL_TABLE_OFF + LEVEL_COUNT_OFF),
        ) else {
            return 0;
        };
        max_lv.min(count)
    }

    pub fn set_level(&mut self, level: i32) -> bool {
        if self.exp_off == 0 {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        }
        let Some(e) = self.resolve_entity_uncached() else {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        };
        let top = self.max_level();
        if !(1..=999).contains(&top) {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        }
        let lv = level.clamp(1, top);
        let entry = e + LEVEL_TABLE_OFF + LEVEL_ENTRIES_OFF + (lv as usize - 1) * LEVEL_ENTRY_SIZE;
        let (Some(exp), Some(hp_b), Some(hp_a)) = (
            self.read_val::<i32>(entry),
            self.read_val::<i32>(entry + 4),
            self.read_val::<i32>(e + MAX_HP_A_OFF),
        ) else {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        };
        if exp < 0 || hp_b <= 0 {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        }
        let max_hp = hp_a.saturating_add(hp_b);
        let ok = self.write_val(self.base + self.exp_off, &exp)
            && self.write_val(e + MAX_HP_B_OFF, &hp_b)
            && self.write_val(e + HEALTH_OFF, &max_hp)
            && self.write_val(e + HEALTH_MIRROR_OFF, &max_hp)
            && self.write_val(e + LEVEL_OFF, &lv);
        log_write!(
            "set level {lv}: exp {exp}, max HP {max_hp} - {}",
            if ok { "ok" } else { "FAILED" }
        );
        if !ok {
            self.last_error = "Write failed: level".to_string();
        }
        ok
    }

    pub fn read_inventory_block(&self, out: &mut Vec<u8>) -> bool {
        if self.process.is_null() || self.funds_ptr_off == 0 {
            return false;
        }
        let Some(money) = self.read_val::<usize>(self.base + self.funds_ptr_off) else {
            return false;
        };
        if money == 0 {
            return false;
        }
        out.resize(BLOCK_SIZE, 0);
        let mut got = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.process,
                (money + ITEMS_OFF) as *const c_void,
                out.as_mut_ptr() as *mut c_void,
                out.len(),
                &mut got,
            )
        };
        if ok == 0 || got != out.len() {
            return false;
        }
        for i in 0..ITEM_SLOTS {
            let base = i * ITEM_STRIDE;
            let status = u32::from_le_bytes(out[base + 4..base + 8].try_into().unwrap());
            let count = i32::from_le_bytes(out[base + 8..base + 12].try_into().unwrap());
            if (status != HELD && status != FREE) || !(-1..=99999).contains(&count) {
                return false;
            }
        }
        true
    }

    pub fn write_inventory_bytes(&mut self, offset: usize, data: &[u8]) -> bool {
        if offset.saturating_add(data.len()) > BLOCK_SIZE
            || self.process.is_null()
            || self.funds_ptr_off == 0
        {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        }
        let Some(money) = self.read_val::<usize>(self.base + self.funds_ptr_off) else {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        };
        if money == 0 {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        }
        let mut done = 0usize;
        let ok = unsafe {
            WriteProcessMemory(
                self.process,
                (money + ITEMS_OFF + offset) as *mut c_void,
                data.as_ptr() as *const c_void,
                data.len(),
                &mut done,
            )
        } != 0
            && done == data.len();
        if !ok {
            self.last_error = "Write failed: inventory".to_string();
            log_write!(
                "live inventory: write of {} bytes at +{:X} FAILED",
                data.len(),
                offset
            );
        }
        ok
    }

    pub fn set_funds_max(&mut self) -> bool {
        let Some(funds) = self.read_funds() else {
            self.last_error = "Money address unavailable".to_string();
            return false;
        };
        self.add_funds(FUNDS_MAX - funds)
    }
}
