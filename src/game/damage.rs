// Enemy damage multiplier and one-hit kill hooks.
//
// Enemy HP ([entity+0x858]) is decremented in two places:
//   robots:   sub [rdi+0x858], ebx                 (29 9F 58 08 00 00)
//   animals:  sub eax, edi ; comiss xmm2, xmm0     (2B C7 0F 2F D0)

use super::asm::Asm;
use super::mem::{
    alloc_near_address, clear_left_hook_at, in_rel32, jump_to, ModuleSnapshot, DEFAULT_CAVE_SIZE,
};
use super::Trainer;
use crate::log_write;

pub const ROBOTS_AOB: &str =
    "81 BF B8 05 00 00 07 B0 02 00 75 0A 85 DB 7E 06 29 9F 58 08 00 00 8B 87 58 08 00 00 8B 8F F8 BC 02 00";
pub const ROBOTS_SKIP: usize = 16;
pub const ROBOTS_LEFT_AOB: &str =
    "81 BF B8 05 00 00 07 B0 02 00 75 0A 85 DB 7E 06 E9 ?? ?? ?? ?? 90 8B 87 58 08 00 00 8B 8F F8 BC 02 00";

pub const ANIMALS_AOB: &str =
    "8B 86 58 08 00 00 0F 57 C0 F3 0F 10 96 E4 2B 00 00 2B C7 0F 2F D0 8B C8 89 86 58 08 00 00";
pub const ANIMALS_SKIP: usize = 17;
pub const ANIMALS_LEFT_AOB: &str =
    "8B 86 58 08 00 00 0F 57 C0 F3 0F 10 96 E4 2B 00 00 E9 ?? ?? ?? ?? 8B C8 89 86 58 08 00 00";

pub const ROBOTS_ORIG: &[u8] = &[0x29, 0x9F, 0x58, 0x08, 0x00, 0x00];
pub const ANIMALS_ORIG: &[u8] = &[0x2B, 0xC7, 0x0F, 0x2F, 0xD0];

pub const CAVE_SIZE: usize = DEFAULT_CAVE_SIZE;
pub const ROBOTS_CODE: usize = 0x10;
pub const ANIMALS_CODE: usize = 0x80;
pub const MAX_MULTIPLIER: i32 = 10;
pub const KILL_DAMAGE_ROBOTS: u32 = 999_999_999;
pub const KILL_DAMAGE_ANIMALS: u32 = 999_999_999;
pub const DAMAGE_STEPS: [i32; 6] = [1, 2, 3, 4, 5, 10];

#[derive(Debug, Default, Clone)]
pub struct DamageHook {
    pub site: usize,
    pub cave: usize,
    pub installed: bool,
}

#[derive(Debug, Clone)]
pub struct DamageState {
    pub resolved: bool,
    pub available: bool,
    pub installed: bool,
    pub kill: bool,
    pub multiplier: i32,
    pub mem: usize,
    pub robots: DamageHook,
    pub animals: DamageHook,
}

impl Default for DamageState {
    fn default() -> Self {
        Self {
            resolved: false,
            available: false,
            installed: false,
            kill: false,
            multiplier: 1,
            mem: 0,
            robots: DamageHook::default(),
            animals: DamageHook::default(),
        }
    }
}

pub fn emit_damage_cave(
    a: &mut Asm,
    mem: usize,
    is_robots: bool,
    kill_value: u32,
    orig: &[u8],
    back: usize,
) {
    let mult_lbl = a.label();
    let clamp_lbl = a.label();
    let store_lbl = a.label();
    let orig_lbl = a.label();

    // cmp dword ptr [rip+mode], -1 ; jne multLbl
    a.bytes(&[0x83, 0x3D]);
    a.rel_abs(mem, 1);
    a.bytes(&[0xFF]);
    a.bytes(&[0x0F, 0x85]);
    a.rel(mult_lbl);

    // mov <ebx|edi>, killValue ; jmp origLbl
    a.bytes(&[if is_robots { 0xBB } else { 0xBF }]);
    a.imm32(kill_value);
    a.bytes(&[0xE9]);
    a.rel(orig_lbl);

    // Only multiply positive hits (leave zero / negative sentinel values untouched).
    a.bind(mult_lbl);
    a.bytes(&[0x85, if is_robots { 0xDB } else { 0xFF }]); // test ebx,ebx / test edi,edi
    a.bytes(&[0x0F, 0x8E]);
    a.rel(orig_lbl);

    // Unsigned 32x32->64 multiply with signed INT_MAX saturation (preserves rax/rdx).
    a.bytes(&[0x50, 0x52]); // push rax ; push rdx
    a.bytes(&[0x89, if is_robots { 0xD8 } else { 0xF8 }]); // mov eax, ebx / edi
    a.bytes(&[0xF7, 0x25]);
    a.rel_abs(mem, 0); // mul dword ptr [rip+mode]
    a.bytes(&[0x85, 0xD2]); // test edx, edx
    a.bytes(&[0x0F, 0x85]);
    a.rel(clamp_lbl); // overflowed 32 bits
    a.bytes(&[0x85, 0xC0]); // test eax, eax
    a.bytes(&[0x0F, 0x89]);
    a.rel(store_lbl); // signed positive fits
    a.bind(clamp_lbl);
    a.bytes(&[0xB8]);
    a.imm32(0x7FFF_FFFF);
    a.bind(store_lbl);
    a.bytes(&[0x89, if is_robots { 0xC3 } else { 0xC7 }]); // mov ebx,eax / mov edi,eax
    a.bytes(&[0x5A, 0x58]); // pop rdx ; pop rax

    a.bind(orig_lbl);
    a.bytes(orig);
    a.bytes(&[0xE9]);
    a.rel_abs(back, 0);
}

