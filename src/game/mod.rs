// Process access and memory patches for NieR:Automata.

pub mod asm;
pub mod damage;
pub mod extras;
pub mod mem;
pub mod patches;
pub mod player;
pub mod progress;
pub mod report;
pub mod trial;

use std::ffi::c_void;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    ReadProcessMemory, WriteProcessMemory, IMAGE_FILE_HEADER, IMAGE_NT_HEADERS64,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{VirtualQueryEx, MEMORY_BASIC_INFORMATION};
use windows_sys::Win32::System::SystemServices::{
    IMAGE_DOS_HEADER, IMAGE_DOS_SIGNATURE, IMAGE_NT_SIGNATURE,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION,
    PROCESS_VM_READ, PROCESS_VM_WRITE,
};

use crate::log_write;
use damage::DamageState;
use extras::TimeScaleState;
use mem::{build_module_snapshot, executable_code, pattern, write_exec_bytes, ModuleSnapshot};
use patches::{default_patches, Patch, PatchId, PatchPart, PatchState, PATCH_COUNT};
use player::{TeleportState, POS_OFF};
use trial::TrialState;

const PROCESS_NAMES: &[&str] = &["NieRAutomata.exe", "NieRAutomataCompat.exe"];
const ATTACH_RETRY_SEC: f32 = 1.0;
const RESOLVE_RETRY_SEC: f32 = 2.0;
const RESOLVE_RETRIES: i32 = 15;
const PLAYER_RETRIES: i32 = 30;

pub const FUNDS_CODE_SIG: &str =
    "85 F6 74 0E 33 D2 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 85 FF 74 07 8B CB E8 ?? ?? ?? ?? \
     48 8B 05 ?? ?? ?? ?? 01 18 48 8B 05 ?? ?? ?? ?? 79 08";
