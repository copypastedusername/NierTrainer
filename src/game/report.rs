// Plain-text and structured diagnostics for clipboard reports and the Settings Diagnostics view.

use std::ffi::c_void;
use std::fmt::Write as _;

use serde::Serialize;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;

use super::mem::DEFAULT_CAVE_SIZE;
use super::patches::PatchState;
use super::Trainer;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagEntry {
    pub name: String,
    pub category: String,
    pub state: String,
    pub rva: String,
    pub old_rva: String,
    pub detail: String,
}

fn hex(v: usize) -> String {
    format!("{v:X}")
}

fn hex_opt(v: usize) -> String {
    if v != 0 {
        format!("0x{v:X}")
    } else {
        String::new()
    }
}

fn signed_hex(v: isize) -> String {
    if v < 0 {
        format!("-{:X}", v.unsigned_abs())
    } else {
        format!("+{:X}", v as usize)
    }
}

impl Trainer {
    fn read_fallback_bytes_hex(&self, addr: usize) -> String {
        let mut bytes = [0u8; 8];
        let mut n = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                self.process,
                addr as *const c_void,
                bytes.as_mut_ptr() as *mut c_void,
                bytes.len(),
                &mut n,
            )
        };
        if ok == 0 || n == 0 {
            return "unreadable".to_string();
        }
        bytes[..n]
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn report(&self, live: bool) -> String {
        let mut r = String::from("NierTrainer report\n");
        if self.process.is_null() {
            r.push_str("game: not attached\n");
            return r;
        }
        let _ = writeln!(
            r,
            "module size {:X}, PE timestamp {:X}",
            self.size, self.pe_timestamp
        );
        if !self.last_error.is_empty() {
            let _ = writeln!(r, "last error: {}", self.last_error);
        }
        r.push_str("anchors (2021 -> now):");
        for a in &self.anchors {
            let _ = write!(r, " {:X}->{:X}", a.old_off, a.new_off);
        }
        let _ = write!(
            r,
            "\nfunds ptr {}, exp global {}, data deltas:",
            if self.funds_ptr_off != 0 {
                hex(self.funds_ptr_off)
            } else {
                "not found".to_string()
            },
            if self.exp_off != 0 {
                hex(self.exp_off)
            } else {
                "not found".to_string()
            }
        );
        for &d in &self.data_deltas {
            let _ = write!(r, " {}", signed_hex(d));
        }
        let _ = write!(
            r,
            "\nplayer handle {}",
            if self.player_handle_off != 0 {
                format!(
                    "{:X} (slots {:X}/{:X}, camera {:X})",
                    self.player_handle_off,
                    self.slot_table_off,
                    self.slot_bound_off,
                    self.camera_target_off
                )
            } else {
                "not found".to_string()
            }
        );
        if live {
            if let (Some(pos), Some((hp, max_hp))) = (self.read_pos(), self.read_hp()) {
                let _ = write!(
                    r,
                    ", hp {hp}/{max_hp}, pos {:.2} {:.2} {:.2}",
                    pos.x, pos.y, pos.z
                );
            }
        }
        let _ = writeln!(
            r,
            "\ndamage: robots {}, animals {}, x{}{}, cave {}",
            if self.damage.robots.site != 0 {
                hex(self.damage.robots.site - self.base)
            } else {
                "-".to_string()
            },
            if self.damage.animals.site != 0 {
                hex(self.damage.animals.site - self.base)
            } else {
                "-".to_string()
            },
            self.damage.multiplier,
            if self.damage.kill { " (OHK)" } else { "" },
            if self.damage.mem != 0 {
                hex(self.damage.mem)
            } else {
                "-".to_string()
            }
        );
        let _ = writeln!(
            r,
            "trial skip: {}{} (cave {}), kill all: {}{} (cave {}), animals: {}",
            if self.trial.resolved_arena {
                hex(self.trial.hook_site - self.base)
            } else {
                "-".to_string()
            },
            if self.trial.installed { " installed" } else { "" },
            if self.trial.mem != 0 {
                hex(self.trial.mem)
            } else {
                "-".to_string()
            },
            if self.trial.pump_site != 0 {
                hex(self.trial.pump_site - self.base)
            } else {
                "-".to_string()
            },
            if self.trial.field_installed {
                " installed"
            } else {
                ""
            },
            if self.trial.field_mem != 0 {
                hex(self.trial.field_mem)
            } else {
                "-".to_string()
            },
            if self.trial.animal_cast_fn != 0 {
                hex(self.trial.animal_cast_fn - self.base)
            } else {
                "-".to_string()
            }
        );
        let _ = writeln!(
            r,
            "time scale: {}{} {:.2}x (mgr {}, cave {})",
            if self.time_scale.site != 0 {
                hex(self.time_scale.site - self.base)
            } else {
                "-".to_string()
            },
            if self.time_scale.installed {
                " installed"
            } else {
                ""
            },
            self.time_scale.value,
            if self.time_scale.ptr_global_off != 0 {
                hex(self.time_scale.ptr_global_off)
            } else {
                "-".to_string()
            },
            if self.time_scale.mem != 0 {
                hex(self.time_scale.mem)
            } else {
                "-".to_string()
            }
        );
        let _ = writeln!(
            r,
            "pod levels: {}, chip capacity ref: {}",
            if self.pod_levels_available() {
                format!(
                    "{:X}/{:X}/{:X}",
                    self.pod_levels_off[0], self.pod_levels_off[1], self.pod_levels_off[2]
                )
            } else {
                "not found".to_string()
            },
            if self.chip_cap_ref_found {
                "ok"
            } else {
                "not found"
            }
        );
        for p in &self.patches {
            let _ = write!(r, "{}  {}:", p.state.diag_name(), p.name);
            for part in &p.parts {
                let _ = write!(
                    r,
                    " {:X}->{}",
                    part.old_off,
                    if part.addr != 0 {
                        hex(part.addr - self.base)
                    } else {
                        "?".to_string()
                    }
                );
                if part.addr == 0 && part.old_off != 0 && part.old_off + 16 < self.size {
                    let _ = write!(
                        r,
                        "[{}]",
                        self.read_fallback_bytes_hex(self.base + part.old_off)
                    );
                }
            }
            r.push('\n');
        }
        r
    }

    pub fn diagnostics(&self) -> Vec<DiagEntry> {
        let mut out = Vec::new();
        if self.process.is_null() {
            return out;
        }
        for p in &self.patches {
            let old_rva = p.parts.first().map(|pt| pt.old_off).unwrap_or(0);
            let rva = p
                .parts
                .first()
                .filter(|pt| pt.addr != 0)
                .map(|pt| pt.addr - self.base)
                .unwrap_or(0);
            let mut found = 0usize;
            let mut total = 0usize;
            for part in &p.parts {
                if !part.optional || part.addr != 0 {
                    total += 1;
                }
                if part.addr != 0 {
                    found += 1;
                }
            }
            let detail = if p.state == PatchState::Missing && old_rva != 0 && old_rva + 8 < self.size
            {
                self.read_fallback_bytes_hex(self.base + old_rva)
            } else {
                format!("{found}/{total} sites")
            };
            out.push(DiagEntry {
                name: p.name.to_string(),
                category: "Patch".to_string(),
                state: p.state.diag_name().to_string(),
                rva: hex_opt(rva),
                old_rva: hex_opt(old_rva),
                detail,
            });
        }

        let add_hook = |out: &mut Vec<DiagEntry>,
                        name: &str,
                        site: usize,
                        old_rva: usize,
                        installed: bool,
                        cave: usize,
                        extra: String| {
            let rva = if site != 0 { site - self.base } else { 0 };
            let state = if site == 0 {
                "MISSING"
            } else if installed {
                "ON"
            } else {
                "OFF"
            };
            let detail = if site == 0 {
                "sig not found".to_string()
            } else if cave != 0 {
                format!("cave 4 KB · {extra}")
            } else {
                extra
            };
            out.push(DiagEntry {
                name: name.to_string(),
                category: "Hook".to_string(),
                state: state.to_string(),
                rva: hex_opt(rva),
                old_rva: hex_opt(old_rva),
                detail,
            });
        };

        add_hook(
            &mut out,
            "Damage (robots)",
            self.damage.robots.site,
            0x66D478,
            self.damage.robots.installed,
            self.damage.mem,
            format!("x{}", self.damage.multiplier),
        );
        add_hook(
            &mut out,
            "Damage (animals)",
            self.damage.animals.site,
            0x4FDF3E,
            self.damage.animals.installed,
            self.damage.mem,
            if self.damage.kill {
                "OHK".to_string()
            } else {
                format!("x{}", self.damage.multiplier)
            },
        );
        add_hook(
            &mut out,
            "Trial skip",
            self.trial.hook_site,
            0,
            self.trial.installed,
            self.trial.mem,
            if self.trial.auto_skip {
                "auto-skip".to_string()
            } else {
                "manual".to_string()
            },
        );
        add_hook(
            &mut out,
            "Kill all (pump)",
            self.trial.pump_site,
            0,
            self.trial.field_installed,
            self.trial.field_mem,
            if self.trial.animal_cast_fn != 0 {
                "enemies+animals".to_string()
            } else {
                "enemies only".to_string()
            },
        );
        add_hook(
            &mut out,
            "Time scale",
            self.time_scale.site,
            0,
            self.time_scale.installed,
            self.time_scale.mem,
            format!("{:.2}x", self.time_scale.value),
        );

        let add_data = |out: &mut Vec<DiagEntry>,
                        name: &str,
                        rva: usize,
                        old_rva: usize,
                        ok: bool,
                        detail: String| {
            out.push(DiagEntry {
                name: name.to_string(),
                category: "Data".to_string(),
                state: if ok { "OK" } else { "MISSING" }.to_string(),
                rva: hex_opt(rva),
                old_rva: hex_opt(old_rva),
                detail,
            });
        };

        add_data(
            &mut out,
            "Player entity ptr",
            self.player_handle_off,
            0,
            self.player_handle_off != 0,
            if self.snapshot.player_found {
                "entity valid".to_string()
            } else {
                "no save loaded".to_string()
            },
        );
        add_data(
            &mut out,
            "Funds pointer",
            self.funds_ptr_off,
            0xF56180,
            self.funds_ptr_off != 0,
            if self.snapshot.has_funds {
                format!("{} G", self.snapshot.funds)
            } else {
                "unavailable".to_string()
            },
        );
        add_data(
            &mut out,
            "EXP global",
            self.exp_off,
            0,
            self.exp_off != 0,
            if self.snapshot.has_level {
                format!("Lv {}", self.snapshot.level)
            } else {
                "unavailable".to_string()
            },
        );
        add_data(
            &mut out,
            "Pod levels (A/B/C)",
            self.pod_levels_off[0],
            0,
            self.pod_levels_available(),
            if self.snapshot.has_pod_levels {
                format!(
                    "{}/{}/{}",
                    self.snapshot.pod_levels[0],
                    self.snapshot.pod_levels[1],
                    self.snapshot.pod_levels[2]
                )
            } else {
                "unavailable".to_string()
            },
        );
        add_data(
            &mut out,
            "Chip capacity",
            0,
            0,
            self.chip_capacity_available(),
            if self.snapshot.has_chip_capacity {
                format!("{} slots", self.snapshot.chip_capacity)
            } else {
                "unavailable".to_string()
            },
        );

        out
    }

    pub fn caves(&self) -> Vec<(String, usize, usize)> {
        let mut out = Vec::new();
        if self.damage.mem != 0 {
            out.push(("damage cave".to_string(), self.damage.mem, DEFAULT_CAVE_SIZE));
        }
        if self.trial.mem != 0 {
            out.push(("trial cave".to_string(), self.trial.mem, DEFAULT_CAVE_SIZE));
        }
        if self.trial.field_mem != 0 {
            out.push((
                "kill-all cave".to_string(),
                self.trial.field_mem,
                DEFAULT_CAVE_SIZE,
            ));
        }
        if self.time_scale.mem != 0 {
            out.push((
                "time-scale cave".to_string(),
                self.time_scale.mem,
                DEFAULT_CAVE_SIZE,
            ));
        }
        out
    }
}
