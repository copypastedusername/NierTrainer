use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;

use crate::{storage, version};

static LOG_FILE: Mutex<Option<File>> = Mutex::new(None);

fn local_time() -> SYSTEMTIME {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    st
}

pub fn data_dir() -> PathBuf {
    storage::dir()
}

pub fn init() {
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_some() {
        return;
    }
    let dir = storage::dir();
    let path = dir.join("NierTrainer.log");
    let old = dir.join("NierTrainer.old.log");
    let _ = fs::rename(&path, &old).or_else(|_| {
        let _ = fs::remove_file(&old);
        fs::rename(&path, &old)
    });

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .ok();
    if file.is_none() {
        let pid = unsafe { GetCurrentProcessId() };
        let alt = dir.join(format!("NierTrainer-{pid}.log"));
        file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&alt)
            .ok();
    }
    if let Some(ref mut f) = file {
        let t = local_time();
        let _ = writeln!(
            f,
            "NierTrainer {}, started {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            version::VERSION,
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond
        );
        let _ = f.flush();
    }
    *guard = file;
}

pub fn write_line(msg: &str) {
    let t = local_time();
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut f) = *guard {
        let _ = writeln!(
            f,
            "[{:02}:{:02}:{:02}.{:03}] {}",
            t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, msg
        );
        let _ = f.flush();
    }
}

pub fn close() {
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = None;
}

pub fn reopen() {
    let mut guard = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_some() {
        return;
    }
    let path = storage::dir().join("NierTrainer.log");
    *guard = OpenOptions::new().create(true).append(true).open(&path).ok();
}

#[macro_export]
macro_rules! log_write {
    ($($arg:tt)*) => {
        $crate::log::write_line(&format!($($arg)*))
    };
}
