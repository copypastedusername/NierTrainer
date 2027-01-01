// Trial skip for arena trials (ColosseumAction) and per-frame kill-everything pass.

use std::ffi::c_void;

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;

use super::asm::Asm;
use super::mem::{
    alloc_near_address, clear_left_hook_at, in_rel32, jump_to, pattern, rel32_at, ModuleSnapshot,
    DEFAULT_CAVE_SIZE,
};
use super::Trainer;
use crate::log_write;

pub const HOOK_SIG: &str = "48 8B F9 45 33 FF 44 89 7D ?? 8B 41 48 FF C8 83 F8 0A";
pub const HOOK_ORIG: &[u8] = &[0x48, 0x8B, 0xF9, 0x45, 0x33, 0xFF];
pub const DIE_SIG: &str =
    "48 8D 4B 08 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? 48 85 C0 74 ?? 48 8B 10 48 8B C8 FF 92 50 05 00 00";
pub const KILL_FN_SIG: &str =
    "40 53 48 83 EC 30 BA A9 00 00 00 48 8B D9 E8 ?? ?? ?? ?? 85 C0 C7 44 24 20 00 00 00 00";
pub const RESOLVER_SIG: &str =
    "8B 11 85 D2 74 35 8B C2 C1 F8 08 0F B7 C8 3B 0D ?? ?? ?? ?? 73 25 48 C1 E1 04 48 03 0D";
pub const PUMP_SIG: &str =
    "48 89 6C 24 18 56 48 83 EC 50 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 44 24 48 83 3D ?? ?? ?? ?? 00 41 8B F0";
pub const PUMP_ORIG: &[u8] = &[0x48, 0x89, 0x6C, 0x24, 0x18];

pub const HOOK_LEFT_SIG: &str = "E9 ?? ?? ?? ?? 90 44 89 7D ?? 8B 41 48 FF C8 83 F8 0A";
pub const PUMP_LEFT_SIG: &str =
    "E9 ?? ?? ?? ?? 56 48 83 EC 50 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 44 24 48 83 3D ?? ?? ?? ?? 00 41 8B F0";

pub const CLASS_CAST_SIG: &str =
    "40 53 48 83 EC 20 48 8B D9 48 85 C9 74 26 48 8B 01 FF 50 18 48 8B C8 48 8D 15 ?? ?? ?? ?? E8";
const CLASS_INFO_NAME: usize = 0x28;

pub const CAVE_SIZE: usize = DEFAULT_CAVE_SIZE;
pub const CODE_OFFSET: usize = 0x10;
const TRIAL_REQUEST_TTL: f32 = 1.0;
const TRIAL_AUTO_PERIOD: f32 = 0.5;

#[derive(Debug, Default, Clone)]
pub struct TrialState {
    pub resolved_arena: bool,
    pub resolved_pump: bool,
    pub resolved_animal_cast: bool,
    pub installed: bool,
    pub auto_skip: bool,
    pub hook_site: usize,
    pub mem: usize,
    pub resolve_fn: usize,
    pub cast_fn: usize,
    pub is_action_fn: usize,
    pub bound_global: usize,
    pub table_global: usize,
    pub pending_sec: f32,
    pub auto_timer: f32,
    pub pump_site: usize,
    pub field_mem: usize,
    pub animal_cast_fn: usize,
    pub field_installed: bool,
    pub field_pending_sec: f32,
}

