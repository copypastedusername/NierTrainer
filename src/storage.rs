use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::MAX_PATH;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::UI::Shell::{FOLDERID_RoamingAppData, SHGetKnownFolderPath};

pub fn exe_dir() -> PathBuf {
    let mut buf = vec![0u16; MAX_PATH as usize];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    }
    buf.truncate(n as usize);
    let path = PathBuf::from(String::from_utf16_lossy(&buf));
    path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

pub fn dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let mut p = PathBuf::new();
        unsafe {
            let mut roaming: *mut u16 = std::ptr::null_mut();
            if SHGetKnownFolderPath(&FOLDERID_RoamingAppData, 0, std::ptr::null_mut(), &mut roaming) == 0
                && !roaming.is_null()
            {
                let mut len = 0usize;
                while *roaming.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(roaming, len);
                p = PathBuf::from(String::from_utf16_lossy(slice)).join("NierTrainer");
            }
            if !roaming.is_null() {
                CoTaskMemFree(roaming as *const _);
            }
        }
        if p.as_os_str().is_empty() {
            p = exe_dir();
        }
        let _ = fs::create_dir_all(&p);
        p
    })
    .clone()
}

fn copy_dir_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_dir_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        fs::copy(from, to)?;
    }
    Ok(())
}

fn move_entry(from: &Path, to: &Path) -> bool {
    if to.exists() {
        return false;
    }
    if copy_dir_recursive(from, to).is_err() {
        let _ = if to.is_dir() {
            fs::remove_dir_all(to)
        } else {
            fs::remove_file(to)
        };
        return false;
    }
    let rm = if from.is_dir() {
        fs::remove_dir_all(from)
    } else {
        fs::remove_file(from)
    };
    rm.is_ok()
}

pub fn migrate_from_exe_folder() -> usize {
    let from = exe_dir();
    let to = dir();
    if let (Ok(cf), Ok(ct)) = (fs::canonicalize(&from), fs::canonicalize(&to)) {
        if cf == ct {
            return 0;
        }
    }
    let mut moved = 0usize;
    let Ok(entries) = fs::read_dir(&from) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let ours = name_str.eq_ignore_ascii_case("trainer.ini")
            || name_str.eq_ignore_ascii_case("save_backups")
            || (name_str.starts_with("NierTrainer")
                && (ext.eq_ignore_ascii_case("log") || ext.eq_ignore_ascii_case("dmp")));
        if ours && move_entry(&path, &to.join(&name)) {
            moved += 1;
        }
    }
    moved
}
