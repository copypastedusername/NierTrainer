use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::storage;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Waypoint {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Serialize, Deserialize)]
struct WaypointFile {
    #[serde(default = "default_version")]
    version: u32,
    waypoints: Vec<Waypoint>,
}

fn default_version() -> u32 {
    1
}

fn current_timestamp() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn valid_coords(x: f32, y: f32, z: f32) -> bool {
    x.is_finite() && y.is_finite() && z.is_finite()
}

fn to_wide_null(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub struct Store {
    path: Option<PathBuf>,
    items: Vec<Waypoint>,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    pub fn new() -> Self {
        Self {
            path: None,
            items: Vec::new(),
        }
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            items: Vec::new(),
        }
    }

    pub fn file_path(&self) -> PathBuf {
        self.path
            .clone()
            .unwrap_or_else(|| storage::dir().join("waypoints.json"))
    }

    pub fn list(&self) -> &[Waypoint] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn load(&mut self) -> Result<(), String> {
        self.items.clear();
        let p = self.file_path();
        if !p.exists() {
            return Ok(());
        }
        let text = fs::read_to_string(&p).map_err(|_| "cannot open waypoints.json".to_string())?;
        if text.trim().is_empty() {
            return Ok(());
        }
        let val: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("invalid waypoints.json: {e}"))?;
        let arr = val
            .get("waypoints")
            .and_then(|v| v.as_array())
            .or_else(|| val.as_array())
            .ok_or_else(|| "waypoints.json missing 'waypoints' array".to_string())?;

        for elem in arr {
            let Some(obj) = elem.as_object() else { continue };
            let Some(name) = obj.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                continue;
            };
            let (Some(x), Some(y), Some(z)) = (
                obj.get("x").and_then(|v| v.as_f64()),
                obj.get("y").and_then(|v| v.as_f64()),
                obj.get("z").and_then(|v| v.as_f64()),
            ) else {
                continue;
            };
            let (x, y, z) = (x as f32, y as f32, z as f32);
            if !valid_coords(x, y, z) {
                continue;
            }
            let created_at = obj
                .get("createdAt")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            self.items.push(Waypoint {
                name: name.to_string(),
                x,
                y,
                z,
                created_at,
            });
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let p = self.file_path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let payload = WaypointFile {
            version: 1,
            waypoints: self.items.clone(),
        };
        let text = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("serialize waypoints failed: {e}"))?;
        let mut tmp = p.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp_path = PathBuf::from(tmp);
        {
            let mut f = fs::File::create(&tmp_path)
                .map_err(|_| "cannot write waypoints.json".to_string())?;
            f.write_all(text.as_bytes())
                .map_err(|_| "cannot write waypoints.json".to_string())?;
            f.flush()
                .map_err(|_| "cannot flush waypoints.json".to_string())?;
        }
        let src_w = to_wide_null(&tmp_path);
        let dst_w = to_wide_null(&p);
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            let _ = fs::remove_file(&tmp_path);
            return Err("cannot save waypoints.json".to_string());
        }
        Ok(())
    }

    pub fn add(&mut self, name: &str, x: f32, y: f32, z: f32) -> Result<(), String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("waypoint name cannot be empty".to_string());
        }
        if !valid_coords(x, y, z) {
            return Err("invalid coordinates".to_string());
        }
        self.items.push(Waypoint {
            name: clean.to_string(),
            x,
            y,
            z,
            created_at: current_timestamp(),
        });
        if let Err(e) = self.save() {
            self.items.pop();
            return Err(e);
        }
        Ok(())
    }

    pub fn rename(&mut self, index: usize, new_name: &str) -> Result<(), String> {
        if index >= self.items.len() {
            return Err("invalid waypoint index".to_string());
        }
        let clean = new_name.trim();
        if clean.is_empty() {
            return Err("waypoint name cannot be empty".to_string());
        }
        let prev = std::mem::replace(&mut self.items[index].name, clean.to_string());
        if let Err(e) = self.save() {
            self.items[index].name = prev;
            return Err(e);
        }
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> Result<(), String> {
        if index >= self.items.len() {
            return Err("invalid waypoint index".to_string());
        }
        let saved = self.items.remove(index);
        if let Err(e) = self.save() {
            self.items.insert(index, saved);
            return Err(e);
        }
        Ok(())
    }
}