pub fn emit_kill_pass(
    a: &mut Asm,
    bound_global: usize,
    table_global: usize,
    resolve_fn: usize,
    cast_fn: usize,
    is_action_fn: usize,
    skip_player: impl FnOnce(&mut Asm),
    animal_cast: usize,
) {
    let loop_lbl = a.label();
    let next_lbl = a.label();
    let done_lbl = a.label();
    let animal_lbl = a.label();

    a.bytes(&[
        0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x53, 0x56, 0x55,
    ]);
    a.bytes(&[0x48, 0x89, 0xE5]);
    a.bytes(&[0x48, 0x83, 0xE4, 0xF0]);
    a.bytes(&[0x48, 0x81, 0xEC]);
    a.imm32(0x90);
    for i in 0..6u8 {
        a.bytes(&[0xF3, 0x0F, 0x7F, 0x44 | (i << 3), 0x24, 0x28 + i * 16]);
    }
    a.bytes(&[0x31, 0xDB]);
    a.bind(loop_lbl);
    a.bytes(&[0x48, 0xB8]);
    a.imm64(bound_global as u64);
    a.bytes(&[0x3B, 0x18]);
    a.bytes(&[0x0F, 0x83]);
    a.rel(done_lbl);
    a.bytes(&[0x48, 0xB8]);
    a.imm64(table_global as u64);
    a.bytes(&[0x48, 0x8B, 0x08]);
    a.bytes(&[0x48, 0x85, 0xC9]);
    a.bytes(&[0x0F, 0x84]);
    a.rel(done_lbl);
    a.bytes(&[0x89, 0xD8, 0x48, 0xC1, 0xE0, 0x04, 0x48, 0x01, 0xC1]);
    a.bytes(&[0x8B, 0x01]);
    a.bytes(&[0x85, 0xC0]);
    a.bytes(&[0x0F, 0x84]);
    a.rel(next_lbl);
    skip_player(a);
    a.bytes(&[0x0F, 0x84]);
    a.rel(next_lbl);
    a.bytes(&[0xC1, 0xE8, 0x08, 0x0F, 0xB7, 0xC0, 0x39, 0xD8]);
    a.bytes(&[0x0F, 0x85]);
    a.rel(next_lbl);
    a.call_abs(resolve_fn);
    a.bytes(&[0x48, 0x85, 0xC0]);
    a.bytes(&[0x0F, 0x84]);
    a.rel(next_lbl);
    a.bytes(&[0x48, 0x89, 0xC6]);
    a.bytes(&[0x48, 0x89, 0xC1]);
    a.call_abs(cast_fn);
    a.bytes(&[0x48, 0x85, 0xC0]);
    a.bytes(&[0x0F, 0x84]);
    a.rel(if animal_cast != 0 { animal_lbl } else { next_lbl });
    a.bytes(&[0x48, 0x89, 0xC6]);
    a.bytes(&[0x48, 0x89, 0xF1, 0xBA]);
    a.imm32(0xA9);
    a.call_abs(is_action_fn);
    a.bytes(&[0x85, 0xC0]);
    a.bytes(&[0x0F, 0x85]);
    a.rel(next_lbl);
    a.bytes(&[0x48, 0x89, 0xF1, 0xBA]);
    a.imm32(0xAC);
    a.call_abs(is_action_fn);
    a.bytes(&[0x85, 0xC0]);
    a.bytes(&[0x0F, 0x85]);
    a.rel(next_lbl);
    a.bytes(&[0x48, 0x89, 0xF1, 0x48, 0x8B, 0x06, 0xFF, 0x90]);
    a.imm32(0x550);
    a.bytes(&[0xE9]);
    a.rel(next_lbl);

    a.bind(animal_lbl);
    if animal_cast != 0 {
        a.bytes(&[0x48, 0x8B, 0x4E, 0x60]);
        a.bytes(&[0x48, 0x85, 0xC9]);
        a.bytes(&[0x0F, 0x84]);
        a.rel(next_lbl);
        a.call_abs(animal_cast);
        a.bytes(&[0x48, 0x85, 0xC0]);
        a.bytes(&[0x0F, 0x84]);
        a.rel(next_lbl);
        a.bytes(&[0x48, 0x89, 0xC6]);
        a.bytes(&[0x8B, 0x86]);
        a.imm32(0x670);
        a.bytes(&[0x83, 0xF8, 0x0F]);
        a.bytes(&[0x0F, 0x84]);
        a.rel(next_lbl);
        a.bytes(&[0x83, 0xE8, 0x13, 0x83, 0xF8, 0x02]);
        a.bytes(&[0x0F, 0x86]);
        a.rel(next_lbl);
        a.bytes(&[0xC7, 0x86]);
        a.imm32(0x858);
        a.imm32(0);
        a.bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20]);
        a.imm32(0);
        a.bytes(&[0x48, 0x89, 0xF1, 0xBA]);
        a.imm32(0x13);
        a.bytes(&[0x45, 0x31, 0xC0, 0x45, 0x31, 0xC9]);
        a.bytes(&[0x48, 0x8B, 0x06, 0xFF, 0x90]);
        a.imm32(0x90);
    }

    a.bind(next_lbl);
    a.bytes(&[0xFF, 0xC3, 0xE9]);
    a.rel(loop_lbl);

    a.bind(done_lbl);
    for i in 0..6u8 {
        a.bytes(&[0xF3, 0x0F, 0x6F, 0x44 | (i << 3), 0x24, 0x28 + i * 16]);
    }
    a.bytes(&[0x48, 0x89, 0xEC]);
    a.bytes(&[
        0x5D, 0x5E, 0x5B, 0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58,
    ]);
}

