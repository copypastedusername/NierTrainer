// Extended features: TimeMgr::update game speed hook, Pod levels (Lv. 1..4), and Plug-in Chip capacity (40 -> 128).

use super::asm::Asm;
use super::mem::{
    alloc_near_address, clear_left_hook_at, in_rel32, jump_to, rel32_at, ModuleSnapshot,
    DEFAULT_CAVE_SIZE,
};
use super::Trainer;
use crate::inventory::{chip_cap_from_bits, CHIP_CAPACITY_AT, CHIP_CAPACITY_MAX_BITS};
use crate::log_write;

pub const TIME_UPDATE_SIG: &str =
    "F3 0F 10 91 B0 00 00 00 F3 0F 10 41 68 F3 0F 11 41 70 F3 0F 59 D0 0F 28 CA F3 0F 59 49 6C F3 0F 11 49 74";
pub const TIME_UPDATE_LEFT_SIG: &str =
    "E9 ?? ?? ?? ?? 90 90 90 F3 0F 10 41 68 F3 0F 11 41 70 F3 0F 59 D0 0F 28 CA F3 0F 59 49 6C F3 0F 11 49 74";
pub const TIME_UPDATE_ORIG: &[u8] = &[0xF3, 0x0F, 0x10, 0x91, 0xB0, 0x00, 0x00, 0x00];

pub const TIME_GET_DT_SIG: &str =
    "48 8B 01 48 85 C0 75 1E 48 8B 05 ?? ?? ?? ?? 48 85 C0 75 09 F3 0F 10 05 ?? ?? ?? ?? C3 F3 0F 10 80 A4 00 00 00";

pub const POD_LEVELS_CHECK_SIG: &str =
    "83 3D ?? ?? ?? ?? 04 75 ?? 83 3D ?? ?? ?? ?? 04 75 ?? 83 3D ?? ?? ?? ?? 04 75 ?? B9 1D 00 00 00";

pub const CHIP_CAP_BITMASK_REF_SIG: &str =
    "8B 80 4C 1F 00 00 44 0F A3 C0 73 E8 B8 01 00 00 00 C3";

pub const CAVE_SIZE: usize = DEFAULT_CAVE_SIZE;
pub const TIME_CODE_OFFSET: usize = 0x10;
const MIN_TIME_SCALE: f32 = 0.1;
const MAX_TIME_SCALE: f32 = 5.0;

#[derive(Debug, Clone)]
pub struct TimeScaleState {
    pub site: usize,
    pub ptr_global_off: usize,
    pub mem: usize,
    pub installed: bool,
    pub value: f32,
}

impl Default for TimeScaleState {
    fn default() -> Self {
        Self {
            site: 0,
            ptr_global_off: 0,
            mem: 0,
            installed: false,
            value: 1.0,
        }
    }
}

pub fn emit_time_scale_cave(a: &mut Asm, mem: usize, site: usize) {
    a.bytes(TIME_UPDATE_ORIG); // movss xmm2, [rcx+0xB0]
    a.bytes(&[0xF3, 0x0F, 0x59, 0x15]);
    a.rel_abs(mem, 0); // mulss xmm2, [rip+speed]
    a.bytes(&[0xE9]);
    a.rel_abs(site + TIME_UPDATE_ORIG.len(), 0); // jmp site+8
}

impl Trainer {
    pub fn time_scale_available(&self) -> bool {
        self.time_scale.site != 0
    }

    pub fn time_scale(&self) -> f32 {
        self.time_scale.value
    }

    pub fn pod_levels_available(&self) -> bool {
        self.pod_levels_off[0] != 0 && self.pod_levels_off[1] != 0 && self.pod_levels_off[2] != 0
    }

    pub fn chip_capacity_available(&self) -> bool {
        self.chip_cap_ref_found && self.funds_ptr_off != 0
    }