impl Trainer {
    pub fn damage_available(&self) -> bool {
        self.damage.available
    }

    pub fn damage_multiplier(&self) -> i32 {
        self.damage.multiplier
    }

    pub fn one_hit_kill(&self) -> bool {
        self.damage.kill
    }

    pub(super) fn resolve_damage(&mut self, snap: &ModuleSnapshot) {
        if self.damage.resolved {
            return;
        }
        let proc = self.process;
        let base = self.base;

        if self.damage.robots.site == 0 {
            let hit = snap.scan_unique(ROBOTS_AOB);
            if hit != 0 && self.matches_bytes(hit + ROBOTS_SKIP, ROBOTS_ORIG) {
                self.damage.robots.site = hit + ROBOTS_SKIP;
            } else {
                let left = snap.scan_unique(ROBOTS_LEFT_AOB);
                if left != 0
                    && clear_left_hook_at(
                        proc,
                        base,
                        left + ROBOTS_SKIP,
                        ROBOTS_ORIG,
                        CAVE_SIZE,
                        ROBOTS_CODE,
                        0,
                        &mut self.damage.mem,
                    )
                {
                    self.damage.robots.site = left + ROBOTS_SKIP;
                }
            }
        }

        if self.damage.animals.site == 0 {
            let hit = snap.scan_unique(ANIMALS_AOB);
            if hit != 0 && self.matches_bytes(hit + ANIMALS_SKIP, ANIMALS_ORIG) {
                self.damage.animals.site = hit + ANIMALS_SKIP;
            } else {
                let left = snap.scan_unique(ANIMALS_LEFT_AOB);
                if left != 0
                    && clear_left_hook_at(
                        proc,
                        base,
                        left + ANIMALS_SKIP,
                        ANIMALS_ORIG,
                        CAVE_SIZE,
                        ANIMALS_CODE,
                        0,
                        &mut self.damage.mem,
                    )
                {
                    self.damage.animals.site = left + ANIMALS_SKIP;
                }
            }
        }

        self.damage.available = self.damage.robots.site != 0 || self.damage.animals.site != 0;
        self.damage.resolved = self.damage.robots.site != 0 && self.damage.animals.site != 0;
    }

    fn mode_word(&self) -> i32 {
        if self.damage.kill {
            -1
        } else {
            self.damage.multiplier.max(1)
        }
    }