impl Trainer {
    pub fn trial_available(&self) -> bool {
        self.trial.resolved_arena
    }

    pub fn auto_trial(&self) -> bool {
        self.trial.auto_skip
    }

    pub fn kill_all_available(&self) -> bool {
        self.trial.resolved_arena && self.trial.resolved_pump && self.player_handle_off != 0
    }

    pub(super) fn resolve_trial(&mut self, snap: &ModuleSnapshot) {
        if !self.trial.resolved_arena {
            let mut hook = snap.scan_unique(HOOK_SIG);
            let die = snap.scan_unique(DIE_SIG);
            let kill = snap.scan_unique(KILL_FN_SIG);
            let res = snap.scan_unique(RESOLVER_SIG);
            let mut hook_left = false;
            if hook == 0 {
                hook = snap.scan_unique(HOOK_LEFT_SIG);
                hook_left = hook != 0;
            }
            if hook != 0
                && die != 0
                && kill != 0
                && res != 0
                && (hook_left || self.matches_bytes(hook, HOOK_ORIG))
            {
                let clean_ok = !hook_left
                    || clear_left_hook_at(
                        self.process,
                        self.base,
                        hook,
                        HOOK_ORIG,
                        CAVE_SIZE,
                        CODE_OFFSET,
                        0,
                        &mut self.trial.mem,
                    );
                let mut d = [0u8; 0x24];
                let mut k = [0u8; 0x14];
                let mut r = [0u8; 0x21];
                if clean_ok
                    && snap.read_at(die, &mut d)
                    && snap.read_at(kill, &mut k)
                    && snap.read_at(res, &mut r)
                {
                    let resolve_fn = (die as i64 + 9 + rel32_at(&d, 5) as i64) as usize;
                    if resolve_fn == res {
                        self.trial.hook_site = hook;
                        self.trial.resolve_fn = resolve_fn;
                        self.trial.cast_fn = (die as i64 + 17 + rel32_at(&d, 13) as i64) as usize;
                        self.trial.is_action_fn =
                            (kill as i64 + 19 + rel32_at(&k, 15) as i64) as usize;
                        self.trial.bound_global =
                            (res as i64 + 0x14 + rel32_at(&r, 0x10) as i64) as usize;
                        self.trial.table_global =
                            (res as i64 + 0x21 + rel32_at(&r, 0x1D) as i64) as usize;
                        self.trial.resolved_arena = true;
                    }
                }
            }
        }

        if !self.trial.resolved_animal_cast {
            for cast in snap.scan(&pattern(CLASS_CAST_SIG), 64) {
                let mut c = [0u8; 0x1E];
                if !snap.read_at(cast, &mut c) {
                    continue;
                }
                let info = (cast as i64 + 0x1E + rel32_at(&c, 0x1A) as i64) as usize;
                let Some(name_ptr) = self.read_val::<usize>(info + CLASS_INFO_NAME) else {
                    continue;
                };
                if name_ptr == 0 {
                    continue;
                }
                let mut name = [0u8; 9];
                let mut n = 0usize;
                let ok = unsafe {
                    ReadProcessMemory(
                        self.process,
                        name_ptr as *const c_void,
                        name.as_mut_ptr() as *mut c_void,
                        name.len(),
                        &mut n,
                    )
                };
                if ok != 0 && n == name.len() && &name == b"BaAnimal\0" {
                    self.trial.animal_cast_fn = cast;
                    self.trial.resolved_animal_cast = true;
                    break;
                }
            }
        }

        if !self.trial.resolved_pump {
            let pump = snap.scan_unique(PUMP_SIG);
            if pump != 0 && self.matches_bytes(pump, PUMP_ORIG) {
                self.trial.pump_site = pump;
                self.trial.resolved_pump = true;
            } else {
                let left = snap.scan_unique(PUMP_LEFT_SIG);
                if left != 0
                    && clear_left_hook_at(
                        self.process,
                        self.base,
                        left,
                        PUMP_ORIG,
                        CAVE_SIZE,
                        CODE_OFFSET,
                        0,
                        &mut self.trial.field_mem,
                    )
                {
                    self.trial.pump_site = left;
                    self.trial.resolved_pump = true;
                }
            }
        }
    }

