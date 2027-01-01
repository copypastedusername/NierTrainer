// Player entity: position, teleport, godmode, full heal, free fly, money.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LCONTROL, VK_SPACE};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::mem::{rel32_at, ModuleSnapshot};
use super::patches::{PatchId, PatchState};
use super::{SavedPos, Trainer, Vec3};
use crate::inventory::FUNDS_MAX;
use crate::log_write;

pub const PLAYER_GETTER_SIG: &str =
    "48 83 EC 28 48 8D 15 ?? ?? ?? ?? 48 8D 4C 24 30 E8 ?? ?? ?? ?? 48 8B D0 48 8D 4C 24 38 E8 ?? ?? ?? ?? \
     48 8B C8 E8 ?? ?? ?? ?? 48 8B C8 E8 ?? ?? ?? ?? 48 83 C4 28 C3";
pub const RESOLVER_SIG: &str =
    "8B 11 85 D2 74 ?? 8B C2 C1 F8 08 0F B7 C8 3B 0D ?? ?? ?? ?? 73 ?? 48 C1 E1 04 48 03 0D ?? ?? ?? ?? 8B 01 33 C2";
pub const CAMERA_PAIR_SIG: &str =
    "0F 28 1D ?? ?? ?? ?? 0F 5C 1D ?? ?? ?? ?? 0F 29 B4 24 A0 00 00 00";

const WRAPPER_BEHAVIOUR: usize = 0x60;
pub(super) const POS_OFF: usize = 0x50;
pub(super) const HEALTH_OFF: usize = 0x10668;
pub(super) const HEALTH_MIRROR_OFF: usize = 0x858;
pub(super) const MAX_HP_A_OFF: usize = 0x16948;
pub(super) const MAX_HP_B_OFF: usize = 0x85C;
const VELOCITY_Y_OFF: usize = 0x1494;
const HP_SANE: i32 = 1_000_000;
const POS_SANE: f32 = 1.0e6;

const PREV_POS_OFF: usize = 0x10680;
const RECOVER_A_OFF: usize = 0x17890;
const RECOVER_B_OFF: usize = 0x178A0;
const UPDATE_MARK_OFF: usize = 0x10670;
const SENTINEL: f32 = 12345.0;
const WARP_GRACE_OFF: usize = 0x15DD8;
const WARP_GRACE_SEC: f32 = 0.05;
const TELEPORT_WAIT_SEC: f32 = 120.0;
const TELEPORT_CHECK_SEC: f32 = 1.0;
const DRIFT_METERS: f32 = 1.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum TeleportPhase {
    #[default]
    Idle,
    Waiting,
    Checking,
}

#[derive(Debug, Default, Clone)]
pub(super) struct TeleportState {
    pub phase: TeleportPhase,
    pub target: Vec3,
    pub entity: usize,
    pub wait_sec: f32,
    pub check_sec: f32,
    pub drifted: bool,
}

