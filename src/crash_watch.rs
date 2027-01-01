use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, DBG_CONTINUE, DBG_EXCEPTION_NOT_HANDLED, EXCEPTION_ACCESS_VIOLATION,
    EXCEPTION_ARRAY_BOUNDS_EXCEEDED, EXCEPTION_BREAKPOINT, EXCEPTION_ILLEGAL_INSTRUCTION,
    EXCEPTION_INT_DIVIDE_BY_ZERO, EXCEPTION_IN_PAGE_ERROR, EXCEPTION_PRIV_INSTRUCTION,
    EXCEPTION_STACK_OVERFLOW, HANDLE, INVALID_HANDLE_VALUE, MAX_PATH, SYSTEMTIME,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    ContinueDebugEvent, DebugActiveProcess, DebugActiveProcessStop, DebugSetProcessKillOnExit,
    GetThreadContext, MiniDumpWriteDump, ReadProcessMemory, WaitForDebugEvent, CONTEXT,
    CREATE_PROCESS_DEBUG_EVENT, DEBUG_EVENT, EXCEPTION_DEBUG_EVENT, EXCEPTION_POINTERS,
    EXCEPTION_RECORD, EXIT_PROCESS_DEBUG_EVENT, LOAD_DLL_DEBUG_EVENT,
    MINIDUMP_EXCEPTION_INFORMATION, MiniDumpWithIndirectlyReferencedMemory,
    MiniDumpWithProcessThreadData, MiniDumpWithThreadInfo, MiniDumpWithUnloadedModules,
};
use windows_sys::Win32::System::ProcessStatus::{
    EnumProcessModulesEx, GetModuleBaseNameA, GetModuleInformation, LIST_MODULES_ALL, MODULEINFO,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    OpenThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};

use crate::{log, log_write};

const MAX_DUMPS: i32 = 3;
const WAIT_MS: u32 = 100;
const STACK_WORDS: usize = 48;
const CONTEXT_AMD64_FULL: u32 = 0x0010_000B;

#[derive(Debug, Clone)]
pub struct Range {
    pub name: String,
    pub start: usize,
    pub size: usize,
}

fn is_crash_code(code: u32) -> bool {
    let i = code as i32;
    i == EXCEPTION_ACCESS_VIOLATION
        || i == EXCEPTION_ILLEGAL_INSTRUCTION
        || i == EXCEPTION_PRIV_INSTRUCTION
        || i == EXCEPTION_STACK_OVERFLOW
        || i == EXCEPTION_INT_DIVIDE_BY_ZERO
        || i == EXCEPTION_IN_PAGE_ERROR
        || i == EXCEPTION_ARRAY_BOUNDS_EXCEEDED
        || code == 0xC000_0374 // heap corruption
        || code == 0xC000_0409 // fail fast / stack buffer overrun
}

fn timestamp() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn describe(ranges: &Arc<Mutex<Vec<Range>>>, process: HANDLE, addr: usize) -> String {
    {
        let guard = ranges.lock().unwrap_or_else(|e| e.into_inner());
        for r in guard.iter() {
            if r.start != 0 && addr >= r.start && addr < r.start.saturating_add(r.size) {
                return format!("{}+0x{:X} [TRAINER]", r.name, addr - r.start);
            }
        }
    }
    let mut mods = [std::ptr::null_mut(); 512];
    let mut needed = 0u32;
    let ok = unsafe {
        EnumProcessModulesEx(
            process,
            mods.as_mut_ptr(),
            std::mem::size_of_val(&mods) as u32,
            &mut needed,
            LIST_MODULES_ALL,
        )
    };
    if ok != 0 {
        let count = (needed as usize / std::mem::size_of::<*mut c_void>()).min(mods.len());
        for &m in &mods[..count] {
            let mut mi: MODULEINFO = unsafe { std::mem::zeroed() };
            let got = unsafe {
                GetModuleInformation(process, m, &mut mi, std::mem::size_of::<MODULEINFO>() as u32)
            };
            if got == 0 {
                continue;
            }
            let start = mi.lpBaseOfDll as usize;
            let end = start.saturating_add(mi.SizeOfImage as usize);
            if addr < start || addr >= end {
                continue;
            }
            let mut name_buf = [0u8; MAX_PATH as usize];
            let n = unsafe {
                GetModuleBaseNameA(process, m, name_buf.as_mut_ptr(), name_buf.len() as u32)
            };
            let mod_name = if n > 0 {
                String::from_utf8_lossy(&name_buf[..n as usize]).to_string()
            } else {
                "?".to_string()
            };
            return format!("{}+0x{:X}", mod_name, addr - start);
        }
    }
    format!("0x{:X}", addr)
}

