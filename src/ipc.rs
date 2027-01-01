// Complete backend coordinator & JSON-RPC IPC dispatcher for the wry frontend.

use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use serde::Serialize;
use serde_json::{json, Value};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Diagnostics::Debug::Beep;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::WindowsProgramming::{
    GetPrivateProfileIntW, GetPrivateProfileStringW, WritePrivateProfileStringW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::catalog::{self, ItemCategory, OS_CHIP_TYPE};
use crate::chips;
use crate::crash_watch::{self, Range as CrashRange};
use crate::game::damage::DAMAGE_STEPS;
use crate::game::patches::{PatchId, PatchState, ALL_PATCHES};
use crate::game::{Trainer, Vec3};
use crate::hotkeys::{self, Action, ALL_ACTIONS};
use crate::inventory::{InventoryView, CHIP_SLOTS, FUNDS_MAX, MAX_CHIP_CAPACITY, WEAPON_SLOTS};
use crate::items;
use crate::live_inventory::LiveInventory;
use crate::saves::{self, Backup, BackupKind, Slot, SlotFile};
use crate::update::{self, Updater};
use crate::waypoints;
use crate::{log, log_write, storage, version, warps};

const CF_UNICODETEXT: u32 = 13;

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_ini_int(sec: &str, key: &str, fallback: i32) -> i32 {
    let wsec = to_wide_null(sec);
    let wkey = to_wide_null(key);
    let wini = to_wide_null(&hotkeys::ini_path().to_string_lossy());
    unsafe { GetPrivateProfileIntW(wsec.as_ptr(), wkey.as_ptr(), fallback, wini.as_ptr()) as i32 }
}

fn write_ini_str(sec: &str, key: &str, val: &str) {
    let wsec = to_wide_null(sec);
    let wkey = to_wide_null(key);
    let wval = to_wide_null(val);
    let wini = to_wide_null(&hotkeys::ini_path().to_string_lossy());
    unsafe {
        WritePrivateProfileStringW(wsec.as_ptr(), wkey.as_ptr(), wval.as_ptr(), wini.as_ptr());
    }
}

fn write_ini_int(sec: &str, key: &str, val: i32) {
    write_ini_str(sec, key, &val.to_string());
}

fn read_ini_str(sec: &str, key: &str) -> String {
    let wsec = to_wide_null(sec);
    let wkey = to_wide_null(key);
    let empty = to_wide_null("");
    let wini = to_wide_null(&hotkeys::ini_path().to_string_lossy());
    let mut buf = [0u16; 64];
    let n = unsafe {
        GetPrivateProfileStringW(
            wsec.as_ptr(),
            wkey.as_ptr(),
            empty.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            wini.as_ptr(),
        )
    };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn system_lang() -> String {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    // Primary language ID 0x19 = LANG_RUSSIAN
    if (lang_id & 0x3FF) == 0x19 {
        "ru".to_string()
    } else {
        "en".to_string()
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
    let wide = to_wide_null(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if mem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(mem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(mem);
        if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
            GlobalFree(mem);
            CloseClipboard();
            return false;
        }
        CloseClipboard();
    }
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub lang: String,
    pub ui_scale: f32,
    pub sound: bool,
    pub check_updates: bool,
    pub crash_dumps: bool,
    pub reduced_motion: bool,
    pub tab: String,
    pub time_scale_preset: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: "en".to_string(),
            ui_scale: 1.0,
            sound: true,
            check_updates: true,
            crash_dumps: false,
            reduced_motion: false,
            tab: "controls".to_string(),
            time_scale_preset: 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

pub fn load_window_geometry() -> Option<WindowGeometry> {
    let w = read_ini_int("window", "w", 0);
    let h = read_ini_int("window", "h", 0);
    if w < 960 || h < 620 {
        return None;
    }
    Some(WindowGeometry {
        x: read_ini_int("window", "x", 100),
        y: read_ini_int("window", "y", 100),
        w,
        h,
        maximized: read_ini_int("window", "maximized", 0) != 0,
    })
}

pub fn save_window_geometry(g: WindowGeometry) {
    write_ini_int("window", "x", g.x);
    write_ini_int("window", "y", g.y);
    write_ini_int("window", "w", g.w);
    write_ini_int("window", "h", g.h);
    write_ini_int("window", "maximized", i32::from(g.maximized));
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastState {
    pub id: u64,
    pub text: String,
    pub positive: bool,
}

pub struct AppBackend {
    pub trainer: Trainer,
    pub live: LiveInventory,
    pub keys: hotkeys::Manager,
    pub updater: Updater,
    pub crash_watch: crash_watch::Watch,
    pub waypoints: waypoints::Store,
    pub settings: Settings,

    save_slots: Vec<Slot>,
    backups: Vec<Backup>,
    edit_slot: SlotFile,
    slot_editor_open: bool,
    slot_editor_dirty: bool,
    slot_editor_error: String,

    toast: Option<ToastState>,
    next_toast_id: u64,
    manual_update_check: bool,
    prev_attached: bool,
    quit_requested: bool,
    shutdown_done: bool,

    audio_tx: Option<Sender<bool>>,
    audio_thread: Option<JoinHandle<()>>,
}

impl Default for AppBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl AppBackend {
    pub fn new() -> Self {
        Self {
            trainer: Trainer::new(),
            live: LiveInventory::new(),
            keys: hotkeys::Manager::new(),
            updater: Updater::default(),
            crash_watch: crash_watch::Watch::new(),
            waypoints: waypoints::Store::new(),
            settings: Settings::default(),
            save_slots: Vec::new(),
            backups: Vec::new(),
            edit_slot: SlotFile::new(),
            slot_editor_open: false,
            slot_editor_dirty: false,
            slot_editor_error: String::new(),
            toast: None,
            next_toast_id: 1,
            manual_update_check: false,
            prev_attached: false,
            quit_requested: false,
            shutdown_done: false,
            audio_tx: None,
            audio_thread: None,
        }
    }

    pub fn init(&mut self) {
        let moved = storage::migrate_from_exe_folder();
        log::init();
        if moved > 0 {
            log_write!(
                "moved {moved} old files from exe folder to {}",
                log::data_dir().display()
            );
        }
        saves::auto_backup_if_changed();
        self.keys.load();
        self.load_settings();
        let _ = self.waypoints.load();
        self.refresh_saves();
        self.start_audio_worker();
        log_write!(
            "settings: crash dumps {}",
            if self.settings.crash_dumps { "on" } else { "off" }
        );
        self.keys.start();
        if self.settings.check_updates {
            self.updater.check_async();
        }
    }

    pub fn shutdown(&mut self) -> bool {
        if self.shutdown_done {
            return true;
        }
        let restored = self.trainer.restore_all();
        self.crash_watch.sync(0, false);
        self.stop_audio_worker();
        log_write!("exit");
        self.save_settings();
        if restored {
            self.shutdown_done = true;
        }
        restored
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    pub fn update_ready(&self) -> bool {
        self.updater.state() == update::State::Ready
    }

    fn start_audio_worker(&mut self) {
        if self.audio_thread.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<bool>();
        self.audio_tx = Some(tx);
        self.audio_thread = Some(thread::spawn(move || {
            while let Ok(on) = rx.recv() {
                unsafe { Beep(if on { 880 } else { 520 }, 55) };
            }
        }));
    }

    fn stop_audio_worker(&mut self) {
        self.audio_tx = None;
        if let Some(h) = self.audio_thread.take() {
            let _ = h.join();
        }
    }

    fn feedback(&self, on: bool) {
        if !self.settings.sound {
            return;
        }
        if let Some(ref tx) = self.audio_tx {
            let _ = tx.send(on);
        }
    }

    pub fn notify(&mut self, text: impl Into<String>, positive: bool) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toast = Some(ToastState {
            id,
            text: text.into(),
            positive,
        });
    }

    fn is_ru(&self) -> bool {
        self.settings.lang == "ru"
    }

    fn load_settings(&mut self) {
        self.settings.sound = read_ini_int("settings", "sound", 1) != 0;
        self.settings.check_updates = read_ini_int("settings", "check_updates", 1) != 0;
        self.settings.crash_dumps = read_ini_int("settings", "crash_dumps", 0) != 0;
        let wb = read_ini_int("settings", "last_workbench", 0).clamp(0, 4);
        self.settings.tab = match wb {
            1 => "inventory",
            2 => "teleports",
            3 => "saves",
            4 => "settings",
            _ => "controls",
        }
        .to_string();
        let ts_pct = read_ini_int("settings", "time_scale_preset", 200);
        self.settings.time_scale_preset = (ts_pct as f32 / 100.0).clamp(0.25, 4.0);
        let sc_pct = read_ini_int("settings", "ui_scale", 100);
        self.settings.ui_scale = (sc_pct as f32 / 100.0).clamp(0.90, 1.30);
        self.settings.reduced_motion = read_ini_int("settings", "reduced_motion", 0) != 0;
        let lang = read_ini_str("settings", "language");
        self.settings.lang = if lang.starts_with('r') || lang.starts_with('R') {
            "ru".to_string()
        } else if lang.starts_with('e') || lang.starts_with('E') {
            "en".to_string()
        } else {
            system_lang()
        };
    }

    pub fn save_settings(&self) {
        write_ini_int("settings", "sound", i32::from(self.settings.sound));
        write_ini_int(
            "settings",
            "check_updates",
            i32::from(self.settings.check_updates),
        );
        write_ini_int(
            "settings",
            "crash_dumps",
            i32::from(self.settings.crash_dumps),
        );
        let wb = match self.settings.tab.as_str() {
            "inventory" => 1,
            "teleports" => 2,
            "saves" => 3,
            "settings" => 4,
            _ => 0,
        };
        write_ini_int("settings", "last_workbench", wb);
        write_ini_int(
            "settings",
            "time_scale_preset",
            (self.settings.time_scale_preset * 100.0).round() as i32,
        );
        write_ini_int(
            "settings",
            "ui_scale",
            (self.settings.ui_scale * 100.0).round() as i32,
        );
        write_ini_int(
            "settings",
            "reduced_motion",
            i32::from(self.settings.reduced_motion),
        );
        write_ini_str("settings", "language", &self.settings.lang);
    }

    pub fn refresh_saves(&mut self) {
        self.save_slots = saves::current_slots();
        self.backups = saves::list_backups();
    }

    pub fn tick(&mut self, dt: f32) {
        self.trainer.tick(dt);
        let attached = self.trainer.attached();
        if !attached && self.prev_attached {
            self.live.reset();
        }
        self.prev_attached = attached;

        if self.settings.crash_dumps && attached {
            let ranges = self
                .trainer
                .caves()
                .into_iter()
                .map(|(name, start, size)| CrashRange { name, start, size })
                .collect();
            self.crash_watch.set_ranges(ranges);
        }
        self.crash_watch.sync(
            if attached { self.trainer.pid() } else { 0 },
            self.settings.crash_dumps,
        );

        if self.manual_update_check {
            match self.updater.state() {
                update::State::UpToDate => {
                    self.manual_update_check = false;
                    let msg = if self.is_ru() {
                        "Установлена последняя версия"
                    } else {
                        "Up to date"
                    };
                    self.notify(msg, true);
                }
                update::State::Available => {
                    self.manual_update_check = false;
                    let tag = self.updater.latest();
                    let msg = if self.is_ru() {
                        format!("Доступно обновление: {tag}")
                    } else {
                        format!("Update available: {tag}")
                    };
                    self.notify(msg, true);
                }
                update::State::Failed => {
                    self.manual_update_check = false;
                    let err = self.updater.error();
                    let msg = if self.is_ru() {
                        format!("Ошибка проверки: {err}")
                    } else {
                        format!("Check failed: {err}")
                    };
                    self.notify(msg, false);
                }
                _ => {}
            }
        }

        if self.keys.capturing().is_some() {
            self.keys.capture();
            return;
        }

        let pressed = self.keys.poll();
        let is = |a: Action| pressed[a as usize];

        let patch_map = [
            (Action::DoubleJump, PatchId::DoubleJump),
            (Action::AirDash, PatchId::AirDash),
            (Action::PodCooldown, PatchId::PodCooldown),
            (Action::MenuAnywhere, PatchId::MenuAnywhere),
            (Action::FastDrownWarp, PatchId::FastDrownWarp),
            (Action::PascalAI, PatchId::PascalAI),
            (Action::SaveAnywhere, PatchId::SaveAnywhere),
            (Action::InfConsumables, PatchId::InfConsumables),
            (Action::InfBuffs, PatchId::InfBuffs),
            (Action::NoCollision, PatchId::NoCollision),
            (Action::KeepSlowWalk, PatchId::KeepSlowWalk),
            (Action::A2InfBerserk, PatchId::A2InfBerserk),
            (Action::FreeFly, PatchId::FreeFly),
        ];

        if is(Action::Godmode) {
            let _ = self.do_godmode(None);
        }
        if is(Action::OneHitKill) {
            let _ = self.do_one_hit_kill(None);
        }
        if is(Action::KillWave) {
            let _ = self.do_kill_wave();
        }
        if is(Action::KillAll) {
            let _ = self.do_kill_all();
        }
        if is(Action::AutoTrial) {
            let _ = self.do_auto_trial(None);
        }
        if is(Action::FullHeal) {
            let _ = self.do_full_heal();
        }
        if is(Action::TimeScaleToggle) {
            let is_normal = (self.trainer.time_scale() - 1.0).abs() < 0.02;
            let target = if is_normal {
                self.settings.time_scale_preset
            } else {
                1.0
            };
            let _ = self.do_time_scale(target);
        }
        if is(Action::DamageCycle) {
            let cur = DAMAGE_STEPS
                .iter()
                .position(|&m| m == self.trainer.damage_multiplier())
                .unwrap_or(0);
            let next = DAMAGE_STEPS[(cur + 1) % DAMAGE_STEPS.len()];
            let _ = self.do_damage_mult(next);
        }
        for (act, pid) in patch_map {
            if is(act) {
                let _ = self.do_toggle_patch(pid, None);
            }
        }
        for slot in 0..2 {
            let save_act = if slot == 0 { Action::Save1 } else { Action::Save2 };
            let tp_act = if slot == 0 {
                Action::Teleport1
            } else {
                Action::Teleport2
            };
            if is(save_act) {
                if self.trainer.save_pos(slot) {
                    self.notify(format!("Saved slot P{}", slot + 1), true);
                    self.feedback(true);
                } else {
                    let msg = self.trainer.last_error().to_string();
                    self.notify(msg, false);
                }
            }
            if is(tp_act) {
                if !self.trainer.slot(slot).valid {
                    self.notify(format!("Slot P{} is empty", slot + 1), false);
                } else if self.trainer.teleport(slot) {
                    self.notify(format!("Teleported to P{}", slot + 1), true);
                    self.feedback(false);
                } else {
                    let msg = self.trainer.last_error().to_string();
                    self.notify(msg, false);
                }
            }
        }
    }

    fn do_toggle_patch(&mut self, id: PatchId, explicit: Option<bool>) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = if self.is_ru() {
                "Игра не запущена"
            } else {
                "Game is not running"
            };
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        let name = self.trainer.get_patch(id).name;
        if self.trainer.get_patch(id).state == PatchState::Missing {
            let msg = format!("{name}: not available in this game build");
            self.notify(&msg, false);
            return Err(msg);
        }
        let ok = match explicit {
            Some(on) => self.trainer.set_patch(id, on),
            None => self.trainer.toggle_patch(id),
        };
        if !ok {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            return Err(err);
        }
        let on = self.trainer.get_patch(id).state == PatchState::On;
        self.notify(format!("{name} — {}", if on { "on" } else { "off" }), on);
        self.feedback(on);
        Ok(json!({ "id": id.id(), "on": on }))
    }

    fn do_godmode(&mut self, explicit: Option<bool>) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        let next = explicit.unwrap_or(!self.trainer.godmode());
        let ok = self.trainer.set_godmode(next);
        if ok {
            self.notify(if next { "Godmode — on" } else { "Godmode — off" }, next);
        } else {
            let err = self.trainer.last_error().to_string();
            self.notify(err, false);
        }
        self.feedback(next);
        Ok(json!({ "on": self.trainer.godmode() }))
    }

    fn do_one_hit_kill(&mut self, explicit: Option<bool>) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        let next = explicit.unwrap_or(!self.trainer.one_hit_kill());
        if !self.trainer.set_one_hit_kill(next) {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            return Err(err);
        }
        self.notify(
            if next { "One-hit kill — on" } else { "One-hit kill — off" },
            next,
        );
        self.feedback(next);
        Ok(json!({ "on": next }))
    }

    fn do_damage_mult(&mut self, mult: i32) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        if !self.trainer.set_damage_multiplier(mult) {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            return Err(err);
        }
        let actual = self.trainer.damage_multiplier();
        self.notify(
            if actual == 1 {
                "Damage — normal".to_string()
            } else {
                format!("Damage ×{actual}")
            },
            actual > 1,
        );
        self.feedback(actual > 1);
        Ok(json!({ "mult": actual }))
    }

    fn do_kill_wave(&mut self) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        if self.trainer.kill_wave() {
            self.notify("Wave cleared", true);
            self.feedback(true);
            Ok(Value::Null)
        } else {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            Err(err)
        }
    }

    fn do_kill_all(&mut self) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        if self.trainer.kill_all() {
            self.notify("All enemies killed", true);
            self.feedback(true);
            Ok(Value::Null)
        } else {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            Err(err)
        }
    }

    fn do_auto_trial(&mut self, explicit: Option<bool>) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        let next = explicit.unwrap_or(!self.trainer.auto_trial());
        if !self.trainer.set_auto_trial(next) {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            return Err(err);
        }
        self.notify(
            if next { "Auto-skip trials — on" } else { "Auto-skip trials — off" },
            next,
        );
        self.feedback(next);
        Ok(json!({ "on": next }))
    }

    fn do_full_heal(&mut self) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        if self.trainer.full_heal() {
            self.notify("HP restored", true);
            self.feedback(true);
            Ok(Value::Null)
        } else {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            Err(err)
        }
    }

    fn do_time_scale(&mut self, scale: f32) -> Result<Value, String> {
        if !self.trainer.attached() {
            let msg = "Game is not running";
            self.notify(msg, false);
            return Err(msg.to_string());
        }
        if !self.trainer.set_time_scale(scale) {
            let err = self.trainer.last_error().to_string();
            self.notify(&err, false);
            return Err(err);
        }
        let actual = self.trainer.time_scale();
        if (actual - 1.0).abs() > 0.05 {
            self.settings.time_scale_preset = actual;
            self.save_settings();
        }
        self.notify(format!("Game speed {actual:.2}×"), (actual - 1.0).abs() > 0.01);
        self.feedback((actual - 1.0).abs() > 0.01);
        Ok(json!({ "scale": actual }))
    }

    pub fn build_snapshot(&self) -> Value {
        let snap = self.trainer.snapshot();
        let patches: Vec<Value> = ALL_PATCHES
            .iter()
            .enumerate()
            .map(|(i, &pid)| {
                let p = self.trainer.get_patch(pid);
                json!({
                    "id": pid.id(),
                    "index": i,
                    "name": p.name,
                    "state": p.state,
                    "available": matches!(p.state, PatchState::On | PatchState::Off),
                })
            })
            .collect();

        let capturing = self.keys.capturing();
        let hotkeys_json: Vec<Value> = ALL_ACTIONS
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = self.keys.bind(a);
                let conflict = self.keys.conflicts(a).map(|c| c.id());
                json!({
                    "id": a.id(),
                    "index": i,
                    "label": self.keys.label(a),
                    "vk": b.vk,
                    "ctrl": b.ctrl,
                    "shift": b.shift,
                    "alt": b.alt,
                    "capturing": capturing == Some(a),
                    "conflictWith": conflict,
                })
            })
            .collect();

        let god_state = self.trainer.get_patch(PatchId::Godmode).state;
        let slot_editor = json!({
            "open": self.slot_editor_open && self.edit_slot.loaded(),
            "slotIndex": self.edit_slot.index(),
            "dirty": self.slot_editor_dirty,
            "name": if self.edit_slot.loaded() { self.edit_slot.name() } else { String::new() },
            "level": if self.edit_slot.loaded() { self.edit_slot.level() } else { 1 },
            "exp": if self.edit_slot.loaded() { self.edit_slot.exp() } else { 0 },
            "money": if self.edit_slot.loaded() { self.edit_slot.money() } else { 0 },
            "chipCapacity": if self.edit_slot.loaded() { self.edit_slot.chip_capacity() } else { 40 },
            "chipsUsed": if self.edit_slot.loaded() { self.edit_slot.chips_used() } else { 0 },
            "error": self.slot_editor_error,
        });

        let diag_entries = self.trainer.diagnostics();
        let diag_report = self.trainer.report(true);

        json!({
            "attached": snap.attached,
            "pid": snap.pid,
            "exeName": self.trainer.exe_name(),
            "base": format!("0x{:X}", self.trainer.base()),
            "moduleSize": self.trainer.module_size(),
            "peTimestamp": self.trainer.pe_timestamp(),
            "playerFound": snap.player_found,
            "hasHp": snap.has_hp,
            "hp": snap.hp,
            "maxHp": snap.max_hp,
            "hasLevel": snap.has_level,
            "level": snap.level,
            "exp": snap.exp,
            "maxLevel": snap.max_level,
            "hasFunds": snap.has_funds,
            "funds": snap.funds,
            "hasPos": snap.has_pos,
            "pos": snap.pos,
            "activeCount": snap.active_count,
            "missingCount": snap.missing_count,
            "patches": patches,
            "godmode": self.trainer.godmode(),
            "godmodePatchAvailable": matches!(god_state, PatchState::On | PatchState::Off),
            "oneHitKill": self.trainer.one_hit_kill(),
            "damageAvailable": self.trainer.damage_available(),
            "damageMult": self.trainer.damage_multiplier(),
            "trialAvailable": self.trainer.trial_available(),
            "autoTrial": self.trainer.auto_trial(),
            "killAllAvailable": self.trainer.kill_all_available(),
            "timeScaleAvailable": self.trainer.time_scale_available(),
            "timeScale": self.trainer.time_scale(),
            "timeScalePreset": self.settings.time_scale_preset,
            "freeFlyAvailable": self.trainer.free_fly_available(),
            "freeFlySpeed": self.trainer.free_fly_speed(),
            "a2BerserkAvailable": self.trainer.a2_berserk_available(),
            "podLevelsAvailable": self.trainer.pod_levels_available(),
            "hasPodLevels": snap.has_pod_levels,
            "podLevels": snap.pod_levels,
            "chipCapacityAvailable": self.trainer.chip_capacity_available(),
            "hasChipCapacity": snap.has_chip_capacity,
            "chipCapacity": snap.chip_capacity,
            "chipCapacityBits": snap.chip_capacity_bits,
            "tpSlots": [self.trainer.slot(0), self.trainer.slot(1)],
            "slots": self.save_slots,
            "backups": self.backups,
            "slotEditor": slot_editor,
            "hotkeys": hotkeys_json,
            "capturingHotkey": capturing.map(|a| a.id()),
            "settings": {
                "lang": self.settings.lang,
                "uiScale": self.settings.ui_scale,
                "sound": self.settings.sound,
                "checkUpdates": self.settings.check_updates,
                "crashDumps": self.settings.crash_dumps,
                "crashWatchActive": self.crash_watch.active(),
                "crashDumpsCount": self.crash_watch.dumps(),
                "reducedMotion": self.settings.reduced_motion,
                "tab": self.settings.tab,
                "timeScalePreset": self.settings.time_scale_preset,
            },
            "update": {
                "state": self.updater.state(),
                "version": version::VERSION,
                "latest": self.updater.latest(),
                "buildCommit": self.updater.own_commit(),
                "latestCommit": self.updater.release_commit(),
                "error": self.updater.error(),
            },
            "toast": self.toast,
            "diagnostics": diag_entries,
            "diagnosticsReport": diag_report,
        })
    }

    fn inv_get(&mut self, scope: &str) -> Result<Value, String> {
        let is_live = scope != "slot";
        if is_live {
            if !self.trainer.attached() || !self.live.sync(&self.trainer, 0.25) {
                return Ok(json!({
                    "scope": "live",
                    "ready": false,
                    "slotIndex": -1,
                    "dirty": false,
                    "items": [],
                    "weapons": [],
                    "chips": [],
                    "chipTypes": Self::chip_types_json(),
                    "pods": [],
                }));
            }
            let snap = self.trainer.snapshot().clone();
            let pod_avail = self.trainer.pod_levels_available();
            let mut v = self.live.view(&mut self.trainer);
            Ok(Self::serialize_inv(
                "live",
                -1,
                false,
                snap.level,
                snap.exp,
                if snap.max_level > 0 { snap.max_level } else { 99 },
                snap.funds,
                pod_avail,
                snap.pod_levels,
                &mut v,
            ))
        } else {
            if !self.slot_editor_open || !self.edit_slot.loaded() {
                return Ok(json!({
                    "scope": "slot",
                    "ready": false,
                    "slotIndex": -1,
                    "dirty": false,
                    "items": [],
                    "weapons": [],
                    "chips": [],
                    "chipTypes": Self::chip_types_json(),
                    "pods": [],
                }));
            }
            let idx = self.edit_slot.index();
            let lv = self.edit_slot.level();
            let exp = self.edit_slot.exp();
            let money = self.edit_slot.money();
            let dirty = self.slot_editor_dirty;
            Ok(Self::serialize_inv(
                "slot",
                idx,
                dirty,
                lv,
                exp,
                99,
                money,
                false,
                [1, 1, 1],
                &mut self.edit_slot,
            ))
        }
    }

    fn chip_types_json() -> Vec<Value> {
        chips::TYPES
            .iter()
            .enumerate()
            .map(|(i, t)| {
                json!({
                    "index": i,
                    "typeId": t.type_id,
                    "baseCode": t.base_code,
                    "baseId": t.base_id,
                    "minWeight": t.weight,
                    "hasLevels": t.levels,
                    "isOs": t.type_id == OS_CHIP_TYPE,
                    "nameEn": t.name,
                    "nameRu": catalog::chip_name_ru(t),
                })
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn serialize_inv(
        scope: &str,
        slot_index: i32,
        dirty: bool,
        level: i32,
        exp: i32,
        max_level: i32,
        money: i32,
        pod_levels_available: bool,
        pod_levels: [i32; 3],
        v: &mut dyn InventoryView,
    ) -> Value {
        let items_json: Vec<Value> = items::ITEMS
            .iter()
            .map(|e| {
                let slot = v.find_item_slot(e.id);
                let qty = slot.map(|s| v.item_count(s)).unwrap_or(0);
                json!({
                    "id": e.id,
                    "nameEn": e.name,
                    "nameRu": catalog::item_name_ru(e.id),
                    "category": catalog::categorize_item(e.id).as_str(),
                    "slot": slot.map(|s| s as i32).unwrap_or(-1),
                    "qty": qty,
                    "risky": catalog::risky_item(e.id),
                })
            })
            .collect();

        let weapons_json: Vec<Value> = items::WEAPONS
            .iter()
            .map(|w| {
                let slot = v.find_weapon_slot(w.id);
                let lv = slot.map(|s| v.weapon_level(s)).unwrap_or(0);
                json!({
                    "id": w.id,
                    "nameEn": w.name,
                    "nameRu": catalog::weapon_name_ru(w.id),
                    "kind": catalog::categorize_weapon(w.id).as_str(),
                    "slot": slot.map(|s| s as i32).unwrap_or(-1),
                    "owned": slot.is_some(),
                    "level": lv,
                })
            })
            .collect();

        let mut chips_json = Vec::new();
        for slot in 0..CHIP_SLOTS {
            if let Some(ci) = v.read_chip(slot) {
                let found = chips::find_type_by_id(ci.type_id);
                let (type_idx, name_en, name_ru, has_levels, min_weight) = match found {
                    Some((ti, t)) => (
                        ti as i32,
                        t.name,
                        catalog::chip_name_ru(t),
                        t.levels,
                        t.weight,
                    ),
                    None => (-1, "Unknown Chip", "Неизвестный чип", false, ci.weight),
                };
                chips_json.push(json!({
                    "slot": ci.slot,
                    "typeId": ci.type_id,
                    "typeIndex": type_idx,
                    "nameEn": name_en,
                    "nameRu": name_ru,
                    "level": ci.level,
                    "hasLevels": has_levels,
                    "weight": ci.weight,
                    "minWeight": min_weight,
                    "equipped": ci.equipped(),
                    "sets": ci.sets_label(),
                }));
            }
        }

        let pods_json: Vec<Value> = chips::PODS
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "index": i,
                    "id": p.id,
                    "nameEn": p.name,
                    "nameRu": catalog::pod_name_ru(i),
                    "owned": v.has_pod(i),
                })
            })
            .collect();

        json!({
            "scope": scope,
            "ready": true,
            "slotIndex": slot_index,
            "dirty": dirty,
            "level": level,
            "exp": exp,
            "maxLevel": max_level,
            "money": money,
            "chipCapacity": v.chip_capacity(),
            "chipCapacityBits": v.chip_capacity_bits(),
            "chipsUsed": v.chips_used(),
            "chipSlotsMax": CHIP_SLOTS,
            "podLevelsAvailable": pod_levels_available,
            "podLevels": pod_levels,
            "items": items_json,
            "weapons": weapons_json,
            "chips": chips_json,
            "chipTypes": Self::chip_types_json(),
            "pods": pods_json,
        })
    }

    fn with_inv<F, R>(&mut self, scope: &str, batch: bool, f: F) -> Result<R, String>
    where
        F: FnOnce(&mut dyn InventoryView) -> Result<R, String>,
    {
        if scope != "slot" {
            if !self.trainer.attached() || !self.live.sync(&self.trainer, 0.0) {
                return Err("Live inventory unavailable".to_string());
            }
            if batch {
                self.live.begin_batch();
            }
            let res = {
                let mut v = self.live.view(&mut self.trainer);
                f(&mut v)
            };
            if batch {
                self.live.end_batch(&mut self.trainer);
            }
            res
        } else {
            if !self.slot_editor_open || !self.edit_slot.loaded() {
                return Err("No save slot open".to_string());
            }
            let res = f(&mut self.edit_slot);
            if res.is_ok() {
                self.slot_editor_dirty = true;
            }
            res
        }
    }

    pub fn handle_request(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        let scope = params.get("scope").and_then(|v| v.as_str()).unwrap_or("live");
        match method {
            "state.snapshot" => Ok(self.build_snapshot()),

            // --- Controls
            "controls.toggle_patch" => {
                let id_str = params
                    .get("id")
                    .and_then(|v| v.as_str())
                    .ok_or("missing patch id")?;
                let pid = PatchId::from_id(id_str).ok_or("unknown patch id")?;
                let on = params.get("on").and_then(|v| v.as_bool());
                self.do_toggle_patch(pid, on)
            }
            "controls.godmode" => {
                let on = params.get("on").and_then(|v| v.as_bool());
                self.do_godmode(on)
            }
            "controls.one_hit_kill" => {
                let on = params.get("on").and_then(|v| v.as_bool());
                self.do_one_hit_kill(on)
            }
            "controls.damage_mult" => {
                let mult = params
                    .get("mult")
                    .and_then(|v| v.as_i64())
                    .ok_or("missing mult")? as i32;
                self.do_damage_mult(mult)
            }
            "controls.kill_wave" => self.do_kill_wave(),
            "controls.kill_all" => self.do_kill_all(),
            "controls.auto_trial" => {
                let on = params.get("on").and_then(|v| v.as_bool());
                self.do_auto_trial(on)
            }
            "controls.full_heal" => self.do_full_heal(),
            "controls.time_scale" => {
                let scale = params
                    .get("scale")
                    .and_then(|v| v.as_f64())
                    .ok_or("missing scale")? as f32;
                self.do_time_scale(scale)
            }
            "controls.free_fly_speed" => {
                let speed = params
                    .get("speed")
                    .and_then(|v| v.as_f64())
                    .ok_or("missing speed")? as f32;
                self.trainer.set_free_fly_speed(speed);
                Ok(json!({ "speed": self.trainer.free_fly_speed() }))
            }
            "controls.turn_off_all" => {
                let ok = self.trainer.restore_all();
                self.notify(
                    if ok {
                        "All overrides disabled".to_string()
                    } else {
                        self.trainer.last_error().to_string()
                    },
                    ok,
                );
                self.feedback(false);
                if ok {
                    Ok(Value::Null)
                } else {
                    Err(self.trainer.last_error().to_string())
                }
            }
            "controls.unload" => {
                self.quit_requested = true;
                Ok(Value::Null)
            }

            // --- Inventory
            "inv.get" => self.inv_get(scope),
            "inv.set_item" => {
                let id = params.get("id").and_then(|v| v.as_i64()).ok_or("missing id")? as i32;
                let count = params
                    .get("count")
                    .and_then(|v| v.as_i64())
                    .ok_or("missing count")? as i32;
                self.with_inv(scope, false, |v| {
                    if count <= 0 {
                        if let Some(slot) = v.find_item_slot(id) {
                            v.set_item_count(slot, 0);
                        }
                        Ok(json!({ "id": id, "count": 0 }))
                    } else if let Some(slot) = v.find_item_slot(id) {
                        let clamped = count.min(99);
                        v.set_item_count(slot, clamped);
                        Ok(json!({ "id": id, "count": clamped }))
                    } else if v.give_item(id, count) {
                        Ok(json!({ "id": id, "count": count.min(99) }))
                    } else {
                        Err("Inventory is full".to_string())
                    }
                })
            }
            "inv.give_all_category" => {
                let cat_str = params
                    .get("category")
                    .and_then(|v| v.as_str())
                    .ok_or("missing category")?;
                let cat = ItemCategory::from_str(cat_str).ok_or("unknown category")?;
                let qty = params
                    .get("qty")
                    .and_then(|v| v.as_i64())
                    .map(|q| q as i32)
                    .unwrap_or(if cat == ItemCategory::Cosmetics { 1 } else { 99 });
                let given = self.with_inv(scope, true, |v| {
                    let mut n = 0;
                    for e in items::ITEMS {
                        if catalog::categorize_item(e.id) != cat || catalog::risky_item(e.id) {
                            continue;
                        }
                        if v.give_item(e.id, qty) {
                            n += 1;
                        }
                    }
                    Ok(n)
                })?;
                self.notify(format!("Given {given} items"), given > 0);
                self.feedback(given > 0);
                Ok(json!({ "given": given }))
            }
            "inv.unlock_weapon" => {
                let id = params.get("id").and_then(|v| v.as_i64()).ok_or("missing id")? as i32;
                let level = params
                    .get("level")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1) as i32;
                self.with_inv(scope, false, |v| {
                    if v.unlock_weapon(id, level) {
                        Ok(json!({ "id": id, "level": level.clamp(1, 4) }))
                    } else {
                        Err("Weapon slots full".to_string())
                    }
                })
            }
            "inv.set_weapon_level" => {
                let level = params
                    .get("level")
                    .and_then(|v| v.as_i64())
                    .ok_or("missing level")? as i32;
                let slot_opt = params.get("slot").and_then(|v| v.as_i64());
                let id_opt = params.get("id").and_then(|v| v.as_i64());
                self.with_inv(scope, false, |v| {
                    let slot = if let Some(s) = slot_opt {
                        if s < 0 {
                            return Err("invalid weapon slot".to_string());
                        }
                        s as usize
                    } else if let Some(id) = id_opt {
                        v.find_weapon_slot(id as i32)
                            .ok_or_else(|| "weapon not owned".to_string())?
                    } else {
                        return Err("missing slot or id".to_string());
                    };
                    v.set_weapon_level(slot, level);
                    Ok(json!({ "level": level.clamp(1, 4) }))
                })
            }
            "inv.unlock_all_weapons" => {
                let unlocked = self.with_inv(scope, true, |v| {
                    let mut n = 0;
                    for w in items::WEAPONS {
                        if !v.has_weapon(w.id) && v.unlock_weapon(w.id, 1) {
                            n += 1;
                        }
                    }
                    Ok(n)
                })?;
                self.notify(format!("Unlocked {unlocked} weapons"), unlocked > 0);
                self.feedback(unlocked > 0);
                Ok(json!({ "unlocked": unlocked }))
            }
            "inv.max_all_weapons" => {
                let maxed = self.with_inv(scope, true, |v| {
                    let mut n = 0;
                    for i in 0..WEAPON_SLOTS {
                        if v.weapon_id(i) >= 1000 && v.weapon_level(i) < 4 {
                            v.set_weapon_level(i, 4);
                            n += 1;
                        }
                    }
                    Ok(n)
                })?;
                self.notify(format!("Upgraded {maxed} weapons to Lv.4"), true);
                self.feedback(true);
                Ok(json!({ "maxed": maxed }))
            }
            "inv.chip_set_min" => {
                let slot = params
                    .get("slot")
                    .and_then(|v| v.as_u64())
                    .ok_or("missing slot")? as usize;
                let weight = self.with_inv(scope, false, |v| {
                    let ci = v.read_chip(slot).ok_or("chip slot empty")?;
                    let (_, t) = chips::find_type_by_id(ci.type_id).ok_or("unknown chip type")?;
                    if !v.set_chip_weight(slot, t.weight) {
                        return Err("cannot set chip weight".to_string());
                    }
                    Ok(t.weight)
                })?;
                self.notify("Chip optimized to minimum cost", true);
                Ok(json!({ "slot": slot, "weight": weight }))
            }
            "inv.chip_delete" => {
                let slot = params
                    .get("slot")
                    .and_then(|v| v.as_u64())
                    .ok_or("missing slot")? as usize;
                let force = params.get("force").and_then(|v| v.as_bool()).unwrap_or(true);
                self.with_inv(scope, false, |v| {
                    if v.delete_chip(slot, force) {
                        Ok(())
                    } else {
                        Err("cannot delete chip".to_string())
                    }
                })?;
                self.notify("Chip deleted", true);
                Ok(json!({ "slot": slot }))
            }
            "inv.chip_add" => {
                let type_idx = params
                    .get("typeIndex")
                    .and_then(|v| v.as_u64())
                    .ok_or("missing typeIndex")? as usize;
                let level = params.get("level").and_then(|v| v.as_i64()).unwrap_or(8) as i32;
                let weight = params
                    .get("weight")
                    .and_then(|v| v.as_i64())
                    .map(|w| w as i32);
                let t = chips::TYPES.get(type_idx).ok_or("invalid chip typeIndex")?;
                self.with_inv(scope, false, |v| {
                    if v.give_chip(t, level, weight) {
                        Ok(())
                    } else {
                        Err("Chip storage is full".to_string())
                    }
                })?;
                self.notify("Chip added", true);
                self.feedback(true);
                Ok(json!({ "added": true }))
            }
            "inv.chip_add_all" => {
                let added = self.with_inv(scope, true, |v| {
                    let mut n = 0;
                    for t in chips::TYPES {
                        if t.type_id == OS_CHIP_TYPE {
                            continue;
                        }
                        let lv = if t.levels { 8 } else { 0 };
                        if v.has_chip(t, lv) {
                            continue;
                        }
                        if !v.give_chip(t, lv, None) {
                            break;
                        }
                        n += 1;
                    }
                    Ok(n)
                })?;
                self.notify(format!("Added {added} chips"), added > 0);
                self.feedback(added > 0);
                Ok(json!({ "added": added }))
            }
            "inv.chip_unlock_128" => {
                if scope != "slot" && self.trainer.chip_capacity_available() {
                    if self.trainer.unlock_max_chip_capacity() {
                        self.live.mark_dirty();
                        self.notify("Chip storage unlocked to 128", true);
                        Ok(json!({ "capacity": MAX_CHIP_CAPACITY }))
                    } else {
                        let err = self.trainer.last_error().to_string();
                        self.notify(&err, false);
                        Err(err)
                    }
                } else {
                    self.with_inv(scope, false, |v| {
                        v.unlock_max_chip_capacity();
                        Ok(())
                    })?;
                    self.notify("Chip storage unlocked to 128", true);
                    Ok(json!({ "capacity": MAX_CHIP_CAPACITY }))
                }
            }
            "inv.pod_level" => {
                let pod_idx = params
                    .get("podIndex")
                    .and_then(|v| v.as_u64())
                    .ok_or("missing podIndex")? as usize;
                let level = params
                    .get("level")
                    .and_then(|v| v.as_i64())
                    .ok_or("missing level")? as i32;
                if self.trainer.set_pod_level(pod_idx, level) {
                    self.notify(
                        format!(
                            "Pod {} set to Lv.{}",
                            (b'A' + pod_idx.min(2) as u8) as char,
                            level.clamp(1, 4)
                        ),
                        true,
                    );
                    Ok(json!({ "podIndex": pod_idx, "level": level.clamp(1, 4) }))
                } else {
                    let err = self.trainer.last_error().to_string();
                    self.notify(&err, false);
                    Err(err)
                }
            }
            "inv.pod_program_toggle" => {
                let pod_idx = params
                    .get("podIndex")
                    .and_then(|v| v.as_u64())
                    .ok_or("missing podIndex")? as usize;
                if pod_idx >= chips::PODS.len() {
                    return Err("invalid podIndex".to_string());
                }
                self.with_inv(scope, false, |v| {
                    v.give_pod(pod_idx);
                    Ok(())
                })?;
                Ok(json!({ "podIndex": pod_idx, "owned": true }))
            }
            "inv.unlock_all_pods" => {
                let given = self.with_inv(scope, true, |v| {
                    let mut n = 0;
                    for i in 0..chips::PODS.len() {
                        if !v.has_pod(i) {
                            v.give_pod(i);
                            n += 1;
                        }
                    }
                    Ok(n)
                })?;
                self.notify(format!("Unlocked {given} Pod programs"), true);
                self.feedback(true);
                Ok(json!({ "given": given }))
            }
            "inv.set_level" => {
                let level = params
                    .get("level")
                    .and_then(|v| v.as_i64())
                    .ok_or("missing level")? as i32;
                if scope != "slot" {
                    if self.trainer.set_level(level) {
                        self.notify(format!("Level set to {level}"), true);
                        Ok(json!({ "level": level }))
                    } else {
                        let err = self.trainer.last_error().to_string();
                        self.notify(&err, false);
                        Err(err)
                    }
                } else {
                    if !self.slot_editor_open || !self.edit_slot.loaded() {
                        return Err("No save slot open".to_string());
                    }
                    self.edit_slot.set_level(level);
                    self.slot_editor_dirty = true;
                    let lv = self.edit_slot.level();
                    self.notify(format!("Level set to {lv}"), true);
                    Ok(json!({ "level": lv }))
                }
            }
            "inv.set_money" => {
                let max = params.get("max").and_then(|v| v.as_bool()).unwrap_or(false);
                let add = params.get("add").and_then(|v| v.as_i64()).map(|a| a as i32);
                let money = params
                    .get("money")
                    .and_then(|v| v.as_i64())
                    .map(|m| m as i32);
                if scope != "slot" {
                    let ok = if max {
                        self.trainer.set_funds_max()
                    } else if let Some(delta) = add {
                        self.trainer.add_funds(delta)
                    } else if let Some(target) = money {
                        let cur = self.trainer.read_funds().ok_or("Money address unavailable")?;
                        self.trainer.add_funds(target.clamp(0, FUNDS_MAX) - cur)
                    } else {
                        return Err("missing money/add/max".to_string());
                    };
                    if ok {
                        let cur = self.trainer.read_funds().unwrap_or(0);
                        self.notify(format!("Funds: {cur} G"), true);
                        Ok(json!({ "money": cur }))
                    } else {
                        let err = self.trainer.last_error().to_string();
                        self.notify(&err, false);
                        Err(err)
                    }
                } else {
                    if !self.slot_editor_open || !self.edit_slot.loaded() {
                        return Err("No save slot open".to_string());
                    }
                    let next = if max {
                        FUNDS_MAX
                    } else if let Some(delta) = add {
                        (self.edit_slot.money() as i64 + delta as i64).clamp(0, FUNDS_MAX as i64)
                            as i32
                    } else if let Some(target) = money {
                        target.clamp(0, FUNDS_MAX)
                    } else {
                        return Err("missing money/add/max".to_string());
                    };
                    self.edit_slot.set_money(next);
                    self.slot_editor_dirty = true;
                    self.notify(format!("Funds: {next} G"), true);
                    Ok(json!({ "money": next }))
                }
            }
            "inv.bulk_kit" => {
                let kit = params
                    .get("kit")
                    .and_then(|v| v.as_str())
                    .ok_or("missing kit")?;
                let given = match kit {
                    "materials" => self.with_inv(scope, true, |v| {
                        let mut n = 0;
                        for e in items::ITEMS {
                            if catalog::categorize_item(e.id) == ItemCategory::Materials
                                && !catalog::risky_item(e.id)
                                && v.give_item(e.id, 99)
                            {
                                n += 1;
                            }
                        }
                        Ok(n)
                    })?,
                    "consumables" => self.with_inv(scope, true, |v| {
                        let mut n = 0;
                        for e in items::ITEMS {
                            let cat = catalog::categorize_item(e.id);
                            if (cat == ItemCategory::Recovery || cat == ItemCategory::Buffs)
                                && !catalog::risky_item(e.id)
                                && v.give_item(e.id, 99)
                            {
                                n += 1;
                            }
                        }
                        Ok(n)
                    })?,
                    "chips" => self.with_inv(scope, true, |v| {
                        let mut n = 0;
                        for t in chips::TYPES {
                            if t.type_id == OS_CHIP_TYPE {
                                continue;
                            }
                            let lv = if t.levels { 8 } else { 0 };
                            if !v.has_chip(t, lv) {
                                if !v.give_chip(t, lv, None) {
                                    break;
                                }
                                n += 1;
                            }
                        }
                        Ok(n)
                    })?,
                    "pods" => self.with_inv(scope, true, |v| {
                        let mut n = 0;
                        for i in 0..chips::PODS.len() {
                            if !v.has_pod(i) {
                                v.give_pod(i);
                                n += 1;
                            }
                        }
                        Ok(n)
                    })?,
                    "cosmetics" => self.with_inv(scope, true, |v| {
                        let mut n = 0;
                        for e in items::ITEMS {
                            if catalog::categorize_item(e.id) == ItemCategory::Cosmetics
                                && !catalog::risky_item(e.id)
                                && v.give_item(e.id, 1)
                            {
                                n += 1;
                            }
                        }
                        Ok(n)
                    })?,
                    _ => return Err("unknown bulk kit".to_string()),
                };
                self.notify(format!("Bulk kit applied ({given})"), given > 0);
                self.feedback(given > 0);
                Ok(json!({ "given": given }))
            }

            // --- Teleports
            "tp.list" => Ok(json!({
                "locations": warps::LOCATIONS,
                "arenas": warps::ARENAS,
                "redDots": warps::RED_DOTS,
                "aEnding": warps::A_ENDING,
                "custom": self.waypoints.list(),
                "tpSlots": [self.trainer.slot(0), self.trainer.slot(1)],
            })),
            "tp.warp" => {
                let x = params.get("x").and_then(|v| v.as_f64()).ok_or("missing x")? as f32;
                let y = params.get("y").and_then(|v| v.as_f64()).ok_or("missing y")? as f32;
                let z = params.get("z").and_then(|v| v.as_f64()).ok_or("missing z")? as f32;
                let name = params.get("name").and_then(|v| v.as_str());
                if self.trainer.teleport_to(Vec3 { x, y, z }) {
                    let msg = match name {
                        Some(n) if !n.is_empty() => format!("Teleporting to {n}"),
                        _ => format!("Teleporting to {x:.1}, {y:.1}, {z:.1}"),
                    };
                    self.notify(msg, true);
                    self.feedback(false);
                    Ok(Value::Null)
                } else {
                    let err = self.trainer.last_error().to_string();
                    self.notify(&err, false);
                    Err(err)
                }
            }
            "tp.save_slot" => {
                let slot = params.get("slot").and_then(|v| v.as_u64()).ok_or("missing slot")? as usize;
                if self.trainer.save_pos(slot) {
                    let pos = self.trainer.slot(slot).pos;
                    self.notify(format!("Saved point P{}", slot + 1), true);
                    self.feedback(true);
                    Ok(json!({ "slot": slot, "pos": pos }))
                } else {
                    let err = self.trainer.last_error().to_string();
                    self.notify(&err, false);
                    Err(err)
                }
            }
            "tp.go_slot" => {
                let slot = params.get("slot").and_then(|v| v.as_u64()).ok_or("missing slot")? as usize;
                if !self.trainer.slot(slot).valid {
                    let msg = format!("Point P{} is empty", slot + 1);
                    self.notify(&msg, false);
                    return Err(msg);
                }
                if self.trainer.teleport(slot) {
                    self.notify(format!("Teleporting to P{}", slot + 1), true);
                    self.feedback(false);
                    Ok(json!({ "slot": slot }))
                } else {
                    let err = self.trainer.last_error().to_string();
                    self.notify(&err, false);
                    Err(err)
                }
            }
            "tp.add_waypoint" => {
                let name = params.get("name").and_then(|v| v.as_str()).ok_or("missing name")?;
                let x = params.get("x").and_then(|v| v.as_f64()).ok_or("missing x")? as f32;
                let y = params.get("y").and_then(|v| v.as_f64()).ok_or("missing y")? as f32;
                let z = params.get("z").and_then(|v| v.as_f64()).ok_or("missing z")? as f32;
                self.waypoints.add(name, x, y, z)?;
                self.notify(format!("Waypoint saved: {}", name.trim()), true);
                self.feedback(true);
                Ok(json!({ "waypoints": self.waypoints.list() }))
            }
            "tp.rename_waypoint" => {
                let index = params.get("index").and_then(|v| v.as_u64()).ok_or("missing index")? as usize;
                let name = params.get("name").and_then(|v| v.as_str()).ok_or("missing name")?;
                self.waypoints.rename(index, name)?;
                self.notify("Waypoint renamed", true);
                Ok(json!({ "waypoints": self.waypoints.list() }))
            }
            "tp.delete_waypoint" => {
                let index = params.get("index").and_then(|v| v.as_u64()).ok_or("missing index")? as usize;
                self.waypoints.remove(index)?;
                self.notify("Waypoint deleted", true);
                Ok(json!({ "waypoints": self.waypoints.list() }))
            }

            // --- Saves
            "saves.refresh" => {
                self.refresh_saves();
                Ok(json!({ "slots": self.save_slots, "backups": self.backups }))
            }
            "saves.backup_now" => {
                saves::make_backup(BackupKind::Manual).map_err(|e| {
                    self.notify(&e, false);
                    e
                })?;
                self.refresh_saves();
                self.notify("Backup created", true);
                self.feedback(true);
                Ok(json!({ "slots": self.save_slots, "backups": self.backups }))
            }
            "saves.open_folder" => {
                let dir = saves::save_dir();
                let wopen = to_wide_null("open");
                let wdir = to_wide_null(&dir.to_string_lossy());
                unsafe {
                    ShellExecuteW(
                        std::ptr::null_mut(),
                        wopen.as_ptr(),
                        wdir.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        SW_SHOWNORMAL,
                    );
                }
                Ok(Value::Null)
            }
            "saves.restore_backup" => {
                let id = params.get("id").and_then(|v| v.as_str()).ok_or("missing id")?;
                let backup = self
                    .backups
                    .iter()
                    .find(|b| b.id == id)
                    .cloned()
                    .ok_or("backup not found")?;
                saves::restore(&backup).map_err(|e| {
                    self.notify(&e, false);
                    e
                })?;
                self.refresh_saves();
                self.notify("Backup restored", true);
                self.feedback(true);
                Ok(json!({ "slots": self.save_slots, "backups": self.backups }))
            }
            "saves.delete_backup" => {
                let id = params.get("id").and_then(|v| v.as_str()).ok_or("missing id")?;
                let backup = self
                    .backups
                    .iter()
                    .find(|b| b.id == id)
                    .cloned()
                    .ok_or("backup not found")?;
                saves::remove(&backup).map_err(|e| {
                    self.notify(&e, false);
                    e
                })?;
                self.refresh_saves();
                self.notify("Backup deleted", true);
                Ok(json!({ "slots": self.save_slots, "backups": self.backups }))
            }
            "saves.open_editor" => {
                let slot = params.get("slot").and_then(|v| v.as_u64()).ok_or("missing slot")? as usize;
                self.edit_slot.load(slot).map_err(|e| {
                    self.notify(&e, false);
                    e
                })?;
                self.slot_editor_open = true;
                self.slot_editor_dirty = false;
                self.slot_editor_error.clear();
                Ok(json!({ "slotEditor": self.build_snapshot()["slotEditor"] }))
            }
            "saves.set_name" => {
                if !self.slot_editor_open || !self.edit_slot.loaded() {
                    return Err("No save slot open".to_string());
                }
                let name = params.get("name").and_then(|v| v.as_str()).ok_or("missing name")?;
                if !self.edit_slot.set_name(name) {
                    return Err("invalid name".to_string());
                }
                self.slot_editor_dirty = true;
                Ok(json!({ "name": self.edit_slot.name(), "dirty": true }))
            }
            "saves.write_editor" => {
                if !self.slot_editor_open || !self.edit_slot.loaded() {
                    return Err("No save slot open".to_string());
                }
                let idx = self.edit_slot.index();
                match self.edit_slot.save() {
                    Ok(()) => {
                        self.slot_editor_dirty = false;
                        self.slot_editor_error.clear();
                        self.refresh_saves();
                        self.notify(format!("Slot {} saved", idx + 1), true);
                        self.feedback(true);
                        Ok(json!({
                            "slots": self.save_slots,
                            "backups": self.backups,
                            "slotEditor": self.build_snapshot()["slotEditor"],
                        }))
                    }
                    Err(e) => {
                        self.slot_editor_error = e.clone();
                        self.notify(&e, false);
                        Err(e)
                    }
                }
            }
            "saves.discard_editor" => {
                self.slot_editor_open = false;
                self.slot_editor_dirty = false;
                self.slot_editor_error.clear();
                self.edit_slot.clear();
                Ok(json!({ "slotEditor": self.build_snapshot()["slotEditor"] }))
            }

            // --- Settings & System
            "settings.update" => {
                if let Some(lang) = params.get("lang").and_then(|v| v.as_str()) {
                    if lang == "en" || lang == "ru" {
                        self.settings.lang = lang.to_string();
                    }
                }
                if let Some(sc) = params.get("uiScale").and_then(|v| v.as_f64()) {
                    self.settings.ui_scale = (sc as f32).clamp(0.90, 1.30);
                }
                if let Some(v) = params.get("sound").and_then(|v| v.as_bool()) {
                    self.settings.sound = v;
                }
                if let Some(v) = params.get("checkUpdates").and_then(|v| v.as_bool()) {
                    self.settings.check_updates = v;
                }
                if let Some(v) = params.get("crashDumps").and_then(|v| v.as_bool()) {
                    self.settings.crash_dumps = v;
                }
                if let Some(v) = params.get("reducedMotion").and_then(|v| v.as_bool()) {
                    self.settings.reduced_motion = v;
                }
                if let Some(tab) = params.get("tab").and_then(|v| v.as_str()) {
                    if matches!(tab, "controls" | "inventory" | "teleports" | "saves" | "settings") {
                        self.settings.tab = tab.to_string();
                    }
                }
                if let Some(ts) = params.get("timeScalePreset").and_then(|v| v.as_f64()) {
                    self.settings.time_scale_preset = (ts as f32).clamp(0.25, 4.0);
                }
                self.save_settings();
                Ok(json!({ "settings": self.build_snapshot()["settings"] }))
            }
            "hotkeys.start_capture" => {
                let act_str = params
                    .get("action")
                    .and_then(|v| v.as_str())
                    .ok_or("missing action")?;
                let act = Action::from_id(act_str).ok_or("unknown action")?;
                self.keys.begin_capture(act);
                Ok(json!({ "action": act.id() }))
            }
            "hotkeys.cancel_capture" => {
                self.keys.cancel_capture();
                Ok(Value::Null)
            }
            "hotkeys.clear" => {
                let act_str = params
                    .get("action")
                    .and_then(|v| v.as_str())
                    .ok_or("missing action")?;
                let act = Action::from_id(act_str).ok_or("unknown action")?;
                self.keys.clear_action(act);
                Ok(json!({ "action": act.id() }))
            }
            "hotkeys.reset_defaults" => {
                self.keys.reset_defaults();
                self.notify("Hotkeys reset to defaults", true);
                Ok(json!({ "hotkeys": self.build_snapshot()["hotkeys"] }))
            }
            "update.check" => {
                self.manual_update_check = true;
                self.updater.check_async();
                Ok(json!({ "update": self.build_snapshot()["update"] }))
            }
            "update.download" => {
                self.updater.download_async();
                Ok(json!({ "update": self.build_snapshot()["update"] }))
            }
            "diag.report" => Ok(json!({
                "report": self.trainer.report(true),
                "diagnostics": self.trainer.diagnostics(),
            })),
            "diag.copy" => {
                let rpt = self.trainer.report(true);
                if copy_to_clipboard(&rpt) {
                    self.notify("Report copied to clipboard", true);
                    Ok(Value::Null)
                } else {
                    Err("Clipboard copy failed".to_string())
                }
            }
            "clipboard.copy" => {
                let text = params
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or("missing text")?;
                if copy_to_clipboard(text) {
                    self.notify("Copied to clipboard", true);
                    Ok(Value::Null)
                } else {
                    Err("Clipboard copy failed".to_string())
                }
            }
            _ => Err(format!("unknown method: {method}")),
        }
    }
}

impl Drop for AppBackend {
    fn drop(&mut self) {
        self.stop_audio_worker();
    }
}
