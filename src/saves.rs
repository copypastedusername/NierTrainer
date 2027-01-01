use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{
    FileTimeToLocalFileTime, GetFileAttributesExW, GetFileExInfoStandard, MoveFileExW,
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, WIN32_FILE_ATTRIBUTE_DATA,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::FileTimeToSystemTime;
use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

use crate::inventory::{
    InventoryView, FUNDS_MAX, SAVE_EXP_AT, SAVE_ITEMS_AT, SAVE_MIN_SIZE, SAVE_MONEY_AT,
    SAVE_NAME_AT, SAVE_NAME_CHARS, SAVE_PLAYTIME_AT, SAVE_SLOT_SIZE,
};
use crate::{log_write, storage};

const SAVE_FILES: &[&str] = &[
    "SlotData_0.dat",
    "SlotData_1.dat",
    "SlotData_2.dat",
    "GameData.dat",
    "SystemData.dat",
];
const MAX_AUTO_BACKUPS: usize = 20;
const MAX_SLOT_SIZE: usize = SAVE_SLOT_SIZE + 0x10000;

// EXP needed for level 1..99 (matches the game's level table).
const EXP_TABLE: [i32; 99] = [
    0, 48, 139, 294, 525, 843, 1259, 1782, 2421, 3184, 4080, 5116, 6300, 7638, 9139, 10809, 12654,
    14682, 16898, 19309, 21920, 24739, 27770, 31019, 34493, 38196, 42134, 46312, 50736, 55412,
    60343, 65536, 70994, 76724, 82730, 89017, 95590, 102453, 109611, 117070, 124832, 132904,
    141288, 149991, 159016, 168368, 178051, 188068, 198426, 209127, 220177, 231578, 243336, 255454,
    267937, 280788, 294011, 307611, 321591, 335956, 350709, 365854, 381395, 397336, 413680, 430431,
    447594, 465171, 483167, 501585, 520429, 539702, 559408, 579552, 600135, 621162, 642637, 664562,
    686942, 709780, 733079, 756843, 781075, 805779, 830958, 856615, 882754, 909379, 936491, 964096,
    992196, 1020794, 1049894, 1079499, 1109612, 1140237, 1171376, 1203033, 1235211,
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub index: usize,
    pub exists: bool,
    pub name: String,
    pub play_seconds: u32,
    pub money: i32,
    pub saved_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    Manual,
    Auto,
    BeforeRestore,
    BeforeEdit,
}

impl BackupKind {
    fn suffix(self) -> &'static str {
        match self {
            BackupKind::Auto => " auto",
            BackupKind::BeforeRestore => " before-restore",
            BackupKind::BeforeEdit => " before-edit",
            BackupKind::Manual => "",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    pub dir: String,
    pub when: String,
    pub kind: BackupKind,
    pub slots: Vec<Slot>,
}

fn to_wide_null(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn file_time_text(p: &Path) -> String {
    let w = to_wide_null(p);
    let mut attr: WIN32_FILE_ATTRIBUTE_DATA = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        GetFileAttributesExW(
            w.as_ptr(),
            GetFileExInfoStandard,
            &mut attr as *mut _ as *mut _,
        )
    };
    if ok == 0 {
        return String::new();
    }
    let mut local: FILETIME = unsafe { std::mem::zeroed() };
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        FileTimeToLocalFileTime(&attr.ftLastWriteTime, &mut local);
        FileTimeToSystemTime(&local, &mut st);
    }
    format!(
        "{:02}.{:02} {:02}:{:02}",
        st.wDay, st.wMonth, st.wHour, st.wMinute
    )
}

fn valid_timestamp_prefix(n: &str) -> bool {
    let b = n.as_bytes();
    if b.len() < 19 {
        return false;
    }
    const MASK: &[u8; 19] = b"dddd-dd-dd dd-dd-dd";
    for i in 0..19 {
        if MASK[i] == b'd' {
            if !b[i].is_ascii_digit() {
                return false;
            }
        } else if b[i] != MASK[i] {
            return false;
        }
    }
    true
}

fn read_slot(dir: &Path, index: usize) -> Slot {
    let mut s = Slot {
        index,
        exists: false,
        name: String::new(),
        play_seconds: 0,
        money: 0,
        saved_at: String::new(),
    };
    if index >= 3 {
        return s;
    }
    let p = dir.join(SAVE_FILES[index]);
    let Ok(mut f) = File::open(&p) else {
        return s;
    };
    let Ok(meta) = f.metadata() else {
        return s;
    };
    if (meta.len() as usize) < SAVE_MONEY_AT + 4 {
        return s;
    }
    let mut play_buf = [0u8; 4];
    let mut name_buf = [0u8; SAVE_NAME_CHARS * 2];
    let mut money_buf = [0u8; 4];
    if f.seek(SeekFrom::Start(SAVE_PLAYTIME_AT as u64)).is_err()
        || f.read_exact(&mut play_buf).is_err()
        || f.seek(SeekFrom::Start(SAVE_NAME_AT as u64)).is_err()
        || f.read_exact(&mut name_buf).is_err()
        || f.seek(SeekFrom::Start(SAVE_MONEY_AT as u64)).is_err()
        || f.read_exact(&mut money_buf).is_err()
    {
        return s;
    }
    s.exists = true;
    s.play_seconds = u32::from_le_bytes(play_buf);
    s.money = i32::from_le_bytes(money_buf);
    let mut utf16 = Vec::with_capacity(SAVE_NAME_CHARS);
    for chunk in name_buf.chunks_exact(2) {
        let ch = u16::from_le_bytes([chunk[0], chunk[1]]);
        if ch == 0 {
            break;
        }
        utf16.push(ch);
    }
    s.name = String::from_utf16_lossy(&utf16);
    s.saved_at = file_time_text(&p);
    s
}

fn read_slots(dir: &Path) -> Vec<Slot> {
    (0..3).map(|i| read_slot(dir, i)).collect()
}

pub fn save_dir() -> PathBuf {
    let mut p = PathBuf::new();
    unsafe {
        let mut docs: *mut u16 = std::ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut docs) == 0
            && !docs.is_null()
        {
            let mut len = 0usize;
            while *docs.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(docs, len);
            p = PathBuf::from(String::from_utf16_lossy(slice))
                .join("My Games")
                .join("NieR_Automata");
        }
        if !docs.is_null() {
            CoTaskMemFree(docs as *const _);
        }
    }
    p
}