    pub(super) fn resolve_extras(&mut self, snap: &ModuleSnapshot) {
        if self.time_scale.site == 0 {
            let hit = snap.scan_unique(TIME_UPDATE_SIG);
            if hit != 0 && self.matches_bytes(hit, TIME_UPDATE_ORIG) {
                self.time_scale.site = hit;
            } else {
                let left = snap.scan_unique(TIME_UPDATE_LEFT_SIG);
                if left != 0
                    && clear_left_hook_at(
                        self.process,
                        self.base,
                        left,
                        TIME_UPDATE_ORIG,
                        CAVE_SIZE,
                        TIME_CODE_OFFSET,
                        16,
                        &mut self.time_scale.mem,
                    )
                {
                    self.time_scale.site = left;
                }
            }
        }

        if self.time_scale.ptr_global_off == 0 {
            let hit = snap.scan_unique(TIME_GET_DT_SIG);
            if hit != 0 {
                let mov_addr = hit + 8;
                let mut rel_buf = [0u8; 4];
                if snap.read_at(mov_addr + 3, &mut rel_buf) {
                    let rel = i32::from_le_bytes(rel_buf);
                    self.time_scale.ptr_global_off =
                        ((mov_addr as i64 + 7 + rel as i64) as usize).saturating_sub(self.base);
                }
            }
        }

        if !self.pod_levels_available() {
            let hit = snap.scan_unique(POD_LEVELS_CHECK_SIG);
            if hit != 0 {
                let mut code = [0u8; 27];
                if snap.read_at(hit, &mut code) {
                    let p_a = (hit as i64 + 7 + rel32_at(&code, 2) as i64) as usize;
                    let p_b = (hit as i64 + 16 + rel32_at(&code, 11) as i64) as usize;
                    let p_c = (hit as i64 + 25 + rel32_at(&code, 20) as i64) as usize;
                    let end = self.base.saturating_add(self.size);
                    if p_a > self.base
                        && p_b > self.base
                        && p_c > self.base
                        && p_a < end
                        && p_b < end
                        && p_c < end
                    {
                        self.pod_levels_off = [p_a - self.base, p_b - self.base, p_c - self.base];
                    }
                }
            }
        }

        if !self.chip_cap_ref_found && snap.scan_unique(CHIP_CAP_BITMASK_REF_SIG) != 0 {
            self.chip_cap_ref_found = true;
        }
    }

    fn install_time_scale(&mut self) -> bool {
        if self.time_scale.installed {
            return true;
        }
        if self.time_scale.site == 0 {
            self.last_error = "Not found in this game build".to_string();
            return false;
        }
        if self.time_scale.mem == 0 {
            self.time_scale.mem = alloc_near_address(self.process, self.time_scale.site, CAVE_SIZE);
            if self.time_scale.mem == 0 {
                self.last_error = "Could not allocate code cave near target".to_string();
                return false;
            }
        }
        let mem = self.time_scale.mem;
        let code_addr = mem + TIME_CODE_OFFSET;
        if !in_rel32(self.time_scale.site, code_addr) || !in_rel32(code_addr, self.time_scale.site) {
            self.last_error = "Could not allocate code cave near target".to_string();
            return false;
        }
        if !self.write_val(mem, &self.time_scale.value) {
            self.last_error = "Write failed: time scale".to_string();
            return false;
        }
        let mut a = Asm::new(code_addr);
        emit_time_scale_cave(&mut a, mem, self.time_scale.site);
        if !a.finish() || a.b.len() > CAVE_SIZE - TIME_CODE_OFFSET {
            self.last_error = "Write failed: time scale cave".to_string();
            return false;
        }
        let j = jump_to(self.time_scale.site, code_addr, TIME_UPDATE_ORIG.len());
        if !self.write_exec(code_addr, &a.b) || !self.write_exec(self.time_scale.site, &j) {
            self.last_error = "Write failed: time scale".to_string();
            return false;
        }
        self.time_scale.installed = true;
        true
    }

