use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::System::WindowsProgramming::{
    GetPrivateProfileStringW, WritePrivateProfileSectionW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyNameTextW, MapVirtualKeyW, MAPVK_VK_TO_VSC, VK_ADD, VK_BACK,
    VK_CANCEL, VK_CONTROL, VK_DECIMAL, VK_DELETE, VK_DIVIDE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1,
    VK_F10, VK_F11, VK_F2, VK_F24, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_HOME,
    VK_INSERT, VK_LBUTTON, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MBUTTON,
    VK_MENU, VK_MULTIPLY, VK_NEXT, VK_NUMPAD0, VK_NUMPAD9, VK_PAUSE, VK_PRIOR, VK_RBUTTON,
    VK_RCONTROL, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_SUBTRACT, VK_TAB,
    VK_UP, VK_XBUTTON1, VK_XBUTTON2,
};

use crate::storage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    DoubleJump = 0,
    AirDash,
    PodCooldown,
    MenuAnywhere,
    FastDrownWarp,
    PascalAI,
    Save1,
    Teleport1,
    Save2,
    Teleport2,
    Godmode,
    SaveAnywhere,
    InfConsumables,
    InfBuffs,
    DamageCycle,
    NoCollision,
    OneHitKill,
    KeepSlowWalk,
    KillWave,
    AutoTrial,
    KillAll,
    A2InfBerserk,
    FreeFly,
    FullHeal,
    TimeScaleToggle,
}

pub const ACTION_COUNT: usize = 25;

pub const ALL_ACTIONS: [Action; ACTION_COUNT] = [
    Action::DoubleJump,
    Action::AirDash,
    Action::PodCooldown,
    Action::MenuAnywhere,
    Action::FastDrownWarp,
    Action::PascalAI,
    Action::Save1,
    Action::Teleport1,
    Action::Save2,
    Action::Teleport2,
    Action::Godmode,
    Action::SaveAnywhere,
    Action::InfConsumables,
    Action::InfBuffs,
    Action::DamageCycle,
    Action::NoCollision,
    Action::OneHitKill,
    Action::KeepSlowWalk,
    Action::KillWave,
    Action::AutoTrial,
    Action::KillAll,
    Action::A2InfBerserk,
    Action::FreeFly,
    Action::FullHeal,
    Action::TimeScaleToggle,
];

impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Action::DoubleJump => "double_jump",
            Action::AirDash => "air_dash",
            Action::PodCooldown => "pod_cooldown",
            Action::MenuAnywhere => "menu_anywhere",
            Action::FastDrownWarp => "fast_drown_warp",
            Action::PascalAI => "pascal_ai",
            Action::Save1 => "save_1",
            Action::Teleport1 => "teleport_1",
            Action::Save2 => "save_2",
            Action::Teleport2 => "teleport_2",
            Action::Godmode => "godmode",
            Action::SaveAnywhere => "save_anywhere",
            Action::InfConsumables => "inf_consumables",
            Action::InfBuffs => "inf_buffs",
            Action::DamageCycle => "damage_cycle",
            Action::NoCollision => "no_collision",
            Action::OneHitKill => "one_hit_kill",
            Action::KeepSlowWalk => "keep_slow_walk",
            Action::KillWave => "kill_wave",
            Action::AutoTrial => "auto_trial",
            Action::KillAll => "kill_all",
            Action::A2InfBerserk => "a2_inf_berserk",
            Action::FreeFly => "free_fly",
            Action::FullHeal => "full_heal",
            Action::TimeScaleToggle => "time_scale_toggle",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        ALL_ACTIONS.iter().copied().find(|a| a.id() == s)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bind {
    pub vk: i32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

fn down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn down_or_tapped(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8001) != 0 }
}

fn is_modifier(vk: i32) -> bool {
    let v = vk as u16;
    matches!(
        v,
        VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
    )
}

fn is_allowed_mouse(vk: i32) -> bool {
    let v = vk as u16;
    matches!(v, VK_MBUTTON | VK_XBUTTON1 | VK_XBUTTON2)
}

fn is_mouse(vk: i32) -> bool {
    let v = vk as u16;
    v >= VK_LBUTTON && v <= VK_XBUTTON2 && v != VK_CANCEL
}

