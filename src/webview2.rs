// Automatic silent Microsoft Edge WebView2 Runtime bootstrapper when missing.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, WaitForSingleObject, CREATE_NO_WINDOW, PROCESS_INFORMATION,
    STARTUPINFOW,
};

const BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
const MAX_DOWNLOAD_BYTES: usize = 32 * 1024 * 1024;
const MAX_REDIRECTS: usize = 8;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_trusted_microsoft_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "microsoft.com" || h.ends_with(".microsoft.com")
}

fn split_https_url(url: &str) -> Result<(String, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "WebView2 download URL must use HTTPS".to_string())?;
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host.is_empty() || !is_trusted_microsoft_host(host) {
        return Err(format!("Untrusted WebView2 download host: {host}"));
    }
    Ok((host.to_string(), path.to_string()))
}

fn query_location_header(hreq: *mut core::ffi::c_void) -> Option<String> {
    let mut len: u32 = 0;
    unsafe {
        WinHttpQueryHeaders(
            hreq,
            WINHTTP_QUERY_LOCATION,
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
        );
    }
    if len < 2 {
        return None;
    }
    let mut buf = vec![0u16; (len as usize / 2) + 1];
    let ok = unsafe {
        WinHttpQueryHeaders(
            hreq,
            WINHTTP_QUERY_LOCATION,
            std::ptr::null(),
            buf.as_mut_ptr() as *mut _,
            &mut len,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    let chars = (len as usize) / 2;
    let slice = &buf[..chars.min(buf.len())];
    let trimmed = slice.iter().take_while(|&&c| c != 0).copied().collect::<Vec<u16>>();
    String::from_utf16(&trimmed).ok()
}

fn download_bootstrapper(dest: &Path) -> Result<(), String> {
    let ua = to_wide("NierTrainer/1.0");
    let session = unsafe {
        WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    };
    if session.is_null() {
        return Err(format!("WinHttpOpen failed ({})", unsafe { GetLastError() }));
    }

    let mut current_url = BOOTSTRAPPER_URL.to_string();
    let result = (|| {
        for _ in 0..=MAX_REDIRECTS {
            let (host, path) = split_https_url(&current_url)?;
            let whost = to_wide(&host);
            let wpath = to_wide(&path);
            let wverb = to_wide("GET");

            let conn = unsafe { WinHttpConnect(session, whost.as_ptr(), 443, 0) };
            if conn.is_null() {
                return Err(format!("WinHttpConnect failed ({})", unsafe { GetLastError() }));
            }

            let req = unsafe {
                WinHttpOpenRequest(
                    conn,
                    wverb.as_ptr(),
                    wpath.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    WINHTTP_FLAG_SECURE,
                )
            };
            if req.is_null() {
                unsafe { WinHttpCloseHandle(conn) };
                return Err(format!("WinHttpOpenRequest failed ({})", unsafe { GetLastError() }));
            }

            // Handle redirects manually so every hop is checked against is_trusted_microsoft_host.
            let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            unsafe {
                let _ = WinHttpSetOption(
                    req,
                    WINHTTP_OPTION_REDIRECT_POLICY,
                    &policy as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
            }

            let sent = unsafe {
                WinHttpSendRequest(
                    req,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    0,
                    0,
                    0,
                )
            };
            let recvd = if sent != 0 {
                unsafe { WinHttpReceiveResponse(req, std::ptr::null_mut()) }
            } else {
                0
            };
            if recvd == 0 {
                let err = unsafe { GetLastError() };
                unsafe {
                    WinHttpCloseHandle(req);
                    WinHttpCloseHandle(conn);
                }
                return Err(format!("WebView2 download request failed ({err})"));
            }

            let mut status: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            let qok = unsafe {
                WinHttpQueryHeaders(
                    req,
                    WINHTTP_QUERY_STATUS_CODE | 0x2000_0000, // WINHTTP_QUERY_FLAG_NUMBER
                    std::ptr::null(),
                    &mut status as *mut u32 as *mut _,
                    &mut status_len,
                    std::ptr::null_mut(),
                )
            };
            if qok == 0 {
                unsafe {
                    WinHttpCloseHandle(req);
                    WinHttpCloseHandle(conn);
                }
                return Err("Failed to read HTTP status".into());
            }

            if (300..400).contains(&status) {
                let next = query_location_header(req);
                unsafe {
                    WinHttpCloseHandle(req);
                    WinHttpCloseHandle(conn);
                }
                match next {
                    Some(loc) => {
                        current_url = loc;
                        continue;
                    }
                    None => return Err(format!("HTTP {status} without Location header")),
                }
            }

            if status != 200 {
                unsafe {
                    WinHttpCloseHandle(req);
                    WinHttpCloseHandle(conn);
                }
                return Err(format!("WebView2 bootstrapper HTTP {status}"));
            }

            let mut file = File::create(dest).map_err(|e| format!("Failed to create temp installer: {e}"))?;
            let mut total = 0usize;
            let mut buf = [0u8; 16384];
            loop {
                let mut avail: u32 = 0;
                if unsafe { WinHttpQueryDataAvailable(req, &mut avail) } == 0 {
                    let err = unsafe { GetLastError() };
                    unsafe {
                        WinHttpCloseHandle(req);
                        WinHttpCloseHandle(conn);
                    }
                    return Err(format!("WinHttpQueryDataAvailable failed ({err})"));
                }
                if avail == 0 {
                    break;
                }
                let want = (avail as usize).min(buf.len()) as u32;
                let mut got: u32 = 0;
                if unsafe { WinHttpReadData(req, buf.as_mut_ptr() as *mut _, want, &mut got) } == 0 {
                    let err = unsafe { GetLastError() };
                    unsafe {
                        WinHttpCloseHandle(req);
                        WinHttpCloseHandle(conn);
                    }
                    return Err(format!("WinHttpReadData failed ({err})"));
                }
                if got == 0 {
                    break;
                }
                total += got as usize;
                if total > MAX_DOWNLOAD_BYTES {
                    unsafe {
                        WinHttpCloseHandle(req);
                        WinHttpCloseHandle(conn);
                    }
                    return Err("WebView2 bootstrapper exceeded size limit".into());
                }
                file.write_all(&buf[..got as usize])
                    .map_err(|e| format!("Failed to write temp installer: {e}"))?;
            }
            let _ = file.flush();
            unsafe {
                WinHttpCloseHandle(req);
                WinHttpCloseHandle(conn);
            }
            if total < 64 * 1024 {
                return Err("WebView2 bootstrapper download was truncated".into());
            }
            return Ok(());
        }
        Err("Too many redirects while downloading WebView2 bootstrapper".into())
    })();

    unsafe { WinHttpCloseHandle(session) };
    result
}

fn run_silent_install(installer: &Path) -> Result<(), String> {
    let mut cmd = to_wide(&format!("\"{}\" /silent /install", installer.display()));
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    let ok = unsafe {
        CreateProcessW(
            std::ptr::null(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NO_WINDOW,
            std::ptr::null(),
            std::ptr::null(),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(format!("Failed to launch WebView2 setup ({})", unsafe { GetLastError() }));
    }

    // Wait up to 5 minutes for the Evergreen bootstrapper to download and install silently.
    let wait_res = unsafe { WaitForSingleObject(pi.hProcess, 300_000) };
    let mut exit_code: u32 = 1;
    unsafe {
        GetExitCodeProcess(pi.hProcess, &mut exit_code);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }

    if wait_res != 0 {
        return Err("WebView2 silent installation timed out".into());
    }
    if exit_code != 0 {
        return Err(format!("WebView2 setup exited with code 0x{exit_code:X}"));
    }
    Ok(())
}

/// Ensures Microsoft Edge WebView2 Runtime is installed.
/// If missing, silently downloads and installs the official Microsoft Evergreen bootstrapper.
pub fn ensure_webview2_runtime() -> Result<(), String> {
    if wry::webview_version().is_ok() {
        return Ok(());
    }

    crate::log::write_line(
        "WebView2 Runtime not found; downloading official Microsoft Evergreen bootstrapper silently",
    );

    let temp_path: PathBuf = std::env::temp_dir().join(format!(
        "NierTrainer-WebView2Setup-{}.exe",
        std::process::id()
    ));

    let dl = download_bootstrapper(&temp_path);
    if let Err(e) = dl {
        let _ = std::fs::remove_file(&temp_path);
        crate::log::write_line(&format!("WebView2 download failed: {e}"));
        return Err(e);
    }

    let inst = run_silent_install(&temp_path);
    let _ = std::fs::remove_file(&temp_path);

    if wry::webview_version().is_ok() {
        crate::log::write_line("WebView2 Runtime installed silently");
        return Ok(());
    }
    if let Err(e) = inst {
        crate::log::write_line(&format!("WebView2 silent install failed: {e}"));
        return Err(e);
    }
    Err("WebView2 Runtime still unavailable after silent installation".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn test_webview2_download_live() {
        let tmp = std::env::temp_dir().join(format!(
            "nier-wv2-live-test-{}.exe",
            std::process::id()
        ));
        let res = download_bootstrapper(&tmp);
        assert!(res.is_ok(), "download_bootstrapper failed: {res:?}");
        let bytes = std::fs::read(&tmp).expect("read downloaded bootstrapper");
        let _ = std::fs::remove_file(&tmp);
        assert!(bytes.len() > 512 * 1024, "unexpected small size: {}", bytes.len());
        assert_eq!(&bytes[..2], b"MZ", "not a PE executable");
    }
}