    fn install_field_kill(&mut self) -> bool {
        if self.trial.field_installed {
            return true;
        }
        if !self.kill_all_available() {
            self.last_error = "Not found in this game build".to_string();
            return false;
        }
        if self.trial.field_mem == 0 {
            self.trial.field_mem = alloc_near_address(self.process, self.trial.pump_site, CAVE_SIZE);
            if self.trial.field_mem == 0 {
                self.last_error = "Could not allocate code cave near target".to_string();
                return false;
            }
        }
        let mem = self.trial.field_mem;
        let c = mem + CODE_OFFSET;
        let handle = self.base + self.player_handle_off;
        if !in_rel32(self.trial.pump_site, c) || !in_rel32(c, self.trial.pump_site) {
            self.last_error = "Could not allocate code cave near target".to_string();
            return false;
        }

        let mut a = Asm::new(c);
        let tail = a.label();
        a.bytes(&[0x48, 0xB8]);
        a.imm64(handle as u64); // mov rax, &controlled handle
        a.bytes(&[0x83, 0x38, 0x00, 0x0F, 0x84]);
        a.rel(tail); // cmp dword [rax], 0 ; je tail
        a.bytes(&[0xF0, 0x0F, 0xBA, 0x35]);
        a.rel_abs(mem, 1);
        a.bytes(&[0x00]); // lock btr dword [rip+request], 0
        a.bytes(&[0x0F, 0x83]);
        a.rel(tail); // jnc tail
        emit_kill_pass(
            &mut a,
            self.trial.bound_global,
            self.trial.table_global,
            self.trial.resolve_fn,
            self.trial.cast_fn,
            self.trial.is_action_fn,
            |a| {
                a.bytes(&[0x48, 0xBA]);
                a.imm64(handle as u64); // mov rdx, &controlled handle
                a.bytes(&[0x3B, 0x02]); // cmp eax, [rdx]
            },
            self.trial.animal_cast_fn,
        );
        a.bind(tail);
        a.bytes(PUMP_ORIG);
        a.bytes(&[0xE9]);
        a.rel_abs(self.trial.pump_site + PUMP_ORIG.len(), 0);

        if !a.finish() || a.b.len() > CAVE_SIZE - CODE_OFFSET {
            self.last_error = "Write failed: kill all cave".to_string();
            return false;
        }
        let j = jump_to(self.trial.pump_site, c, PUMP_ORIG.len());
        if !self.write_val(mem, &0i32)
            || !self.write_exec(c, &a.b)
            || !self.write_exec(self.trial.pump_site, &j)
        {
            self.last_error = "Write failed: kill all".to_string();
            return false;
        }
        self.trial.field_installed = true;
        true
    }

    fn install_trial(&mut self) -> bool {
        if self.trial.installed {
            return true;
        }
        if !self.trial.resolved_arena {
            self.last_error = "Not found in this game build".to_string();
            return false;
        }
        if self.trial.mem == 0 {
            self.trial.mem = alloc_near_address(self.process, self.trial.hook_site, CAVE_SIZE);
            if self.trial.mem == 0 {
                self.last_error = "Could not allocate code cave near target".to_string();
                return false;
            }
        }
        let mem = self.trial.mem;
        let c = mem + CODE_OFFSET;
        if !in_rel32(self.trial.hook_site, c) || !in_rel32(c, self.trial.hook_site) {
            self.last_error = "Could not allocate code cave near target".to_string();
            return false;
        }

        let mut a = Asm::new(c);
        let tail = a.label();
        a.bytes(&[0x83, 0x79, 0x48, 0x06, 0x0F, 0x85]);
        a.rel(tail);
        a.bytes(&[0x83, 0x79, 0x50, 0x00, 0x0F, 0x85]);
        a.rel(tail);
        a.bytes(&[0xF0, 0x0F, 0xBA, 0x35]);
        a.rel_abs(mem, 1);
        a.bytes(&[0x00]);
        a.bytes(&[0x0F, 0x83]);
        a.rel(tail);
        a.bytes(&[0x48, 0x89, 0xCF]);
        emit_kill_pass(
            &mut a,
            self.trial.bound_global,
            self.trial.table_global,
            self.trial.resolve_fn,
            self.trial.cast_fn,
            self.trial.is_action_fn,
            |a| a.bytes(&[0x3B, 0x47, 0x70]),
            0,
        );
        a.bind(tail);
        a.bytes(HOOK_ORIG);
        a.bytes(&[0xE9]);
        a.rel_abs(self.trial.hook_site + HOOK_ORIG.len(), 0);

        if !a.finish() || a.b.len() > CAVE_SIZE - CODE_OFFSET {
            self.last_error = "Write failed: trial cave".to_string();
            return false;
        }
        let j = jump_to(self.trial.hook_site, c, HOOK_ORIG.len());
        if !self.write_val(mem, &0i32)
            || !self.write_exec(c, &a.b)
            || !self.write_exec(self.trial.hook_site, &j)
        {
            self.last_error = "Write failed: trial skip".to_string();
            return false;
        }
        self.trial.installed = true;
        true
    }