fn is_valid_bind(b: Bind) -> bool {
    if b.vk == 0 {
        return true;
    }
    if b.vk < 1 || b.vk >= 256 {
        return false;
    }
    if is_modifier(b.vk) || b.vk == VK_ESCAPE as i32 {
        return false;
    }
    if is_mouse(b.vk) && !is_allowed_mouse(b.vk) {
        return false;
    }
    if b.vk == VK_INSERT as i32 && !b.ctrl && !b.shift && !b.alt {
        return false;
    }
    true
}

fn parse_int_token(s: &str) -> Option<i32> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i32::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<i32>().ok()
    }
}

fn parse_bind_value(s: &str) -> Option<Bind> {
    let mut parts = s.split(',');
    let vk = parse_int_token(parts.next()?)?;
    let c = parse_int_token(parts.next()?)?;
    let sh = parse_int_token(parts.next()?)?;
    let a = parse_int_token(parts.next()?)?;
    let b = Bind {
        vk,
        ctrl: c != 0,
        shift: sh != 0,
        alt: a != 0,
    };
    if is_valid_bind(b) { Some(b) } else { None }
}

pub fn ini_path() -> PathBuf {
    storage::dir().join("trainer.ini")
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn key_name(vk: i32) -> String {
    let v = vk as u16;
    if (VK_F1..=VK_F24).contains(&v) {
        return format!("F{}", v - VK_F1 + 1);
    }
    match v {
        VK_PRIOR => return "PgUp".to_string(),
        VK_NEXT => return "PgDn".to_string(),
        VK_INSERT => return "Ins".to_string(),
        VK_DELETE => return "Del".to_string(),
        VK_HOME => return "Home".to_string(),
        VK_END => return "End".to_string(),
        VK_UP => return "↑".to_string(),
        VK_DOWN => return "↓".to_string(),
        VK_LEFT => return "←".to_string(),
        VK_RIGHT => return "→".to_string(),
        VK_SPACE => return "Space".to_string(),
        VK_TAB => return "Tab".to_string(),
        VK_PAUSE => return "Pause".to_string(),
        VK_ADD => return "Num +".to_string(),
        VK_SUBTRACT => return "Num −".to_string(),
        VK_MULTIPLY => return "Num *".to_string(),
        VK_DIVIDE => return "Num /".to_string(),
        VK_DECIMAL => return "Num .".to_string(),
        VK_MBUTTON => return "Mouse 3".to_string(),
        VK_XBUTTON1 => return "Mouse 4".to_string(),
        VK_XBUTTON2 => return "Mouse 5".to_string(),
        _ => {}
    }
    if (VK_NUMPAD0..=VK_NUMPAD9).contains(&v) {
        return format!("Num {}", v - VK_NUMPAD0);
    }
    if (b'0' as i32..=b'9' as i32).contains(&vk) || (b'A' as i32..=b'Z' as i32).contains(&vk) {
        return (vk as u8 as char).to_string();
    }
    let sc = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) };
    if sc != 0 {
        let mut buf = [0u16; 64];
        let n = unsafe { GetKeyNameTextW((sc << 16) as i32, buf.as_mut_ptr(), buf.len() as i32) };
        if n > 0 {
            return String::from_utf16_lossy(&buf[..n as usize]);
        }
    }
    format!("0x{:02X}", vk)
}

struct SharedState {
    binds: [Bind; ACTION_COUNT],
    was_down: [bool; ACTION_COUNT],
    pending: [u32; ACTION_COUNT],
}

impl SharedState {
    fn set_defaults(&mut self) {
        self.binds = [Bind::default(); ACTION_COUNT];
        let mut set = |a: Action, vk: u16, ctrl: bool, shift: bool| {
            self.binds[a as usize] = Bind {
                vk: vk as i32,
                ctrl,
                shift,
                alt: false,
            };
        };
        set(Action::DoubleJump, VK_F7, false, false);
        set(Action::AirDash, VK_F8, false, false);
        set(Action::PodCooldown, VK_F9, false, false);
        set(Action::Save1, VK_F10, false, false);
        set(Action::Teleport1, VK_F11, false, false);
        set(Action::Save2, VK_F10, false, true);
        set(Action::Teleport2, VK_F11, false, true);
        set(Action::MenuAnywhere, VK_F9, true, false);
        set(Action::FastDrownWarp, VK_F10, true, false);
        set(Action::PascalAI, VK_F11, true, false);
        set(Action::Godmode, VK_F5, false, false);
        set(Action::DamageCycle, VK_F4, false, false);
        set(Action::OneHitKill, VK_F3, false, false);
        set(Action::NoCollision, VK_F6, false, false);
        set(Action::KillWave, VK_F2, false, false);
        set(Action::KillAll, VK_F2, true, false);
    }
}