fn on_exception(
    ranges: &Arc<Mutex<Vec<Range>>>,
    dumps: &Arc<AtomicI32>,
    seen: &mut Vec<usize>,
    process: HANDLE,
    ev: &DEBUG_EVENT,
) {
    let exc = unsafe { &ev.u.Exception };
    let rec = exc.ExceptionRecord;
    let first_chance = exc.dwFirstChance != 0;
    let addr = rec.ExceptionAddress as usize;
    let code = rec.ExceptionCode as u32;
    if !is_crash_code(code) && first_chance {
        return;
    }
    if seen.contains(&addr) {
        return;
    }
    seen.push(addr);

    log_write!(
        "CRASH: exception 0x{:08X} ({} chance) at {}, thread {}",
        code,
        if first_chance { "first" } else { "second" },
        describe(ranges, process, addr),
        ev.dwThreadId
    );
    if rec.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && rec.NumberParameters >= 2 {
        let kind = match rec.ExceptionInformation[0] {
            0 => "read",
            1 => "write",
            _ => "execute",
        };
        log_write!("  {kind} address 0x{:X}", rec.ExceptionInformation[1]);
    }

    let thread = unsafe {
        OpenThread(
            THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION | THREAD_SUSPEND_RESUME,
            0,
            ev.dwThreadId,
        )
    };
    let mut ctx: CONTEXT = unsafe { std::mem::zeroed() };
    ctx.ContextFlags = CONTEXT_AMD64_FULL;
    let have_ctx = !thread.is_null() && unsafe { GetThreadContext(thread, &mut ctx) } != 0;
    if have_ctx {
        log_write!("  rip {:016X} rsp {:016X} rbp {:016X}", ctx.Rip, ctx.Rsp, ctx.Rbp);
        log_write!(
            "  rax {:016X} rbx {:016X} rcx {:016X} rdx {:016X}",
            ctx.Rax, ctx.Rbx, ctx.Rcx, ctx.Rdx
        );
        log_write!(
            "  rsi {:016X} rdi {:016X} r8  {:016X} r9  {:016X}",
            ctx.Rsi, ctx.Rdi, ctx.R8, ctx.R9
        );
        log_write!(
            "  r10 {:016X} r11 {:016X} r12 {:016X} r13 {:016X}",
            ctx.R10, ctx.R11, ctx.R12, ctx.R13
        );
        log_write!("  r14 {:016X} r15 {:016X}", ctx.R14, ctx.R15);

        let mut stack = [0u64; STACK_WORDS];
        let mut n = 0usize;
        unsafe {
            ReadProcessMemory(
                process,
                ctx.Rsp as *const c_void,
                stack.as_mut_ptr() as *mut c_void,
                std::mem::size_of_val(&stack),
                &mut n,
            );
        }
        for (i, &val) in stack.iter().take(n / 8).enumerate() {
            let d = describe(ranges, process, val as usize);
            if d.contains('+') {
                log_write!("  [rsp+{:03X}] {:016X} {}", i * 8, val, d);
            }
        }
    }

    if dumps.load(Ordering::Relaxed) < MAX_DUMPS {
        let path = log::data_dir().join(format!("NierTrainer-crash-{}.dmp", timestamp()));
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let file = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_GENERIC_WRITE,
                0,
                std::ptr::null(),
                CREATE_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if file != INVALID_HANDLE_VALUE && !file.is_null() {
            let mut rec_copy: EXCEPTION_RECORD = rec;
            let mut ep = EXCEPTION_POINTERS {
                ExceptionRecord: &mut rec_copy,
                ContextRecord: &mut ctx,
            };
            let mut mei = MINIDUMP_EXCEPTION_INFORMATION {
                ThreadId: ev.dwThreadId,
                ExceptionPointers: &mut ep,
                ClientPointers: 0,
            };
            let dump_type = MiniDumpWithIndirectlyReferencedMemory
                | MiniDumpWithThreadInfo
                | MiniDumpWithUnloadedModules
                | MiniDumpWithProcessThreadData;
            let ok = unsafe {
                MiniDumpWriteDump(
                    process,
                    ev.dwProcessId,
                    file,
                    dump_type,
                    if have_ctx { &mut mei } else { std::ptr::null_mut() },
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            unsafe { CloseHandle(file) };
            dumps.fetch_add(1, Ordering::Relaxed);
            log_write!(
                "  dump {}: {}",
                if ok != 0 { "written" } else { "FAILED" },
                path.display()
            );
        }
    }
    if !thread.is_null() {
        unsafe { CloseHandle(thread) };
    }
}

pub struct Watch {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    dumps: Arc<AtomicI32>,
    pid: u32,
    ranges: Arc<Mutex<Vec<Range>>>,
}

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

impl Watch {
    pub fn new() -> Self {
        Self {
            thread: None,
            stop: Arc::new(AtomicBool::new(false)),
            active: Arc::new(AtomicBool::new(false)),
            dumps: Arc::new(AtomicI32::new(0)),
            pid: 0,
            ranges: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn dumps(&self) -> i32 {
        self.dumps.load(Ordering::Relaxed)
    }

    pub fn set_ranges(&self, ranges: Vec<Range>) {
        *self.ranges.lock().unwrap_or_else(|e| e.into_inner()) = ranges;
    }

    pub fn sync(&mut self, pid: u32, enabled: bool) {
        if !enabled || pid == 0 {
            if self.pid != 0 {
                self.stop();
            }
            return;
        }
        if pid == self.pid {
            return;
        }
        self.stop();
        self.pid = pid;
        self.stop.store(false, Ordering::SeqCst);

        let stop = Arc::clone(&self.stop);
        let active = Arc::clone(&self.active);
        let dumps = Arc::clone(&self.dumps);
        let ranges = Arc::clone(&self.ranges);

        self.thread = Some(thread::spawn(move || {
            if unsafe { DebugActiveProcess(pid) } == 0 {
                let err = unsafe { GetLastError() };
                log_write!("crash watch: cannot attach to pid {pid} (error {err}) - another debugger?");
                return;
            }
            unsafe { DebugSetProcessKillOnExit(0) };
            active.store(true, Ordering::SeqCst);
            log_write!("crash watch: attached to pid {pid}");

            let mut process: HANDLE = std::ptr::null_mut();
            let mut initial_break = true;
            let mut seen: Vec<usize> = Vec::new();

            while !stop.load(Ordering::Relaxed) {
                let mut ev: DEBUG_EVENT = unsafe { std::mem::zeroed() };
                if unsafe { WaitForDebugEvent(&mut ev, WAIT_MS) } == 0 {
                    continue;
                }
                let mut status = DBG_CONTINUE;
                match ev.dwDebugEventCode {
                    CREATE_PROCESS_DEBUG_EVENT => unsafe {
                        process = ev.u.CreateProcessInfo.hProcess;
                        if !ev.u.CreateProcessInfo.hFile.is_null() {
                            CloseHandle(ev.u.CreateProcessInfo.hFile);
                        }
                    },
                    LOAD_DLL_DEBUG_EVENT => unsafe {
                        if !ev.u.LoadDll.hFile.is_null() {
                            CloseHandle(ev.u.LoadDll.hFile);
                        }
                    },
                    EXCEPTION_DEBUG_EVENT => {
                        let code = unsafe { ev.u.Exception.ExceptionRecord.ExceptionCode };
                        if initial_break && code == EXCEPTION_BREAKPOINT {
                            initial_break = false;
                        } else {
                            if !process.is_null() {
                                on_exception(&ranges, &dumps, &mut seen, process, &ev);
                            }
                            status = DBG_EXCEPTION_NOT_HANDLED;
                        }
                    }
                    EXIT_PROCESS_DEBUG_EVENT => {
                        let code = unsafe { ev.u.ExitProcess.dwExitCode };
                        log_write!("game exited, code 0x{:08X}", code);
                        unsafe { ContinueDebugEvent(ev.dwProcessId, ev.dwThreadId, DBG_CONTINUE) };
                        active.store(false, Ordering::SeqCst);
                        return;
                    }
                    _ => {}
                }
                unsafe { ContinueDebugEvent(ev.dwProcessId, ev.dwThreadId, status) };
            }
            unsafe { DebugActiveProcessStop(pid) };
            active.store(false, Ordering::SeqCst);
            log_write!("crash watch: detached");
        }));
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self.pid = 0;
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop();
    }
}