    fn install_damage(&mut self) -> bool {
        if self.damage.mem == 0 {
            let hook_site = if self.damage.robots.site != 0 {
                self.damage.robots.site
            } else {
                self.damage.animals.site
            };
            self.damage.mem = alloc_near_address(self.process, hook_site, CAVE_SIZE);
            if self.damage.mem == 0 {
                self.last_error = "Could not allocate code cave near target".to_string();
                return false;
            }
        }
        let mem = self.damage.mem;

        if self.damage.robots.site != 0
            && (!in_rel32(self.damage.robots.site, mem + ROBOTS_CODE)
                || !in_rel32(mem + ROBOTS_CODE, self.damage.robots.site))
        {
            self.last_error = "Could not allocate code cave near target".to_string();
            return false;
        }
        if self.damage.animals.site != 0
            && (!in_rel32(self.damage.animals.site, mem + ANIMALS_CODE)
                || !in_rel32(mem + ANIMALS_CODE, self.damage.animals.site))
        {
            self.last_error = "Could not allocate code cave near target".to_string();
            return false;
        }

        if !self.write_val(mem, &self.mode_word()) {
            self.last_error = "Write failed: damage mode".to_string();
            return false;
        }

        // 1) Write every stub first so no jump lands in incomplete code.
        if self.damage.robots.site != 0 && !self.damage.robots.installed {
            let code = mem + ROBOTS_CODE;
            let mut a = Asm::new(code);
            emit_damage_cave(
                &mut a,
                mem,
                true,
                KILL_DAMAGE_ROBOTS,
                ROBOTS_ORIG,
                self.damage.robots.site + ROBOTS_ORIG.len(),
            );
            if !a.finish() || a.b.len() > (ANIMALS_CODE - ROBOTS_CODE) || !self.write_exec(code, &a.b) {
                self.last_error = "Write failed: damage cave".to_string();
                return false;
            }
            self.damage.robots.cave = code;
        }
        if self.damage.animals.site != 0 && !self.damage.animals.installed {
            let code = mem + ANIMALS_CODE;
            let mut a = Asm::new(code);
            emit_damage_cave(
                &mut a,
                mem,
                false,
                KILL_DAMAGE_ANIMALS,
                ANIMALS_ORIG,
                self.damage.animals.site + ANIMALS_ORIG.len(),
            );
            if !a.finish() || a.b.len() > (CAVE_SIZE - ANIMALS_CODE) || !self.write_exec(code, &a.b) {
                self.last_error = "Write failed: damage cave".to_string();
                return false;
            }
            self.damage.animals.cave = code;
        }

        // 2) Publish jumps; on failure rollback unconditionally.
        if self.damage.robots.site != 0 && !self.damage.robots.installed {
            let j = jump_to(self.damage.robots.site, mem + ROBOTS_CODE, ROBOTS_ORIG.len());
            if !self.write_exec(self.damage.robots.site, &j) {
                self.uninstall_damage();
                self.last_error = "Write failed: damage".to_string();
                return false;
            }
            self.damage.robots.installed = true;
        }
        if self.damage.animals.site != 0 && !self.damage.animals.installed {
            let j = jump_to(self.damage.animals.site, mem + ANIMALS_CODE, ANIMALS_ORIG.len());
            if !self.write_exec(self.damage.animals.site, &j) {
                self.uninstall_damage();
                self.last_error = "Write failed: damage".to_string();
                return false;
            }
            self.damage.animals.installed = true;
        }
        self.damage.installed = self.damage.robots.installed || self.damage.animals.installed;
        true
    }

    pub(super) fn uninstall_damage(&mut self) -> bool {
        let mut ok = true;
        if self.damage.robots.site != 0 {
            if !self.matches_bytes(self.damage.robots.site, ROBOTS_ORIG) {
                self.write_exec(self.damage.robots.site, ROBOTS_ORIG);
            }
            if self.matches_bytes(self.damage.robots.site, ROBOTS_ORIG) {
                self.damage.robots.installed = false;
            } else {
                ok = false;
            }
        }
        if self.damage.animals.site != 0 {
            if !self.matches_bytes(self.damage.animals.site, ANIMALS_ORIG) {
                self.write_exec(self.damage.animals.site, ANIMALS_ORIG);
            }
            if self.matches_bytes(self.damage.animals.site, ANIMALS_ORIG) {
                self.damage.animals.installed = false;
            } else {
                ok = false;
            }
        }
        if self.damage.mem != 0 {
            self.write_val(self.damage.mem, &1i32);
        }
        self.damage.installed = self.damage.robots.installed || self.damage.animals.installed;
        if !ok {
            self.last_error = "Write failed: damage restore".to_string();
        }
        ok
    }

    fn apply_damage_state(&mut self) -> bool {
        if self.damage.multiplier <= 1 && !self.damage.kill {
            if self.damage.installed {
                return self.uninstall_damage();
            }
            return true;
        }
        if !self.damage.available {
            self.last_error = "Damage hook not found in this build".to_string();
            return false;
        }
        let complete = (self.damage.robots.site == 0 || self.damage.robots.installed)
            && (self.damage.animals.site == 0 || self.damage.animals.installed);
        if !complete {
            return self.install_damage();
        }
        if !self.write_val(self.damage.mem, &self.mode_word()) {
            self.last_error = "Write failed: damage mode".to_string();
            return false;
        }
        true
    }

    pub fn set_damage_multiplier(&mut self, m: i32) -> bool {
        log_write!("damage x{m}");
        if self.process.is_null() {
            return false;
        }
        let prev_mult = self.damage.multiplier;
        let prev_kill = self.damage.kill;
        self.damage.multiplier = m.clamp(1, MAX_MULTIPLIER);
        if self.damage.multiplier > 1 {
            self.damage.kill = false;
        }
        if self.apply_damage_state() {
            return true;
        }
        self.damage.multiplier = prev_mult;
        self.damage.kill = prev_kill;
        false
    }

    pub fn set_one_hit_kill(&mut self, on: bool) -> bool {
        log_write!("one-hit kill {}", if on { "on" } else { "off" });
        if self.process.is_null() {
            return false;
        }
        let prev_kill = self.damage.kill;
        let prev_mult = self.damage.multiplier;
        self.damage.kill = on;
        if on {
            self.damage.multiplier = 1;
        }
        if self.apply_damage_state() {
            return true;
        }
        self.damage.kill = prev_kill;
        self.damage.multiplier = prev_mult;
        false
    }
}