pub struct Manager {
    state: Arc<Mutex<SharedState>>,
    capturing: Arc<AtomicI32>,
    running: Arc<AtomicBool>,
    key_was_down: [bool; 256],
    worker: Option<JoinHandle<()>>,
}

impl Default for Manager {
    fn default() -> Self {
        Self::new()
    }
}

impl Manager {
    pub fn new() -> Self {
        let mut st = SharedState {
            binds: [Bind::default(); ACTION_COUNT],
            was_down: [false; ACTION_COUNT],
            pending: [0; ACTION_COUNT],
        };
        st.set_defaults();
        Self {
            state: Arc::new(Mutex::new(st)),
            capturing: Arc::new(AtomicI32::new(-1)),
            running: Arc::new(AtomicBool::new(false)),
            key_was_down: [false; 256],
            worker: None,
        }
    }

    pub fn start(&mut self) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let state = Arc::clone(&self.state);
        let capturing = Arc::clone(&self.capturing);
        let running = Arc::clone(&self.running);
        self.worker = Some(thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                {
                    let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
                    let ctrl = down(VK_CONTROL as i32);
                    let shift = down(VK_SHIFT as i32);
                    let alt = down(VK_MENU as i32);
                    let cap = capturing.load(Ordering::Relaxed) >= 0;
                    let mut sampled = [-1i8; 256];
                    for i in 0..ACTION_COUNT {
                        let b = st.binds[i];
                        let mut is_down = false;
                        if b.vk > 0 && b.vk < 256 {
                            let idx = b.vk as usize;
                            if sampled[idx] < 0 {
                                sampled[idx] = if down_or_tapped(b.vk) { 1 } else { 0 };
                            }
                            is_down = sampled[idx] == 1;
                        }
                        let exact = is_down && b.ctrl == ctrl && b.shift == shift && b.alt == alt;
                        if exact && !st.was_down[i] && !cap {
                            st.pending[i] = st.pending[i].saturating_add(1);
                        }
                        st.was_down[i] = is_down;
                    }
                }
                thread::sleep(Duration::from_millis(4));
            }
        }));
    }

    pub fn load(&self) {
        let ini = to_wide_null(&ini_path().to_string_lossy());
        let sec = to_wide_null("hotkeys");
        let empty = to_wide_null("");
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        for a in ALL_ACTIONS {
            let key = to_wide_null(a.id());
            let mut buf = [0u16; 64];
            let n = unsafe {
                GetPrivateProfileStringW(
                    sec.as_ptr(),
                    key.as_ptr(),
                    empty.as_ptr(),
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    ini.as_ptr(),
                )
            };
            if n > 0 {
                let s = String::from_utf16_lossy(&buf[..n as usize]);
                if let Some(parsed) = parse_bind_value(&s) {
                    st.binds[a as usize] = parsed;
                }
            }
        }
    }

    pub fn save(&self) {
        let ini = to_wide_null(&ini_path().to_string_lossy());
        let sec = to_wide_null("hotkeys");
        let mut section: Vec<u16> = Vec::with_capacity(ACTION_COUNT * 32);
        {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            for a in ALL_ACTIONS {
                let b = st.binds[a as usize];
                let line = format!(
                    "{}={},{},{},{}",
                    a.id(),
                    b.vk,
                    i32::from(b.ctrl),
                    i32::from(b.shift),
                    i32::from(b.alt)
                );
                section.extend(line.encode_utf16());
                section.push(0);
            }
        }
        section.push(0);
        unsafe {
            WritePrivateProfileSectionW(sec.as_ptr(), section.as_ptr(), ini.as_ptr());
        }
    }

    pub fn reset_defaults(&self) {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.set_defaults();
            for i in 0..ACTION_COUNT {
                st.was_down[i] = st.binds[i].vk != 0 && down(st.binds[i].vk);
                st.pending[i] = 0;
            }
        }
        self.save();
    }

    pub fn clear_action(&self, a: Action) {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.binds[a as usize] = Bind::default();
            st.was_down[a as usize] = false;
            st.pending[a as usize] = 0;
        }
        self.save();
    }

    pub fn bind(&self, a: Action) -> Bind {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).binds[a as usize]
    }

    pub fn label(&self, a: Action) -> String {
        let b = self.bind(a);
        if b.vk == 0 {
            return "—".to_string();
        }
        let mut s = String::new();
        if b.ctrl {
            s.push_str("Ctrl+");
        }
        if b.shift {
            s.push_str("Shift+");
        }
        if b.alt {
            s.push_str("Alt+");
        }
        s.push_str(&key_name(b.vk));
        s
    }

    pub fn conflicts(&self, a: Action) -> Option<Action> {
        let idx = a as usize;
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let b = st.binds[idx];
        if b.vk == 0 {
            return None;
        }
        for other in ALL_ACTIONS {
            let oi = other as usize;
            if oi != idx && st.binds[oi] == b {
                return Some(other);
            }
        }
        None
    }

    pub fn poll(&self) -> [bool; ACTION_COUNT] {
        let mut out = [false; ACTION_COUNT];
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        for i in 0..ACTION_COUNT {
            if st.pending[i] > 0 {
                out[i] = true;
                st.pending[i] -= 1;
            }
        }
        out
    }

    pub fn begin_capture(&mut self, a: Action) {
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.pending = [0; ACTION_COUNT];
        }
        self.capturing.store(a as i32, Ordering::SeqCst);
        for vk in 1..256 {
            self.key_was_down[vk] = down(vk as i32);
        }
    }

    pub fn capturing(&self) -> Option<Action> {
        let idx = self.capturing.load(Ordering::Relaxed);
        if idx >= 0 && (idx as usize) < ACTION_COUNT {
            Some(ALL_ACTIONS[idx as usize])
        } else {
            None
        }
    }

    pub fn cancel_capture(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        for i in 0..ACTION_COUNT {
            st.was_down[i] = st.binds[i].vk != 0 && down(st.binds[i].vk);
            st.pending[i] = 0;
        }
        self.capturing.store(-1, Ordering::SeqCst);
    }

    pub fn capture(&mut self) -> bool {
        let act = self.capturing.load(Ordering::Relaxed);
        if act < 0 || (act as usize) >= ACTION_COUNT {
            return true;
        }
        let mut done = false;
        let mut save_needed = false;
        for vk in 1..256 {
            if done {
                break;
            }
            let is_down = down(vk as i32);
            let edge = is_down && !self.key_was_down[vk];
            self.key_was_down[vk] = is_down;
            if !edge || is_modifier(vk as i32) || vk == VK_LBUTTON as usize || vk == VK_RBUTTON as usize {
                continue;
            }
            if vk == VK_ESCAPE as usize {
                done = true;
                break;
            }
            let next = if vk == VK_BACK as usize || vk == VK_DELETE as usize {
                Bind::default()
            } else if !is_mouse(vk as i32) || is_allowed_mouse(vk as i32) {
                let candidate = Bind {
                    vk: vk as i32,
                    ctrl: down(VK_CONTROL as i32),
                    shift: down(VK_SHIFT as i32),
                    alt: down(VK_MENU as i32),
                };
                if !is_valid_bind(candidate) {
                    continue;
                }
                candidate
            } else {
                continue;
            };
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let cur = self.capturing.load(Ordering::Relaxed);
                if cur >= 0 && (cur as usize) < ACTION_COUNT {
                    st.binds[cur as usize] = next;
                    save_needed = true;
                }
            }
            done = true;
        }
        if done {
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                for i in 0..ACTION_COUNT {
                    st.was_down[i] = st.binds[i].vk != 0 && down(st.binds[i].vk);
                    st.pending[i] = 0;
                }
                self.capturing.store(-1, Ordering::SeqCst);
            }
            if save_needed {
                self.save();
            }
        }
        done
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