    pub(super) fn uninstall_trial(&mut self) -> bool {
        self.trial.auto_skip = false;
        let mut ok = true;
        if self.trial.mem != 0 {
            self.write_val(self.trial.mem, &0i32);
        }
        if self.trial.hook_site != 0 {
            if !self.matches_bytes(self.trial.hook_site, HOOK_ORIG) {
                self.write_exec(self.trial.hook_site, HOOK_ORIG);
            }
            if self.matches_bytes(self.trial.hook_site, HOOK_ORIG) {
                self.trial.installed = false;
            } else {
                ok = false;
            }
        }
        if self.trial.field_mem != 0 {
            self.write_val(self.trial.field_mem, &0i32);
        }
        if self.trial.pump_site != 0 {
            if !self.matches_bytes(self.trial.pump_site, PUMP_ORIG) {
                self.write_exec(self.trial.pump_site, PUMP_ORIG);
            }
            if self.matches_bytes(self.trial.pump_site, PUMP_ORIG) {
                self.trial.field_installed = false;
            } else {
                ok = false;
            }
        }
        if !ok {
            self.last_error = "Write failed: trial restore".to_string();
        }
        ok
    }

    pub fn kill_wave(&mut self) -> bool {
        log_write!("kill wave request");
        if self.process.is_null() {
            self.last_error = "Game is not running".to_string();
            return false;
        }
        if !self.install_trial() {
            return false;
        }
        self.trial.pending_sec = TRIAL_REQUEST_TTL;
        if !self.write_val(self.trial.mem, &1i32) {
            self.last_error = "Write failed: kill wave".to_string();
            return false;
        }
        true
    }

    pub fn kill_all(&mut self) -> bool {
        log_write!("kill all request");
        if self.process.is_null() {
            self.last_error = "Game is not running".to_string();
            return false;
        }
        if !self.install_field_kill() {
            return false;
        }
        self.trial.field_pending_sec = TRIAL_REQUEST_TTL;
        if !self.write_val(self.trial.field_mem, &1i32) {
            self.last_error = "Write failed: kill all".to_string();
            return false;
        }
        true
    }

    pub fn set_auto_trial(&mut self, on: bool) -> bool {
        log_write!("auto trial {}", if on { "on" } else { "off" });
        if self.process.is_null() {
            self.last_error = "Game is not running".to_string();
            return false;
        }
        if on && !self.install_trial() {
            return false;
        }
        self.trial.auto_skip = on;
        self.trial.auto_timer = 0.0;
        if !on && self.trial.mem != 0 && !self.write_val(self.trial.mem, &0i32) {
            self.last_error = "Write failed: auto trial".to_string();
            return false;
        }
        true
    }

    pub(super) fn trial_tick(&mut self, dt: f32) {
        if self.trial.field_pending_sec > 0.0 {
            self.trial.field_pending_sec -= dt;
            if self.trial.field_pending_sec <= 0.0 && self.trial.field_mem != 0 {
                self.write_val(self.trial.field_mem, &0i32);
            }
        }
        if !self.trial.installed {
            return;
        }
        if self.trial.auto_skip {
            self.trial.auto_timer -= dt;
            if self.trial.auto_timer <= 0.0 {
                self.trial.auto_timer = TRIAL_AUTO_PERIOD;
                self.write_val(self.trial.mem, &1i32);
            }
            return;
        }
        if self.trial.pending_sec > 0.0 {
            self.trial.pending_sec -= dt;
            if self.trial.pending_sec <= 0.0 {
                self.write_val(self.trial.mem, &0i32);
            }
        }
    }
}