    pub(super) fn uninstall_time_scale(&mut self) -> bool {
        let mut ok = true;
        if self.time_scale.mem != 0 {
            self.write_val(self.time_scale.mem, &1.0f32);
        }
        if self.time_scale.site != 0 {
            if !self.matches_bytes(self.time_scale.site, TIME_UPDATE_ORIG) {
                self.write_exec(self.time_scale.site, TIME_UPDATE_ORIG);
            }
            if self.matches_bytes(self.time_scale.site, TIME_UPDATE_ORIG) {
                self.time_scale.installed = false;
            } else {
                ok = false;
            }
        }
        self.time_scale.value = 1.0;
        if !ok {
            self.last_error = "Write failed: time scale restore".to_string();
        }
        ok
    }

    pub fn set_time_scale(&mut self, scale: f32) -> bool {
        if self.process.is_null() || self.time_scale.site == 0 {
            self.last_error = "Not found in this game build".to_string();
            return false;
        }
        if !scale.is_finite() {
            return false;
        }
        let clamped = scale.clamp(MIN_TIME_SCALE, MAX_TIME_SCALE);
        if (clamped - 1.0).abs() < 0.001 {
            let ok = self.uninstall_time_scale();
            log_write!("time scale 1.00x ({})", if ok { "ok" } else { "FAILED" });
            return ok;
        }
        let prev = self.time_scale.value;
        self.time_scale.value = clamped;
        if !self.time_scale.installed {
            if !self.install_time_scale() {
                self.time_scale.value = prev;
                return false;
            }
        } else if !self.write_val(self.time_scale.mem, &clamped) {
            self.time_scale.value = prev;
            self.last_error = "Write failed: time scale".to_string();
            return false;
        }
        log_write!("time scale {clamped:.2}x");
        true
    }

    pub fn read_pod_level(&self, pod_idx: usize) -> Option<i32> {
        if pod_idx >= 3 || self.process.is_null() || self.pod_levels_off[pod_idx] == 0 {
            return None;
        }
        let lv: i32 = self.read_val(self.base + self.pod_levels_off[pod_idx])?;
        if (0..=4).contains(&lv) { Some(lv) } else { None }
    }

    pub fn set_pod_level(&mut self, pod_idx: usize, level: i32) -> bool {
        if pod_idx >= 3 || self.process.is_null() || self.pod_levels_off[pod_idx] == 0 {
            self.last_error = "Not found in this game build".to_string();
            return false;
        }
        let clamped = level.clamp(1, 4);
        let ok = self.write_val(self.base + self.pod_levels_off[pod_idx], &clamped);
        if !ok {
            self.last_error = "Write failed: pod level".to_string();
        }
        log_write!(
            "pod {} level -> {clamped} ({})",
            (b'A' + pod_idx as u8) as char,
            if ok { "ok" } else { "FAILED" }
        );
        ok
    }

    pub fn read_chip_capacity(&self) -> Option<(u32, i32)> {
        if self.process.is_null() || self.funds_ptr_off == 0 || !self.chip_cap_ref_found {
            return None;
        }
        let money: usize = self.read_val(self.base + self.funds_ptr_off)?;
        if money == 0 {
            return None;
        }
        let bits: u32 = self.read_val(money + 4 + CHIP_CAPACITY_AT)?;
        Some((bits, chip_cap_from_bits(bits)))
    }

    pub fn unlock_max_chip_capacity(&mut self) -> bool {
        if self.process.is_null() || self.funds_ptr_off == 0 || !self.chip_cap_ref_found {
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
        let Some(cur) = self.read_val::<u32>(money + 4 + CHIP_CAPACITY_AT) else {
            self.last_error = "Write failed: chip capacity".to_string();
            return false;
        };
        let next = cur | CHIP_CAPACITY_MAX_BITS;
        let ok = next == cur || self.write_val(money + 4 + CHIP_CAPACITY_AT, &next);
        if !ok {
            self.last_error = "Write failed: chip capacity".to_string();
        }
        log_write!(
            "chip capacity 0x{cur:X} -> 0x{next:X} ({} slots) - {}",
            chip_cap_from_bits(next),
            if ok { "ok" } else { "FAILED" }
        );
        ok
    }
}
