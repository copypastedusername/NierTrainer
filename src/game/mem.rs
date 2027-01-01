// Shared low-level memory scanning, relocation, cave allocation, and left-hook recovery helpers.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, ReadProcessMemory, WriteProcessMemory,
};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualProtectEx, VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT,
    MEM_FREE, MEM_RESERVE, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS,
};

use crate::log_write;

pub const REL32_LIMIT: i64 = 0x7FFF_0000;
pub const DEFAULT_CAVE_SIZE: usize = 0x1000;

/// Parse `"41 BD ?? 00"` -> `Vec<Option<u8>>` (`None` = wildcard).
pub fn pattern(s: &str) -> Vec<Option<u8>> {
    let mut out = Vec::new();
    for tok in s.split_whitespace() {
        if tok == "?" || tok == "??" {
            out.push(None);
        } else if let Ok(v) = u8::from_str_radix(tok, 16) {
            out.push(Some(v));
        }
    }
    out
}

pub fn hex_bytes(s: &str) -> Vec<u8> {
    pattern(s).into_iter().map(|b| b.unwrap_or(0)).collect()
}

pub fn executable_code(mbi: &MEMORY_BASIC_INFORMATION) -> bool {
    if mbi.State != MEM_COMMIT || (mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0 {
        return false;
    }
    (mbi.Protect
        & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY))
        != 0
}

pub fn put_rel32(out: &mut Vec<u8>, from_next: usize, to: usize) {
    let rel = (to as i64 - from_next as i64) as i32;
    out.extend_from_slice(&rel.to_le_bytes());
}