fn dist(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn sane(v: f32) -> bool {
    v.is_finite() && v.abs() < POS_SANE
}

impl Trainer {
    pub fn player_found(&self) -> bool {
        self.entity_ptr_off != 0
    }

    pub fn godmode(&self) -> bool {
        self.godmode
    }

    pub fn slot(&self, idx: usize) -> SavedPos {
        self.slots.get(idx).copied().unwrap_or_default()
    }

    pub fn a2_berserk_available(&self) -> bool {
        matches!(
            self.get_patch(PatchId::A2InfBerserk).state,
            PatchState::On | PatchState::Off
        )
    }

    pub fn free_fly_available(&self) -> bool {
        matches!(
            self.get_patch(PatchId::FreeFly).state,
            PatchState::On | PatchState::Off
        ) && self.player_handle_off != 0
    }

    pub fn free_fly_speed(&self) -> f32 {
        self.free_fly_speed
    }

    pub fn set_free_fly_speed(&mut self, speed: f32) {
        if speed.is_finite() {
            self.free_fly_speed = speed.clamp(1.0, 50.0);
        }
    }

    fn valid_player(&self, e: usize) -> bool {
        if e == 0 {
            return false;
        }
        let (Some(hp), Some(p)) = (
            self.read_val::<i32>(e + HEALTH_OFF),
            self.read_val::<Vec3>(e + POS_OFF),
        ) else {
            return false;
        };
        (0..HP_SANE).contains(&hp) && sane(p.x) && sane(p.y) && sane(p.z)
    }

    pub(super) fn resolve_player(&mut self, snap: &ModuleSnapshot) {
        if self.player_handle_off != 0 || self.process.is_null() {
            return;
        }
        let getter = snap.scan_unique(PLAYER_GETTER_SIG);
        let res = snap.scan_unique(RESOLVER_SIG);
        let mut g = [0u8; 12];
        let mut r = [0u8; 0x21];
        if getter == 0 || res == 0 || !snap.read_at(getter, &mut g) || !snap.read_at(res, &mut r) {
            return;
        }
        self.player_handle_off =
            ((getter as i64 + 11 + rel32_at(&g, 7) as i64) as usize).saturating_sub(self.base);
        self.slot_bound_off =
            ((res as i64 + 0x14 + rel32_at(&r, 0x10) as i64) as usize).saturating_sub(self.base);
        self.slot_table_off =
            ((res as i64 + 0x21 + rel32_at(&r, 0x1D) as i64) as usize).saturating_sub(self.base);
        self.entity_ptr_off = self.player_handle_off;

        let cam = snap.scan_unique(CAMERA_PAIR_SIG);
        if cam != 0 {
            let mut c = [0u8; 7];
            if snap.read_at(cam, &mut c) {
                self.camera_target_off =
                    ((cam as i64 + 7 + rel32_at(&c, 3) as i64) as usize).saturating_sub(self.base);
            }
        }
    }

    pub(super) fn resolve_entity_uncached(&self) -> Option<usize> {
        if self.player_handle_off == 0 {
            return None;
        }
        let h: u32 = self.read_val(self.base + self.player_handle_off)?;
        if h == 0 {
            return None;
        }
        let index = (h >> 8) & 0xFFFF;
        let bound: u32 = self.read_val(self.base + self.slot_bound_off)?;
        if index >= bound {
            return None;
        }
        let table: usize = self.read_val(self.base + self.slot_table_off)?;
        if table == 0 {
            return None;
        }
        let slot = table + (index as usize) * 0x10;
        let slot_handle: u32 = self.read_val(slot)?;
        if ((slot_handle ^ h) & 0xFFFF_FF00) != 0 {
            return None;
        }
        let wrapper: usize = self.read_val(slot + 8)?;
        if wrapper == 0 {
            return None;
        }
        let flags: u8 = self.read_val(wrapper + 0x2C)?;
        if (flags & 3) != 0 {
            return None;
        }
        let behaviour: usize = self.read_val(wrapper + WRAPPER_BEHAVIOUR)?;
        let vtable: usize = self.read_val(behaviour)?;
        if vtable < self.base || vtable >= self.base + self.size || !self.valid_player(behaviour) {
            return None;
        }
        Some(behaviour)
    }

    pub(super) fn entity(&self) -> Option<usize> {
        if self.entity_cache_valid {
            if self.cached_entity != 0 {
                Some(self.cached_entity)
            } else {
                None
            }
        } else {
            self.resolve_entity_uncached()
        }
    }

    pub fn read_pos(&self) -> Option<Vec3> {
        let e = self.entity()?;
        self.read_val(e + POS_OFF)
    }

    pub fn read_hp_at(&self, e: usize) -> Option<(i32, i32)> {
        let hp: i32 = self.read_val(e + HEALTH_OFF)?;
        let a: i32 = self.read_val(e + MAX_HP_A_OFF)?;
        let b: i32 = self.read_val(e + MAX_HP_B_OFF)?;
        let total = a as i64 + b as i64;
        if total <= 0 || total >= HP_SANE as i64 {
            return None;
        }
        Some((hp, total as i32))
    }

    pub fn read_hp(&self) -> Option<(i32, i32)> {
        let e = self.entity()?;
        self.read_hp_at(e)
    }

    pub fn full_heal(&mut self) -> bool {
        let Some(e) = self.resolve_entity_uncached() else {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        };
        let Some((hp, max_hp)) = self.read_hp_at(e) else {
            self.last_error = "Player progress unavailable".to_string();
            return false;
        };
        let ok = self.write_val(e + HEALTH_OFF, &max_hp)
            && self.write_val(e + HEALTH_MIRROR_OFF, &max_hp);
        if !ok {
            self.last_error = "Write failed: heal".to_string();
        }
        log_write!(
            "full heal: {hp} -> {max_hp} ({})",
            if ok { "ok" } else { "FAILED" }
        );
        ok
    }

    pub fn set_godmode(&mut self, on: bool) -> bool {
        self.godmode = on;
        let state = self.get_patch(PatchId::Godmode).state;
        if !matches!(state, PatchState::On | PatchState::Off) {
            if on {
                self.last_error = "godmode: not available in this game build".to_string();
            }
            return !on;
        }
        self.set_patch(PatchId::Godmode, on)
    }

    pub(super) fn godmode_tick(&mut self) {
        if !self.godmode {
            return;
        }
        if let Some(e) = self.entity() {
            if let Some((hp, max_hp)) = self.read_hp_at(e) {
                if hp < max_hp {
                    self.write_val(e + HEALTH_OFF, &max_hp);
                    self.write_val(e + HEALTH_MIRROR_OFF, &max_hp);
                }
            }
        }
    }

    pub(super) fn free_fly_tick(&mut self, dt: f32) {
        if self.get_patch(PatchId::FreeFly).state != PatchState::On {
            return;
        }
        let Some(e) = self.entity() else {
            return;
        };

        // Zero vertical velocity so hovering stays stationary with zero drift.
        self.write_val(e + VELOCITY_Y_OFF, &0.0f32);

        let mut dir = 0.0f32;
        let fg = unsafe { GetForegroundWindow() };
        let mut fg_pid = 0u32;
        if !fg.is_null() {
            unsafe { GetWindowThreadProcessId(fg, &mut fg_pid) };
        }
        if fg_pid == self.pid {
            let up = unsafe { (GetAsyncKeyState(VK_SPACE as i32) as u16 & 0x8000) != 0 };
            let down = unsafe { (GetAsyncKeyState(VK_LCONTROL as i32) as u16 & 0x8000) != 0 };
            if up && !down {
                dir = 1.0;
            } else if down && !up {
                dir = -1.0;
            }
        }

        if dir != 0.0 {
            if let Some(mut pos) = self.read_val::<Vec3>(e + POS_OFF) {
                pos.y += dir * self.free_fly_speed * dt.clamp(0.0, 0.05);
                self.write_val(e + PREV_POS_OFF, &pos);
                self.write_val(e + POS_OFF, &pos);
            }
        }
    }

    pub fn save_pos(&mut self, slot: usize) -> bool {
        if slot >= 2 {
            return false;
        }
        let Some(pos) = self.read_pos() else {
            self.last_error = "Cannot read player coordinates".to_string();
            return false;
        };
        self.slots[slot] = SavedPos { valid: true, pos };
        true
    }

    pub fn teleport(&mut self, slot: usize) -> bool {
        if slot >= 2 || !self.slots[slot].valid {
            return false;
        }
        let pos = self.slots[slot].pos;
        self.teleport_to(pos)
    }

    pub fn teleport_to(&mut self, pos: Vec3) -> bool {
        log_write!("teleport request to {:.2} {:.2} {:.2}", pos.x, pos.y, pos.z);
        if !sane(pos.x) || !sane(pos.y) || !sane(pos.z) {
            log_write!("  rejected: bad coordinates");
            self.last_error = "Cannot read player coordinates".to_string();
            return false;
        }
        let Some(e) = self.resolve_entity_uncached() else {
            log_write!("  rejected: no player");
            self.last_error = "Cannot read player coordinates".to_string();
            return false;
        };
        let from = self.read_val::<Vec3>(e + POS_OFF).unwrap_or_default();
        let (hp, max_hp) = self.read_hp_at(e).unwrap_or((0, 0));
        let action = self.read_val::<u32>(e + 0x670).unwrap_or(0);
        log_write!(
            "  player {:X} at {:.2} {:.2} {:.2}, hp {}/{}, action 0x{:X}",
            e, from.x, from.y, from.z, hp, max_hp, action
        );
        self.tp = TeleportState {
            phase: TeleportPhase::Waiting,
            target: pos,
            entity: e,
            wait_sec: TELEPORT_WAIT_SEC,
            check_sec: 0.0,
            drifted: false,
        };
        if !self.write_val(e + UPDATE_MARK_OFF, &SENTINEL) {
            log_write!("  cannot mark the player");
            self.last_error = "Write failed: teleport".to_string();
            self.tp.phase = TeleportPhase::Idle;
            return false;
        }
        log_write!("  waiting for the game to run (paused in menus and background)");
        true
    }

    fn player_updated(&mut self, e: usize) -> bool {
        let Some(mark) = self.read_val::<f32>(e + UPDATE_MARK_OFF) else {
            return false;
        };
        if mark == SENTINEL {
            return false;
        }
        self.write_val(e + UPDATE_MARK_OFF, &SENTINEL);
        true
    }

    fn apply_teleport(&mut self, e: usize) {
        let pos = self.tp.target;
        let ok = self.write_val(e + WARP_GRACE_OFF, &WARP_GRACE_SEC)
            && self.write_val(e + PREV_POS_OFF, &pos)
            && self.write_val(e + POS_OFF, &pos);
        self.write_val(e + RECOVER_A_OFF, &pos);
        self.write_val(e + RECOVER_B_OFF, &pos);
        if !ok {
            log_write!("  position write FAILED");
            self.last_error = "Write failed: teleport".to_string();
            self.tp.phase = TeleportPhase::Idle;
            return;
        }
        log_write!("  written with warp grace timer");
        self.tp.phase = TeleportPhase::Checking;
        self.tp.check_sec = TELEPORT_CHECK_SEC;
    }

    pub(super) fn teleport_tick(&mut self, dt: f32) {
        if self.tp.phase == TeleportPhase::Idle {
            return;
        }
        let Some(e) = self.entity() else {
            log_write!(
                "  player changed or not readable (loading?): teleport {}",
                if self.tp.phase == TeleportPhase::Waiting {
                    "dropped"
                } else {
                    "check stopped"
                }
            );
            self.tp.phase = TeleportPhase::Idle;
            return;
        };
        if e != self.tp.entity {
            self.tp.phase = TeleportPhase::Idle;
            return;
        }
        let now = self.read_val::<Vec3>(e + POS_OFF).unwrap_or_default();
        match self.tp.phase {
            TeleportPhase::Waiting => {
                if self.player_updated(e) {
                    self.apply_teleport(e);
                } else {
                    self.tp.wait_sec -= dt;
                    if self.tp.wait_sec <= 0.0 {
                        log_write!("  dropped: game did not run for {:.0} s", TELEPORT_WAIT_SEC);
                        self.tp.phase = TeleportPhase::Idle;
                    }
                }
            }
            TeleportPhase::Checking => {
                if !self.tp.drifted && dist(now, self.tp.target) > DRIFT_METERS {
                    self.tp.drifted = true;
                    log_write!(
                        "  pulled {:.1} m away from target, now at {:.2} {:.2} {:.2}",
                        dist(now, self.tp.target),
                        now.x,
                        now.y,
                        now.z
                    );
                }
                self.tp.check_sec -= dt;
                if self.tp.check_sec <= 0.0 {
                    log_write!(
                        "  1 s later at {:.2} {:.2} {:.2} ({:.1} m from target){}",
                        now.x,
                        now.y,
                        now.z,
                        dist(now, self.tp.target),
                        if self.tp.drifted { "" } else { " - stayed" }
                    );
                    self.tp.phase = TeleportPhase::Idle;
                }
            }
            TeleportPhase::Idle => {}
        }
    }

    pub fn read_funds(&self) -> Option<i32> {
        if self.process.is_null() || self.funds_ptr_off == 0 {
            return None;
        }
        let p: usize = self.read_val(self.base + self.funds_ptr_off)?;
        if p == 0 {
            return None;
        }
        let funds: i32 = self.read_val(p)?;
        if (0..=FUNDS_MAX).contains(&funds) {
            Some(funds)
        } else {
            None
        }
    }

    pub fn add_funds(&mut self, amount: i32) -> bool {
        if self.process.is_null() || self.funds_ptr_off == 0 {
            self.last_error = "Money address unavailable".to_string();
            return false;
        }
        let Some(p) = self.read_val::<usize>(self.base + self.funds_ptr_off) else {
            self.last_error = "Money address unavailable".to_string();
            return false;
        };
        if p == 0 {
            self.last_error = "Money address unavailable".to_string();
            return false;
        }
        let Some(funds) = self.read_val::<i32>(p) else {
            self.last_error = "Money address unavailable".to_string();
            return false;
        };
        if !(0..=FUNDS_MAX).contains(&funds) {
            self.last_error = "Money address unavailable".to_string();
            return false;
        }
        let next = (funds as i64 + amount as i64).clamp(0, FUNDS_MAX as i64) as i32;
        let ok = self.write_val(p, &next);
        if !ok {
            self.last_error = "Write failed: money".to_string();
        }
        ok
    }
}