const FUNDS_CODE_SKIP: usize = 29;
const FUNDS_CODE_OLD: usize = 0x80066A;
const FUNDS_PTR_OLD: usize = 0xF56180;
const ROBOTS_OLD: usize = 0x66D478;
const ANIMALS_OLD: usize = 0x4FDF3E;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct SavedPos {
    pub valid: bool,
    pub pos: Vec3,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSnapshot {
    pub attached: bool,
    pub pid: u32,
    pub player_found: bool,
    pub has_hp: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub has_level: bool,
    pub level: i32,
    pub max_level: i32,
    pub exp: i32,
    pub has_funds: bool,
    pub funds: i32,
    pub has_pos: bool,
    pub pos: Vec3,
    pub has_pod_levels: bool,
    pub pod_levels: [i32; 3],
    pub has_chip_capacity: bool,
    pub chip_capacity_bits: u32,
    pub chip_capacity: i32,
    pub time_scale: f32,
    pub active_count: i32,
    pub missing_count: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Anchor {
    pub old_off: usize,
    pub new_off: usize,
}

pub struct Trainer {
    pub(super) process: HANDLE,
    pub(super) pid: u32,
    pub(super) base: usize,
    pub(super) size: usize,
    pub(super) pe_timestamp: u32,
    pub(super) exe_name: String,
    attach_retry: f32,
    resolve_timer: f32,
    resolve_tries: i32,
    pub(super) last_error: String,
    last_report: String,
    pub(super) patches: [Patch; PATCH_COUNT],
    pub(super) anchors: Vec<Anchor>,

    pub(super) funds_ptr_off: usize,
    pub(super) exp_off: usize,
    pub(super) pod_levels_off: [usize; 3],
    pub(super) chip_cap_ref_found: bool,
    pub(super) data_deltas: Vec<isize>,
    pub(super) entity_ptr_off: usize,
    player_retry: f32,
    player_tries: i32,

    pub(super) player_handle_off: usize,
    pub(super) slot_bound_off: usize,
    pub(super) slot_table_off: usize,
    pub(super) camera_target_off: usize,
    pub(super) cached_entity: usize,
    pub(super) entity_cache_valid: bool,
    pub(super) free_fly_speed: f32,

    pub(super) godmode: bool,
    pub(super) slots: [SavedPos; 2],
    tp: TeleportState,

    pub(super) damage: DamageState,
    pub(super) trial: TrialState,
    pub(super) time_scale: TimeScaleState,
    pub(super) snapshot: LiveSnapshot,
}

impl Default for Trainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Trainer {
    pub fn new() -> Self {
        Self {
            process: std::ptr::null_mut(),
            pid: 0,
            base: 0,
            size: 0,
            pe_timestamp: 0,
            exe_name: String::new(),
            attach_retry: 0.0,
            resolve_timer: 0.0,
            resolve_tries: 0,
            last_error: String::new(),
            last_report: String::new(),
            patches: default_patches(),
            anchors: Vec::new(),
            funds_ptr_off: 0,
            exp_off: 0,
            pod_levels_off: [0; 3],
            chip_cap_ref_found: false,
            data_deltas: Vec::new(),
            entity_ptr_off: 0,
            player_retry: 0.0,
            player_tries: 0,
            player_handle_off: 0,
            slot_bound_off: 0,
            slot_table_off: 0,
            camera_target_off: 0,
            cached_entity: 0,
            entity_cache_valid: false,
            free_fly_speed: 12.0,
            godmode: false,
            slots: [SavedPos::default(); 2],
            tp: TeleportState::default(),
            damage: DamageState::default(),
            trial: TrialState::default(),
            time_scale: TimeScaleState::default(),
            snapshot: LiveSnapshot {
                time_scale: 1.0,
                ..Default::default()
            },
        }
    }

    pub fn attached(&self) -> bool {
        !self.process.is_null()
    }
    pub fn pid(&self) -> u32 {
        self.pid
    }
    pub fn base(&self) -> usize {
        self.base
    }
    pub fn module_size(&self) -> usize {
        self.size
    }
    pub fn pe_timestamp(&self) -> u32 {
        self.pe_timestamp
    }
    pub fn exe_name(&self) -> &str {
        &self.exe_name
    }
    pub fn last_error(&self) -> &str {
        &self.last_error
    }
    pub fn snapshot(&self) -> &LiveSnapshot {
        &self.snapshot
    }
    pub fn get_patch(&self, id: PatchId) -> &Patch {
        &self.patches[id as usize]
    }
    pub fn patches(&self) -> &[Patch; PATCH_COUNT] {
        &self.patches
    }

    pub(super) fn read_val<T: Copy>(&self, addr: usize) -> Option<T> {
        if self.process.is_null() || addr == 0 {
            return None;
        }
        let mut v = std::mem::MaybeUninit::<T>::zeroed();
        let mut n = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.process,
                addr as *const c_void,
                v.as_mut_ptr() as *mut c_void,
                std::mem::size_of::<T>(),
                &mut n,
            )
        };
        if ok != 0 && n == std::mem::size_of::<T>() {
            Some(unsafe { v.assume_init() })
        } else {
            None
        }
    }

    pub(super) fn write_val<T: Copy>(&self, addr: usize, v: &T) -> bool {
        if self.process.is_null() || addr == 0 {
            return false;
        }
        let mut n = 0usize;
        let ok = unsafe {
            WriteProcessMemory(
                self.process,
                addr as *mut c_void,
                v as *const T as *const c_void,
                std::mem::size_of::<T>(),
                &mut n,
            )
        };
        ok != 0 && n == std::mem::size_of::<T>()
    }

    pub(super) fn matches_bytes(&self, addr: usize, bytes: &[u8]) -> bool {
        if self.process.is_null() || addr == 0 || bytes.is_empty() {
            return false;
        }
        let mut got = vec![0u8; bytes.len()];
        let mut n = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.process,
                addr as *const c_void,
                got.as_mut_ptr() as *mut c_void,
                got.len(),
                &mut n,
            )
        };
        ok != 0 && n == bytes.len() && got == bytes
    }

    pub(super) fn write_exec(&self, addr: usize, bytes: &[u8]) -> bool {
        write_exec_bytes(self.process, addr, bytes)
    }

    pub fn tick(&mut self, dt: f32) {
        if !self.process.is_null() {
            let mut code = 0u32;
            if unsafe { GetExitCodeProcess(self.process, &mut code) } == 0
                || code != STILL_ACTIVE as u32
            {
                self.detach();
            }
        }
        if self.process.is_null() {
            self.attach_retry -= dt;
            if self.attach_retry > 0.0 {
                self.refresh_snapshot();
                return;
            }
            self.attach_retry = ATTACH_RETRY_SEC;
            if !self.attach() {
                self.refresh_snapshot();
                return;
            }
            self.resolve_all();
        }

        if self.resolve_tries < RESOLVE_RETRIES {
            self.resolve_timer -= dt;
            let any_missing = self.patches.iter().any(|p| p.state == PatchState::Missing);
            let trial_incomplete = !self.trial.resolved_arena
                || !self.trial.resolved_pump
                || !self.trial.resolved_animal_cast;
            let extras_incomplete = self.time_scale.site == 0
                || !self.pod_levels_available()
                || !self.chip_cap_ref_found;
            if (any_missing
                || !self.damage.resolved
                || trial_incomplete
                || self.exp_off == 0
                || self.funds_ptr_off == 0
                || extras_incomplete)
                && self.resolve_timer <= 0.0
            {
                self.resolve_timer = RESOLVE_RETRY_SEC;
                self.resolve_tries += 1;
                self.resolve_all();
            }
        }

        if self.entity_ptr_off == 0 && self.player_tries < PLAYER_RETRIES {
            self.player_retry -= dt;
            if self.player_retry <= 0.0 {
                self.player_retry = 5.0;
                self.player_tries += 1;
                let snap = build_module_snapshot(self.process, self.base, self.size);
                self.resolve_player(&snap);
            }
        }

        self.cached_entity = self.resolve_entity_uncached().unwrap_or(0);
        self.entity_cache_valid = true;

        self.godmode_tick();
        self.free_fly_tick(dt);
        self.trial_tick(dt);
        self.teleport_tick(dt);
        self.refresh_snapshot();
    }

    fn refresh_snapshot(&mut self) {
        let mut s = LiveSnapshot {
            attached: !self.process.is_null(),
            pid: self.pid,
            time_scale: 1.0,
            ..Default::default()
        };
        if s.attached {
            for p in &self.patches {
                if p.state == PatchState::On {
                    s.active_count += 1;
                } else if p.state == PatchState::Missing {
                    s.missing_count += 1;
                }
            }
            if self.damage.kill || self.damage.multiplier > 1 {
                s.active_count += 1;
            }
            if self.trial.auto_skip {
                s.active_count += 1;
            }
            if self.time_scale.installed && (self.time_scale.value - 1.0).abs() > 0.001 {
                s.active_count += 1;
            }

            if self.cached_entity != 0 {
                s.player_found = true;
                if let Some((hp, max_hp)) = self.read_hp_at(self.cached_entity) {
                    s.has_hp = true;
                    s.hp = hp;
                    s.max_hp = max_hp;
                }
                if let Some(pos) = self.read_val::<Vec3>(self.cached_entity + POS_OFF) {
                    s.has_pos = true;
                    s.pos = pos;
                }
                if self.exp_off != 0 {
                    if let Some((lv, exp)) = self.read_level() {
                        s.has_level = true;
                        s.level = lv;
                        s.exp = exp;
                        s.max_level = self.max_level();
                    }
                }
            }
            if self.funds_ptr_off != 0 {
                if let Some(f) = self.read_funds() {
                    s.has_funds = true;
                    s.funds = f;
                }
            }
            if self.pod_levels_available() {
                let mut all_ok = true;
                for i in 0..3 {
                    if let Some(lv) = self.read_pod_level(i) {
                        s.pod_levels[i] = lv;
                    } else {
                        all_ok = false;
                    }
                }
                s.has_pod_levels = all_ok;
            }
            if self.chip_capacity_available() {
                if let Some((bits, cap)) = self.read_chip_capacity() {
                    s.has_chip_capacity = true;
                    s.chip_capacity_bits = bits;
                    s.chip_capacity = cap;
                }
            }
            s.time_scale = self.time_scale.value;
        }
        self.snapshot = s;
    }

    fn attach(&mut self) -> bool {
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut pe: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut pid = 0u32;
        let mut found_name = String::new();
        let mut ok = unsafe { Process32FirstW(snap, &mut pe) };
        while ok != 0 {
            let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
            let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
            for &target in PROCESS_NAMES {
                if name.eq_ignore_ascii_case(target) {
                    pid = pe.th32ProcessID;
                    found_name = target.to_string();
                    break;
                }
            }
            if pid != 0 {
                break;
            }
            ok = unsafe { Process32NextW(snap, &mut pe) };
        }
        unsafe { CloseHandle(snap) };
        if pid == 0 {
            self.last_error.clear();
            return false;
        }

        let proc = unsafe {
            OpenProcess(
                PROCESS_VM_READ
                    | PROCESS_VM_WRITE
                    | PROCESS_VM_OPERATION
                    | PROCESS_QUERY_INFORMATION
                    | SYNCHRONIZE,
                0,
                pid,
            )
        };
        if proc.is_null() {
            self.last_error = "Cannot open game process (run as administrator)".to_string();
            return false;
        }

        let msnap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
        let mut me: MODULEENTRY32W = unsafe { std::mem::zeroed() };
        me.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
        let mut found = false;
        if msnap != INVALID_HANDLE_VALUE && !msnap.is_null() {
            let mut mok = unsafe { Module32FirstW(msnap, &mut me) };
            while mok != 0 {
                let len = me.szModule.iter().position(|&c| c == 0).unwrap_or(me.szModule.len());
                let mname = String::from_utf16_lossy(&me.szModule[..len]);
                if mname.eq_ignore_ascii_case(&found_name) {
                    found = true;
                    break;
                }
                mok = unsafe { Module32NextW(msnap, &mut me) };
            }
            unsafe { CloseHandle(msnap) };
        }
        if !found {
            unsafe { CloseHandle(proc) };
            return false;
        }

        self.process = proc;
        self.pid = pid;
        self.exe_name = found_name;
        self.base = me.modBaseAddr as usize;
        self.size = me.modBaseSize as usize;
        self.pe_timestamp = 0;

        if self.size >= std::mem::size_of::<IMAGE_DOS_HEADER>() {
            if let Some(dos) = self.read_val::<IMAGE_DOS_HEADER>(self.base) {
                if dos.e_magic == IMAGE_DOS_SIGNATURE
                    && dos.e_lfanew > 0
                    && (dos.e_lfanew as usize) + std::mem::size_of::<IMAGE_NT_HEADERS64>()
                        <= self.size
                {
                    let nt_addr = self.base + dos.e_lfanew as usize;
                    if self.read_val::<u32>(nt_addr) == Some(IMAGE_NT_SIGNATURE) {
                        if let Some(fh) = self.read_val::<IMAGE_FILE_HEADER>(nt_addr + 4) {
                            self.pe_timestamp = fh.TimeDateStamp;
                        }
                    }
                }
            }
        }

        log_write!(
            "attached to {} pid {}, base {:X}, size {:X}, PE timestamp {:08X}",
            self.exe_name,
            pid,
            self.base,
            self.size,
            self.pe_timestamp
        );
        self.last_error.clear();
        self.last_report.clear();
        self.resolve_tries = 0;
        self.resolve_timer = RESOLVE_RETRY_SEC;
        self.player_retry = 0.0;
        self.player_tries = 0;
        true
    }

    fn detach(&mut self) {
        if !self.process.is_null() {
            log_write!("detached from pid {}", self.pid);
            unsafe { CloseHandle(self.process) };
        }
        self.process = std::ptr::null_mut();
        self.pid = 0;
        self.base = 0;
        self.size = 0;
        self.pe_timestamp = 0;
        self.exe_name.clear();
        self.last_error.clear();
        self.last_report.clear();
        self.godmode = false;
        self.damage = DamageState::default();
        self.trial = TrialState::default();
        self.time_scale = TimeScaleState::default();
        self.exp_off = 0;
        self.pod_levels_off = [0; 3];
        self.chip_cap_ref_found = false;
        self.tp = TeleportState::default();
        self.player_handle_off = 0;
        self.slot_bound_off = 0;
        self.slot_table_off = 0;
        self.camera_target_off = 0;
        self.cached_entity = 0;
        self.entity_cache_valid = false;
        self.anchors.clear();
        self.funds_ptr_off = 0;
        self.entity_ptr_off = 0;
        self.data_deltas.clear();
        self.player_tries = 0;
        for p in &mut self.patches {
            p.state = PatchState::Unresolved;
            for part in &mut p.parts {
                part.addr = 0;
                part.saved.clear();
            }
        }
        self.snapshot = LiveSnapshot {
            time_scale: 1.0,
            ..Default::default()
        };
    }

    fn resolve_all(&mut self) {
        let snap = build_module_snapshot(self.process, self.base, self.size);
        if snap.regions.is_empty() {
            return;
        }

        for i in 0..PATCH_COUNT {
            if matches!(self.patches[i].state, PatchState::On | PatchState::Off) {
                continue;
            }
            let part_count = self.patches[i].parts.len();
            for j in 0..part_count {
                if self.patches[i].parts[j].addr == 0 {
                    let mut part = self.patches[i].parts[j].clone();
                    if self.resolve_sig_part(&mut part, &snap) {
                        self.patches[i].parts[j] = part;
                    }
                }
            }
        }

        self.anchors.clear();
        for p in &self.patches {
            for part in &p.parts {
                if part.addr != 0 && part.old_off != 0 {
                    self.anchors.push(Anchor {
                        old_off: part.old_off,
                        new_off: part.addr - self.base,
                    });
                }
            }
        }

        self.resolve_damage(&snap);
        self.resolve_trial(&snap);
        self.resolve_progress(&snap);
        self.resolve_extras(&snap);
        if self.damage.robots.site != 0 {
            self.anchors.push(Anchor {
                old_off: ROBOTS_OLD,
                new_off: self.damage.robots.site - self.base,
            });
        }
        if self.damage.animals.site != 0 {
            self.anchors.push(Anchor {
                old_off: ANIMALS_OLD,
                new_off: self.damage.animals.site - self.base,
            });
        }
        self.resolve_data_anchors(&snap);

        for i in 0..PATCH_COUNT {
            if matches!(self.patches[i].state, PatchState::On | PatchState::Off) {
                continue;
            }
            let mut ok = true;
            let mut patched_parts = 0usize;
            let mut resolved_parts = 0usize;
            for part in &self.patches[i].parts {
                if part.addr == 0 {
                    if !part.optional {
                        ok = false;
                    }
                    continue;
                }
                resolved_parts += 1;
                if self.matches_bytes(part.addr, &part.patched) && part.patched != part.saved {
                    patched_parts += 1;
                }
            }
            if !ok || resolved_parts == 0 {
                self.patches[i].state = PatchState::Missing;
            } else if patched_parts == resolved_parts {
                self.patches[i].state = PatchState::On;
            } else if patched_parts == 0 {
                self.patches[i].state = PatchState::Off;
            } else {
                self.patches[i].state = PatchState::On;
                log_write!(
                    "warning: patch '{}' started partially patched ({}/{})",
                    self.patches[i].name,
                    patched_parts,
                    resolved_parts
                );
            }
        }

        self.resolve_player(&snap);
        let report = self.report(false);
        if report != self.last_report {
            self.last_report = report.clone();
            log_write!("resolve pass:\n{report}");
        }
    }

    fn accept_at(&self, part: &mut PatchPart, addr: usize) -> bool {
        if addr < self.base || addr + part.orig.len() > self.base + self.size {
            return false;
        }
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let q = unsafe {
            VirtualQueryEx(
                self.process,
                addr as *const c_void,
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if q == 0 || !executable_code(&mbi) {
            return false;
        }
        let mut cur = vec![0u8; part.orig.len()];
        let mut n = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.process,
                addr as *const c_void,
                cur.as_mut_ptr() as *mut c_void,
                cur.len(),
                &mut n,
            )
        };
        if ok == 0 || n != cur.len() {
            return false;
        }
        let mut is_orig = true;
        let mut orig_exact = true;
        for (i, &b) in cur.iter().enumerate() {
            match part.orig[i] {
                None => orig_exact = false,
                Some(v) if v != b => is_orig = false,
                _ => {}
            }
        }
        if is_orig {
            part.saved = cur;
        } else if cur == part.patched && orig_exact {
            part.saved = part.orig.iter().map(|b| b.unwrap()).collect();
        } else {
            return false;
        }
        part.addr = addr;
        true
    }

    fn resolve_sig_part(&self, part: &mut PatchPart, snap: &ModuleSnapshot) -> bool {
        let mut pat = pattern(part.sig);
        let mut hits = snap.scan(&pat, 2);
        if hits.is_empty() {
            for (i, &b) in part.patched.iter().enumerate() {
                if part.skip + i < pat.len() {
                    pat[part.skip + i] = Some(b);
                }
            }
            hits = snap.scan(&pat, 2);
        }
        if hits.len() != 1 {
            return false;
        }
        self.accept_at(part, hits[0] + part.skip)
    }

    fn resolve_data_anchors(&mut self, snap: &ModuleSnapshot) {
        if self.funds_ptr_off != 0 {
            return;
        }
        self.data_deltas = vec![0];
        let hit = snap.scan_unique(FUNDS_CODE_SIG);
        if hit == 0 {
            return;
        }
        let mov_addr = hit + FUNDS_CODE_SKIP;
        let Some(rel) = self.read_val::<i32>(mov_addr + 3) else {
            return;
        };
        let global = (mov_addr as i64 + 7 + rel as i64) as usize;
        self.funds_ptr_off = global.saturating_sub(self.base);
        self.anchors.push(Anchor {
            old_off: FUNDS_CODE_OLD,
            new_off: mov_addr - self.base,
        });
        let d = self.funds_ptr_off as isize - FUNDS_PTR_OLD as isize;
        if d != 0 {
            self.data_deltas.push(d);
        }
    }

    pub fn set_patch(&mut self, id: PatchId, on: bool) -> bool {
        let idx = id as usize;
        if self.process.is_null()
            || !matches!(self.patches[idx].state, PatchState::On | PatchState::Off)
        {
            if !self.process.is_null() {
                self.last_error = format!(
                    "{}: not available in this game build",
                    self.patches[idx].name
                );
            }
            return false;
        }
        let name = self.patches[idx].name;
        let parts: Vec<(usize, Vec<u8>, Vec<u8>)> = self.patches[idx]
            .parts
            .iter()
            .filter(|pt| pt.addr != 0)
            .map(|pt| (pt.addr, pt.patched.clone(), pt.saved.clone()))
            .collect();

        let mut done: Vec<(usize, Vec<u8>)> = Vec::new();
        for (addr, patched, saved) in parts {
            let (target, rollback_bytes) = if on {
                (patched, saved)
            } else {
                (saved, patched)
            };
            if !self.write_exec(addr, &target) {
                let mut rollback_ok = true;
                for (raddr, rbytes) in &done {
                    if !self.write_exec(*raddr, rbytes) {
                        rollback_ok = false;
                    }
                }
                self.last_error = if rollback_ok {
                    format!("Write failed: {name}")
                } else {
                    format!("Write failed: {name} (rollback failed)")
                };
                log_write!(
                    "{name} {}: write FAILED (rollback {})",
                    if on { "on" } else { "off" },
                    if rollback_ok { "ok" } else { "FAILED" }
                );
                return false;
            }
            done.push((addr, rollback_bytes));
        }
        self.patches[idx].state = if on { PatchState::On } else { PatchState::Off };
        log_write!("{name} {}", if on { "on" } else { "off" });
        true
    }

    pub fn toggle_patch(&mut self, id: PatchId) -> bool {
        let on = self.patches[id as usize].state != PatchState::On;
        self.set_patch(id, on)
    }

    pub fn restore_all(&mut self) -> bool {
        self.godmode = false;
        if self.process.is_null() {
            return true;
        }
        let mut ok = true;
        ok &= self.uninstall_trial();
        ok &= self.set_one_hit_kill(false);
        ok &= self.set_damage_multiplier(1);
        ok &= self.uninstall_damage();
        ok &= self.uninstall_time_scale();

        for i in 0..PATCH_COUNT {
            let mut patch_ok = true;
            let parts: Vec<(usize, Vec<u8>)> = self.patches[i]
                .parts
                .iter()
                .filter(|pt| pt.addr != 0 && !pt.saved.is_empty())
                .map(|pt| (pt.addr, pt.saved.clone()))
                .collect();
            for (addr, saved) in parts {
                if !self.matches_bytes(addr, &saved) {
                    self.write_exec(addr, &saved);
                }
                if !self.matches_bytes(addr, &saved) {
                    patch_ok = false;
                }
            }
            if patch_ok {
                if self.patches[i].state == PatchState::On {
                    self.patches[i].state = PatchState::Off;
                }
            } else {
                ok = false;
            }
        }
        if !ok {
            self.last_error = "Write failed: restore".to_string();
        }
        log_write!("restore all: {}", if ok { "ok" } else { "FAILED" });
        ok
    }
}

impl Drop for Trainer {
    fn drop(&mut self) {
        self.restore_all();
        self.detach();
    }
}