pub fn rel32_at(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

pub fn in_rel32(a: usize, b: usize) -> bool {
    let d = a as i64 - b as i64;
    d > -REL32_LIMIT && d < REL32_LIMIT
}

pub fn jump_to(from: usize, to: usize, len: usize) -> Vec<u8> {
    let mut j = Vec::with_capacity(len.max(5));
    j.push(0xE9);
    put_rel32(&mut j, from + 5, to);
    while j.len() < len {
        j.push(0x90);
    }
    j
}

pub struct ExecRegion {
    pub base: usize,
    pub data: Vec<u8>,
}

pub struct ModuleSnapshot {
    pub regions: Vec<ExecRegion>,
}

impl ModuleSnapshot {
    pub fn read_at(&self, addr: usize, out: &mut [u8]) -> bool {
        for reg in &self.regions {
            if addr >= reg.base && addr.saturating_add(out.len()) <= reg.base + reg.data.len() {
                let off = addr - reg.base;
                out.copy_from_slice(&reg.data[off..off + out.len()]);
                return true;
            }
        }
        false
    }

    pub fn scan(&self, pat: &[Option<u8>], max_hits: usize) -> Vec<usize> {
        let mut hits = Vec::new();
        let pat_len = pat.len();
        if pat_len == 0 || max_hits == 0 {
            return hits;
        }

        // Longest contiguous non-wildcard run as anchor
        let (mut best_start, mut best_len) = (0usize, 0usize);
        let mut i = 0usize;
        while i < pat_len {
            if pat[i].is_none() {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < pat_len && pat[j].is_some() {
                j += 1;
            }
            if j - i > best_len {
                best_start = i;
                best_len = j - i;
            }
            i = j;
        }

        if best_len == 0 {
            for reg in &self.regions {
                if reg.data.len() < pat_len {
                    continue;
                }
                for pos in 0..=(reg.data.len() - pat_len) {
                    hits.push(reg.base + pos);
                    if hits.len() >= max_hits {
                        return hits;
                    }
                }
            }
            return hits;
        }

        let anchor: Vec<u8> = pat[best_start..best_start + best_len]
            .iter()
            .map(|b| b.unwrap())
            .collect();

        for reg in &self.regions {
            if reg.data.len() < pat_len {
                continue;
            }
            let max_start = reg.data.len() - pat_len;
            let mut search_from = best_start;
            let search_limit = max_start + best_start + best_len;
            while search_from + best_len <= search_limit && hits.len() < max_hits {
                let hay = &reg.data[search_from..search_limit];
                let Some(rel_idx) = hay.windows(best_len).position(|w| w == anchor.as_slice()) else {
                    break;
                };
                let match_idx = search_from + rel_idx;
                let start = match_idx - best_start;
                if start <= max_start {
                    let all_ok = pat
                        .iter()
                        .enumerate()
                        .all(|(k, b)| b.is_none_or(|v| reg.data[start + k] == v));
                    if all_ok {
                        hits.push(reg.base + start);
                    }
                }
                search_from = match_idx + 1;
            }
            if hits.len() >= max_hits {
                break;
            }
        }
        hits
    }

    pub fn scan_unique(&self, sig: &str) -> usize {
        let hits = self.scan(&pattern(sig), 2);
        if hits.len() == 1 { hits[0] } else { 0 }
    }
}

pub fn build_module_snapshot(proc: HANDLE, base: usize, size: usize) -> ModuleSnapshot {
    let mut regions = Vec::new();
    if proc.is_null() || base == 0 || size == 0 {
        return ModuleSnapshot { regions };
    }
    let end = base.saturating_add(size);
    let mut a = base;
    while a < end {
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let q = unsafe {
            VirtualQueryEx(
                proc,
                a as *const c_void,
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if q == 0 || mbi.RegionSize == 0 {
            break;
        }
        let region_end = (mbi.BaseAddress as usize)
            .saturating_add(mbi.RegionSize)
            .min(end);
        if executable_code(&mbi) && region_end > a {
            let mut data = vec![0u8; region_end - a];
            let mut got = 0usize;
            let ok = unsafe {
                ReadProcessMemory(
                    proc,
                    a as *const c_void,
                    data.as_mut_ptr() as *mut c_void,
                    data.len(),
                    &mut got,
                )
            };
            if ok != 0 && got > 0 {
                data.truncate(got);
                regions.push(ExecRegion { base: a, data });
            }
        }
        if region_end <= a {
            break;
        }
        a = region_end;
    }
    ModuleSnapshot { regions }
}

pub fn alloc_near_address(proc: HANDLE, target: usize, size: usize) -> usize {
    if proc.is_null() || target == 0 || size == 0 {
        return 0;
    }
    const GRANULARITY: usize = 0x10000;
    const MAX_REGIONS: usize = 65536;
    let aligned_size = (size + 0xFFF) & !0xFFF;

    let try_range = |start: usize, up: bool| -> usize {
        let mut a = start & !(GRANULARITY - 1);
        for _ in 0..MAX_REGIONS {
            if !in_rel32(a, target) {
                break;
            }
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let q = unsafe {
                VirtualQueryEx(
                    proc,
                    a as *const c_void,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if q == 0 || mbi.RegionSize == 0 {
                return 0;
            }
            let region_base = mbi.BaseAddress as usize;
            let region_end = region_base.saturating_add(mbi.RegionSize);
            if region_end <= region_base {
                return 0;
            }
            if mbi.State == MEM_FREE && mbi.RegionSize >= aligned_size {
                let cand = if up {
                    (region_base + GRANULARITY - 1) & !(GRANULARITY - 1)
                } else if region_end >= aligned_size {
                    let top = (region_end - aligned_size) & !(GRANULARITY - 1);
                    if top >= region_base { top } else { 0 }
                } else {
                    0
                };
                if cand >= region_base
                    && cand + aligned_size <= region_end
                    && in_rel32(cand, target)
                    && in_rel32(cand + aligned_size, target)
                {
                    let p = unsafe {
                        VirtualAllocEx(
                            proc,
                            cand as *const c_void,
                            aligned_size,
                            MEM_RESERVE | MEM_COMMIT,
                            PAGE_EXECUTE_READWRITE,
                        )
                    };
                    if !p.is_null() {
                        return p as usize;
                    }
                }
            }
            if up {
                if region_end <= a {
                    return 0;
                }
                a = region_end;
            } else {
                if region_base <= GRANULARITY {
                    return 0;
                }
                a = (region_base - 1) & !(GRANULARITY - 1);
            }
        }
        0
    };

    let p = try_range(target.saturating_add(GRANULARITY), true);
    if p != 0 {
        return p;
    }
    if target > GRANULARITY {
        try_range(target - GRANULARITY, false)
    } else {
        0
    }
}

pub fn write_exec_bytes(proc: HANDLE, addr: usize, bytes: &[u8]) -> bool {
    if proc.is_null() || addr == 0 || bytes.is_empty() {
        return false;
    }
    let p = addr as *mut c_void;
    let mut old = 0u32;
    if unsafe { VirtualProtectEx(proc, p, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return false;
    }
    let mut n = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            proc,
            p,
            bytes.as_ptr() as *const c_void,
            bytes.len(),
            &mut n,
        )
    };
    unsafe {
        VirtualProtectEx(proc, p, bytes.len(), old, &mut old);
        FlushInstructionCache(proc, p, bytes.len());
    }
    ok != 0 && n == bytes.len()
}

pub fn clear_left_hook_at(
    proc: HANDLE,
    base: usize,
    site: usize,
    orig: &[u8],
    cave_size: usize,
    code_offset: usize,
    max_gap_after_orig: usize,
    mem_out: &mut usize,
) -> bool {
    if proc.is_null() || site == 0 || orig.is_empty() || cave_size <= code_offset {
        return false;
    }
    let mut jmp = [0u8; 5];
    let mut n = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            proc,
            site as *const c_void,
            jmp.as_mut_ptr() as *mut c_void,
            jmp.len(),
            &mut n,
        )
    };
    if ok == 0 || n != 5 || jmp[0] != 0xE9 {
        return false;
    }
    let c = (site as i64 + 5 + rel32_at(&jmp, 1) as i64) as usize;
    if c < code_offset {
        return false;
    }
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let q = unsafe {
        VirtualQueryEx(
            proc,
            c as *const c_void,
            &mut mbi,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if q == 0 || !executable_code(&mbi) {
        return false;
    }
    let region_end = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
    let max_read = (cave_size - code_offset).min(region_end.saturating_sub(c));
    if max_read < orig.len() + 5 {
        return false;
    }
    let mut code = vec![0u8; max_read];
    let ok = unsafe {
        ReadProcessMemory(
            proc,
            c as *const c_void,
            code.as_mut_ptr() as *mut c_void,
            code.len(),
            &mut n,
        )
    };
    if ok == 0 || n < orig.len() + 5 {
        return false;
    }
    code.truncate(n);

    let back_target = site + orig.len();
    for i in 0..=(code.len() - orig.len() - 5) {
        if &code[i..i + orig.len()] != orig {
            continue;
        }
        let gap_start = i + orig.len();
        let gap_limit = (code.len() - 5).min(gap_start + max_gap_after_orig);
        for at in gap_start..=gap_limit {
            if code[at] != 0xE9 {
                continue;
            }
            let target = (c as i64 + at as i64 + 5 + rel32_at(&code, at + 1) as i64) as usize;
            if target != back_target {
                continue;
            }
            if !write_exec_bytes(proc, site, orig) {
                return false;
            }
            *mem_out = c - code_offset;
            log_write!(
                "removed a hook left by an earlier run at +{:X}",
                site.saturating_sub(base)
            );
            return true;
        }
    }
    false
}