pub fn backup_root() -> PathBuf {
    storage::dir().join("save_backups")
}

pub fn current_slots() -> Vec<Slot> {
    read_slots(&save_dir())
}

pub fn list_backups() -> Vec<Backup> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(backup_root()) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_timestamp_prefix(&name) {
            continue;
        }
        let kind = if name.contains("before-edit") {
            BackupKind::BeforeEdit
        } else if name.contains("before-restore") {
            BackupKind::BeforeRestore
        } else if name.contains("auto") {
            BackupKind::Auto
        } else {
            BackupKind::Manual
        };
        let when = format!(
            "{}.{}.{} {}:{}:{}",
            &name[8..10],
            &name[5..7],
            &name[0..4],
            &name[11..13],
            &name[14..16],
            &name[17..19]
        );
        let slots = read_slots(&path);
        out.push(Backup {
            id: name,
            dir: path.to_string_lossy().to_string(),
            when,
            kind,
            slots,
        });
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

pub fn make_backup(kind: BackupKind) -> Result<(), String> {
    let src = save_dir();
    let any_source = !src.as_os_str().is_empty() && SAVE_FILES.iter().any(|f| src.join(f).exists());
    if !any_source {
        return Err("no saves".to_string());
    }
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let base_name = format!(
        "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let root = backup_root();
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;

    let mut chosen_name = String::new();
    let mut dst = PathBuf::new();
    for seq in 0..100 {
        chosen_name = if seq == 0 {
            format!("{}{}", base_name, kind.suffix())
        } else {
            format!("{}-{}{}", base_name, seq, kind.suffix())
        };
        dst = root.join(&chosen_name);
        if !dst.exists() {
            break;
        }
    }
    fs::create_dir_all(&dst).map_err(|e| e.to_string())?;

    let mut copied = 0usize;
    for f in SAVE_FILES {
        let src_f = src.join(f);
        if !src_f.exists() {
            continue;
        }
        fs::copy(&src_f, dst.join(f)).map_err(|e| {
            log_write!("save backup FAILED: {e}");
            e.to_string()
        })?;
        copied += 1;
    }
    log_write!("save backup {chosen_name}: {copied} files");
    if copied == 0 {
        return Err("no saves".to_string());
    }
    Ok(())
}

pub fn restore(b: &Backup) -> Result<(), String> {
    if let Err(e2) = make_backup(BackupKind::BeforeRestore) {
        log_write!("restore: could not back up current saves ({e2})");
    }
    let dst = save_dir();
    if dst.as_os_str().is_empty() {
        return Err("cannot locate save directory".to_string());
    }
    let _ = fs::create_dir_all(&dst);
    let bdir = PathBuf::from(&b.dir);
    let mut copied = 0usize;
    for f in SAVE_FILES {
        let src_f = bdir.join(f);
        if !src_f.exists() {
            continue;
        }
        fs::copy(&src_f, dst.join(f)).map_err(|e| {
            log_write!("restore FAILED: {e}");
            e.to_string()
        })?;
        copied += 1;
    }
    log_write!("restored {copied} files from {}", b.id);
    if copied == 0 {
        return Err("backup contains no save files".to_string());
    }
    Ok(())
}

pub fn remove(b: &Backup) -> Result<(), String> {
    let norm_root = backup_root();
    let norm_dir = PathBuf::from(&b.dir);
    let leaf = norm_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if leaf.is_empty()
        || leaf == "."
        || leaf == ".."
        || norm_dir.parent() != Some(norm_root.as_path())
    {
        return Err("not a backup folder".to_string());
    }
    fs::remove_dir_all(&norm_dir).map_err(|e| e.to_string())?;
    log_write!("backup removed: {leaf}");
    Ok(())
}

fn newest_mtime(dir: &Path) -> Option<SystemTime> {
    SAVE_FILES
        .iter()
        .filter_map(|f| fs::metadata(dir.join(f)).ok()?.modified().ok())
        .max()
}

pub fn auto_backup_if_changed() {
    let src = save_dir();
    if src.as_os_str().is_empty() || !src.exists() {
        return;
    }
    let Some(saves_time) = newest_mtime(&src) else {
        return;
    };
    let list = list_backups();
    if let Some(first) = list.first() {
        if let Some(bt) = newest_mtime(Path::new(&first.dir)) {
            if bt >= saves_time {
                return;
            }
        }
    }
    let _ = make_backup(BackupKind::Auto);
    let list = list_backups();
    let mut autos = 0usize;
    for b in list {
        if b.kind != BackupKind::Auto {
            continue;
        }
        autos += 1;
        if autos > MAX_AUTO_BACKUPS {
            let _ = remove(&b);
        }
    }
}

pub struct SlotFile {
    index: Option<usize>,
    data: Vec<u8>,
}

impl Default for SlotFile {
    fn default() -> Self {
        Self::new()
    }
}

impl SlotFile {
    pub fn new() -> Self {
        Self {
            index: None,
            data: Vec::new(),
        }
    }

    pub fn loaded(&self) -> bool {
        !self.data.is_empty() && self.index.is_some()
    }

    pub fn index(&self) -> i32 {
        self.index.map(|i| i as i32).unwrap_or(-1)
    }

    pub fn clear(&mut self) {
        self.data.clear();
        self.index = None;
    }

    pub fn load(&mut self, index: usize) -> Result<(), String> {
        self.clear();
        if index >= 3 {
            return Err("invalid save slot".to_string());
        }
        let p = save_dir().join(SAVE_FILES[index]);
        let bytes = fs::read(&p).map_err(|_| "cannot open the save".to_string())?;
        if bytes.len() < SAVE_MIN_SIZE || bytes.len() > MAX_SLOT_SIZE {
            return Err("unexpected save size".to_string());
        }
        self.data = bytes;
        self.index = Some(index);
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(idx) = self.index else {
            return Err("nothing loaded".to_string());
        };
        if self.data.is_empty() || idx >= 3 {
            return Err("nothing loaded".to_string());
        }
        if let Err(e) = make_backup(BackupKind::BeforeEdit) {
            let msg = format!("backup failed before write: {e}");
            log_write!("slot {} save aborted: {msg}", idx + 1);
            return Err(msg);
        }
        let p = save_dir().join(SAVE_FILES[idx]);
        let mut tmp_os = p.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp = PathBuf::from(tmp_os);
        {
            let mut f = File::create(&tmp)
                .map_err(|_| "cannot write temporary save file".to_string())?;
            f.write_all(&self.data)
                .map_err(|_| "cannot write temporary save file".to_string())?;
            f.flush()
                .map_err(|_| "cannot flush temporary save file".to_string())?;
        }
        let src_w = to_wide_null(&tmp);
        let dst_w = to_wide_null(&p);
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            let _ = fs::remove_file(&tmp);
            return Err("cannot replace save file".to_string());
        }
        log_write!(
            "slot {} edited: money {}, exp {}",
            idx + 1,
            self.money(),
            self.exp()
        );
        Ok(())
    }

    fn raw(&self, at: usize) -> i32 {
        if at + 4 <= self.data.len() {
            i32::from_le_bytes(self.data[at..at + 4].try_into().unwrap())
        } else {
            -1
        }
    }

    fn set_raw(&mut self, at: usize, v: i32) {
        if at + 4 <= self.data.len() {
            self.data[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    pub fn name(&self) -> String {
        let mut utf16 = Vec::new();
        for i in 0..SAVE_NAME_CHARS {
            let off = SAVE_NAME_AT + i * 2;
            if off + 2 > self.data.len() {
                break;
            }
            let c = u16::from_le_bytes([self.data[off], self.data[off + 1]]);
            if c == 0 {
                break;
            }
            utf16.push(c);
        }
        String::from_utf16_lossy(&utf16)
    }

    pub fn set_name(&mut self, utf8: &str) -> bool {
        if self.data.len() < SAVE_NAME_AT + SAVE_NAME_CHARS * 2 {
            return false;
        }
        let mut units: Vec<u16> = utf8.encode_utf16().collect();
        if units.len() > SAVE_NAME_CHARS - 1 {
            units.truncate(SAVE_NAME_CHARS - 1);
        }
        self.data[SAVE_NAME_AT..SAVE_NAME_AT + SAVE_NAME_CHARS * 2].fill(0);
        for (i, u) in units.into_iter().enumerate() {
            let off = SAVE_NAME_AT + i * 2;
            self.data[off..off + 2].copy_from_slice(&u.to_le_bytes());
        }
        true
    }

    pub fn money(&self) -> i32 {
        self.raw(SAVE_MONEY_AT)
    }

    pub fn set_money(&mut self, v: i32) {
        self.set_raw(SAVE_MONEY_AT, v.clamp(0, FUNDS_MAX));
    }

    pub fn exp(&self) -> i32 {
        self.raw(SAVE_EXP_AT)
    }

    pub fn level(&self) -> i32 {
        let exp = self.exp();
        let mut level = 1;
        for (i, &req) in EXP_TABLE.iter().enumerate() {
            if exp >= req {
                level = (i + 1) as i32;
            }
        }
        level
    }

    pub fn set_level(&mut self, level: i32) {
        let lv = level.clamp(1, 99) as usize;
        self.set_raw(SAVE_EXP_AT, EXP_TABLE[lv - 1]);
    }
}

impl InventoryView for SlotFile {
    fn i32_at(&self, at: usize) -> i32 {
        self.raw(SAVE_ITEMS_AT + at)
    }

    fn put(&mut self, at: usize, bytes: &[u8]) {
        let off = SAVE_ITEMS_AT + at;
        if off + bytes.len() <= self.data.len() {
            self.data[off..off + bytes.len()].copy_from_slice(bytes);
        }
    }
}
