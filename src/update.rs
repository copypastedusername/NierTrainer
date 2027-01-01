// Self-update from GitHub releases.
// Strictly GitHub-only HTTPS:443 allowlist, SHA-256 verification, atomic swap with rollback.

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_SHARING_VIOLATION,
    ERROR_ACCESS_DENIED, MAX_PATH, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_CUSTOM, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::Storage::FileSystem::{
    DeleteFileW, MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateProcessW, GetCurrentProcessId, OpenEventW, SetEvent, TerminateProcess,
    WaitForMultipleObjects, WaitForSingleObject, EVENT_MODIFY_STATE, PROCESS_INFORMATION,
    STARTUPINFOW,
};

use crate::{log, log_write, version};

const INTERNET_SCHEME_HTTPS: i32 = 2;
const RESOLVE_MS: i32 = 5000;
const CONNECT_MS: i32 = 5000;
const SEND_MS: i32 = 10000;
const RECEIVE_MS: i32 = 30000;
const MIN_EXE_SIZE: usize = 64 * 1024;
const MAX_DOWNLOAD: usize = 64 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const READY_TIMEOUT_MS: u32 = 20000;
const READY_EVENT_PREFIX: &str = "Local\\NierTrainerUpdateReady-";
const READY_ARG_PREFIX: &str = "--ready-event=";

const TRUSTED_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum State {
    Idle = 0,
    Checking = 1,
    UpToDate = 2,
    Available = 3,
    Downloading = 4,
    Ready = 5,
    Failed = 6,
}

impl State {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Checking,
            2 => Self::UpToDate,
            3 => Self::Available,
            4 => Self::Downloading,
            5 => Self::Ready,
            6 => Self::Failed,
            _ => Self::Idle,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct HttpResponse {
    pub status: i32,
    pub body: Vec<u8>,
    pub rate_limit_remaining: i32,
    pub rate_limit_reset_unix: i64,
    pub retry_after_sec: i32,
}

pub trait HttpClient: Send + Sync {
    fn get(&self, url: &str) -> Result<HttpResponse, String>;
}

#[derive(Debug, Default, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub asset_url: String,
    pub sha256: [u8; 32],
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn trusted_host(host: &str) -> bool {
    if host.is_empty() || host.ends_with('.') {
        return false;
    }
    TRUSTED_HOSTS.iter().any(|&h| host.eq_ignore_ascii_case(h))
}

pub fn is_trusted_github_url(url: &str) -> Option<(String, String)> {
    if url.is_empty() {
        return None;
    }
    let wurl = to_wide_null(url);
    let mut host = [0u16; 256];
    let mut path = [0u16; 4096];
    let mut extra = [0u16; 4096];
    let mut user = [0u16; 256];
    let mut pass = [0u16; 256];
    let mut uc: URL_COMPONENTS = unsafe { std::mem::zeroed() };
    uc.dwStructSize = std::mem::size_of::<URL_COMPONENTS>() as u32;
    uc.lpszHostName = host.as_mut_ptr();
    uc.dwHostNameLength = host.len() as u32;
    uc.lpszUrlPath = path.as_mut_ptr();
    uc.dwUrlPathLength = path.len() as u32;
    uc.lpszExtraInfo = extra.as_mut_ptr();
    uc.dwExtraInfoLength = extra.len() as u32;
    uc.lpszUserName = user.as_mut_ptr();
    uc.dwUserNameLength = user.len() as u32;
    uc.lpszPassword = pass.as_mut_ptr();
    uc.dwPasswordLength = pass.len() as u32;

    if unsafe { WinHttpCrackUrl(wurl.as_ptr(), 0, 0, &mut uc) } == 0 {
        return None;
    }
    if uc.nScheme != INTERNET_SCHEME_HTTPS || uc.nPort != INTERNET_DEFAULT_HTTPS_PORT {
        return None;
    }
    if uc.dwUserNameLength != 0 || uc.dwPasswordLength != 0 {
        return None;
    }
    let host_str = String::from_utf16_lossy(&host[..uc.dwHostNameLength as usize]);
    if !trusted_host(&host_str) {
        return None;
    }
    let path_str = String::from_utf16_lossy(&path[..uc.dwUrlPathLength as usize]);
    let extra_str = String::from_utf16_lossy(&extra[..uc.dwExtraInfoLength as usize]);
    let query = extra_str.split('#').next().unwrap_or("");
    Some((host_str, format!("{path_str}{query}")))
}

pub fn is_safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

pub fn is_clean_commit_sha(commit: &str) -> bool {
    commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn parse_sha256_hex(text: &str) -> Option<[u8; 32]> {
    let hex = text.strip_prefix("sha256:")?;
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for i in 0..32 {
        let hi = (bytes[i * 2] as char).to_digit(16)?;
        let lo = (bytes[i * 2 + 1] as char).to_digit(16)?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Some(out)
}

fn valid_asset_download_url(url: &str, repo: &str, asset_name: &str) -> bool {
    let prefix = format!("https://github.com/{repo}/releases/download/");
    let suffix = format!("/{asset_name}");
    if url.len() <= prefix.len() + suffix.len() {
        return false;
    }
    if !url.starts_with(&prefix) || !url.ends_with(&suffix) {
        return false;
    }
    !url.contains("..") && !url.contains('?') && !url.contains('#') && !url.contains('@')
}

pub fn parse_release_json(
    json_text: &str,
    repo: &str,
    asset_name: &str,
) -> Result<ReleaseInfo, String> {
    let root: serde_json::Value =
        serde_json::from_str(json_text).map_err(|e| format!("invalid release JSON: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "release JSON is not an object".to_string())?;
    let tag = obj
        .get("tag_name")
        .and_then(|v| v.as_str())
        .filter(|t| is_safe_tag(t))
        .ok_or_else(|| "release JSON missing valid tag_name".to_string())?;
    let assets = obj
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "release has no exe asset".to_string())?;

    for asset in assets {
        let Some(aobj) = asset.as_object() else {
            continue;
        };
        let Some(url) = aobj
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .filter(|u| valid_asset_download_url(u, repo, asset_name))
        else {
            continue;
        };
        let sha256 = aobj
            .get("digest")
            .and_then(|v| v.as_str())
            .and_then(parse_sha256_hex)
            .ok_or_else(|| "release has no exe hash".to_string())?;
        return Ok(ReleaseInfo {
            tag: tag.to_string(),
            asset_url: url.to_string(),
            sha256,
        });
    }
    Err("release has no exe asset".to_string())
}

pub fn parse_commit_sha_json(json_text: &str) -> Option<String> {
    let root: serde_json::Value = serde_json::from_str(json_text).ok()?;
    let sha = root.get("sha")?.as_str()?;
    if is_clean_commit_sha(sha) {
        Some(sha.to_string())
    } else {
        None
    }
}

pub fn compute_sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

pub fn verify_sha256(data: &[u8], expected: &[u8; 32]) -> bool {
    &compute_sha256(data) == expected
}

pub fn format_http_error(r: &HttpResponse) -> String {
    if (r.status == 403 && r.rate_limit_remaining == 0) || r.status == 429 {
        if r.retry_after_sec > 0 {
            return format!(
                "GitHub rate limit reached; retry in {} s",
                r.retry_after_sec
            );
        }
        if r.rate_limit_reset_unix > 0 {
            return format!(
                "GitHub rate limit reached; retry after unix {}",
                r.rate_limit_reset_unix
            );
        }
        return "GitHub rate limit reached; try again later".to_string();
    }
    if r.status == 404 {
        return "no release found (HTTP 404)".to_string();
    }
    if (500..600).contains(&r.status) {
        return format!("GitHub server error (HTTP {})", r.status);
    }
    format!("HTTP {}", r.status)
}

struct WinHttpHandle(*mut c_void);
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn query_header_string(req: *mut c_void, query: u32, name: Option<&str>) -> String {
    let wname = name.map(to_wide_null);
    let name_ptr = wname.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null());
    let mut len = 0u32;
    unsafe {
        WinHttpQueryHeaders(
            req,
            query,
            name_ptr,
            std::ptr::null_mut(),
            &mut len,
            std::ptr::null_mut(),
        );
    }
    if len < 2 || len > 16384 || (len % 2) != 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len / 2) as usize];
    let ok = unsafe {
        WinHttpQueryHeaders(
            req,
            query,
            name_ptr,
            buf.as_mut_ptr() as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return String::new();
    }
    buf.truncate((len / 2) as usize);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf16_lossy(&buf)
}

pub struct WinHttpClient;

impl HttpClient for WinHttpClient {
    fn get(&self, url: &str) -> Result<HttpResponse, String> {
        let ua = to_wide_null(&format!("NierTrainer-Updater/{}", version::VERSION));
        let session = WinHttpHandle(unsafe {
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        });
        if session.0.is_null() {
            return Err(format!("WinHttpOpen (error {})", unsafe { GetLastError() }));
        }
        unsafe { WinHttpSetTimeouts(session.0, RESOLVE_MS, CONNECT_MS, SEND_MS, RECEIVE_MS) };

        let mut next = url.to_string();
        for _ in 0..=MAX_REDIRECTS {
            let (host, path) =
                is_trusted_github_url(&next).ok_or_else(|| "untrusted url".to_string())?;
            let whost = to_wide_null(&host);
            let wpath = to_wide_null(&path);
            let conn = WinHttpHandle(unsafe {
                WinHttpConnect(session.0, whost.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
            });
            if conn.0.is_null() {
                return Err(format!("connect (error {})", unsafe { GetLastError() }));
            }
            let wget = to_wide_null("GET");
            let req = WinHttpHandle(unsafe {
                WinHttpOpenRequest(
                    conn.0,
                    wget.as_ptr(),
                    wpath.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    WINHTTP_FLAG_SECURE,
                )
            });
            if req.0.is_null() {
                return Err(format!("request (error {})", unsafe { GetLastError() }));
            }
            let mut no_redirects = WINHTTP_DISABLE_REDIRECTS;
            if unsafe {
                WinHttpSetOption(
                    req.0,
                    WINHTTP_OPTION_DISABLE_FEATURE,
                    &mut no_redirects as *mut _ as *mut c_void,
                    std::mem::size_of_val(&no_redirects) as u32,
                )
            } == 0
            {
                return Err(format!("redirect policy (error {})", unsafe {
                    GetLastError()
                }));
            }
            let headers =
                to_wide_null("Accept: application/vnd.github+json, application/octet-stream\r\n");
            let sent = unsafe {
                WinHttpSendRequest(
                    req.0,
                    headers.as_ptr(),
                    u32::MAX,
                    std::ptr::null(),
                    0,
                    0,
                    0,
                )
            };
            if sent == 0 || unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) } == 0 {
                return Err(format!("no connection (error {})", unsafe {
                    GetLastError()
                }));
            }

            let mut status = 0u32;
            let mut sz = std::mem::size_of::<u32>() as u32;
            if unsafe {
                WinHttpQueryHeaders(
                    req.0,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    std::ptr::null(),
                    &mut status as *mut _ as *mut c_void,
                    &mut sz,
                    std::ptr::null_mut(),
                )
            } == 0
            {
                return Err(format!("status header (error {})", unsafe {
                    GetLastError()
                }));
            }

            let mut out = HttpResponse {
                status: status as i32,
                body: Vec::new(),
                rate_limit_remaining: query_header_string(
                    req.0,
                    WINHTTP_QUERY_CUSTOM,
                    Some("X-RateLimit-Remaining"),
                )
                .trim()
                .parse()
                .unwrap_or(-1),
                rate_limit_reset_unix: query_header_string(
                    req.0,
                    WINHTTP_QUERY_CUSTOM,
                    Some("X-RateLimit-Reset"),
                )
                .trim()
                .parse()
                .unwrap_or(0),
                retry_after_sec: query_header_string(
                    req.0,
                    WINHTTP_QUERY_CUSTOM,
                    Some("Retry-After"),
                )
                .trim()
                .parse()
                .unwrap_or(-1),
            };

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = query_header_string(req.0, WINHTTP_QUERY_LOCATION, None);
                if loc.is_empty() {
                    return Err("bad redirect".to_string());
                }
                next = if loc.starts_with("//") {
                    format!("https:{loc}")
                } else if loc.starts_with('/') {
                    format!("https://{host}{loc}")
                } else {
                    loc
                };
                continue;
            }

            if status != 200 {
                return Err(format_http_error(&out));
            }

            let content_len: i64 = query_header_string(req.0, WINHTTP_QUERY_CONTENT_LENGTH, None)
                .trim()
                .parse()
                .unwrap_or(-1);
            if content_len > MAX_DOWNLOAD as i64 {
                return Err("too large".to_string());
            }
            if content_len > 0 {
                out.body.reserve(content_len as usize);
            }

            loop {
                let mut avail = 0u32;
                if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                    return Err(format!("read (error {})", unsafe { GetLastError() }));
                }
                if avail == 0 {
                    break;
                }
                let at = out.body.len();
                if at + avail as usize > MAX_DOWNLOAD {
                    return Err("too large".to_string());
                }
                out.body.resize(at + avail as usize, 0);
                let mut got = 0u32;
                if unsafe {
                    WinHttpReadData(
                        req.0,
                        out.body[at..].as_mut_ptr() as *mut c_void,
                        avail,
                        &mut got,
                    )
                } == 0
                {
                    return Err(format!("read (error {})", unsafe { GetLastError() }));
                }
                out.body.truncate(at + got as usize);
                if got == 0 {
                    return Err("connection closed prematurely".to_string());
                }
            }
            return Ok(out);
        }
        Err("too many redirects".to_string())
    }
}

fn self_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; MAX_PATH as usize];
    loop {
        let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
        if n == 0 {
            return None;
        }
        if (n as usize) < buf.len() {
            buf.truncate(n as usize);
            return Some(PathBuf::from(String::from_utf16_lossy(&buf)));
        }
        if buf.len() >= 32768 {
            return None;
        }
        buf.resize(buf.len() * 2, 0);
    }
}

fn sha256_file(path: &Path) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let meta = f.metadata().ok()?;
    if meta.len() == 0 || meta.len() > MAX_DOWNLOAD as u64 {
        return None;
    }
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().into())
}

fn make_nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = unsafe { GetCurrentProcessId() } as u128;
    format!("{:016x}", (nanos ^ (pid << 32)) as u64)
}

fn move_with_retry(from: &Path, to: &Path, flags: u32) -> bool {
    let wfrom = to_wide_null(&from.to_string_lossy());
    let wto = to_wide_null(&to.to_string_lossy());
    for _ in 0..5 {
        if unsafe { MoveFileExW(wfrom.as_ptr(), wto.as_ptr(), flags) } != 0 {
            return true;
        }
        let err = unsafe { GetLastError() };
        if err != ERROR_SHARING_VIOLATION && err != ERROR_ACCESS_DENIED {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    false
}

#[derive(Default)]
struct SharedData {
    latest: String,
    asset_url: String,
    error: String,
    release_commit: String,
    verified: Vec<u8>,
    digest: [u8; 32],
    release_hash: [u8; 32],
}

pub struct Updater {
    http: Arc<dyn HttpClient>,
    state: Arc<AtomicU8>,
    data: Arc<Mutex<SharedData>>,
    worker: Option<JoinHandle<()>>,
}

impl Default for Updater {
    fn default() -> Self {
        Self::new(Arc::new(WinHttpClient))
    }
}

impl Updater {
    pub fn new(client: Arc<dyn HttpClient>) -> Self {
        Self {
            http: client,
            state: Arc::new(AtomicU8::new(State::Idle as u8)),
            data: Arc::new(Mutex::new(SharedData::default())),
            worker: None,
        }
    }

    fn join(&mut self) {
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }

    pub fn state(&self) -> State {
        State::from_u8(self.state.load(Ordering::Relaxed))
    }

    pub fn latest(&self) -> String {
        self.data.lock().unwrap_or_else(|e| e.into_inner()).latest.clone()
    }

    pub fn error(&self) -> String {
        self.data.lock().unwrap_or_else(|e| e.into_inner()).error.clone()
    }

    pub fn own_commit(&self) -> String {
        version::BUILD_COMMIT.to_string()
    }

    pub fn release_commit(&self) -> String {
        self.data
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .release_commit
            .clone()
    }

    pub fn set_failed(&self, why: &str) {
        self.data.lock().unwrap_or_else(|e| e.into_inner()).error = why.to_string();
        self.state.store(State::Failed as u8, Ordering::SeqCst);
    }

    pub fn check_async(&mut self) {
        let s = self.state();
        if matches!(s, State::Checking | State::Downloading | State::Ready) {
            return;
        }
        self.join();
        self.state.store(State::Checking as u8, Ordering::SeqCst);
        let http = Arc::clone(&self.http);
        let state = Arc::clone(&self.state);
        let data = Arc::clone(&self.data);

        self.worker = Some(thread::spawn(move || {
            let url = format!(
                "https://api.github.com/repos/{}/releases/latest",
                version::REPO
            );
            let resp = match http.get(&url) {
                Ok(r) => r,
                Err(e) => {
                    data.lock().unwrap_or_else(|x| x.into_inner()).error = e;
                    state.store(State::Failed as u8, Ordering::SeqCst);
                    return;
                }
            };
            let text = String::from_utf8_lossy(&resp.body);
            let info = match parse_release_json(&text, version::REPO, version::ASSET) {
                Ok(i) => i,
                Err(e) => {
                    data.lock().unwrap_or_else(|x| x.into_inner()).error = e;
                    state.store(State::Failed as u8, Ordering::SeqCst);
                    return;
                }
            };
            let Some(own_hash) = self_path().and_then(|p| sha256_file(&p)) else {
                data.lock().unwrap_or_else(|x| x.into_inner()).error =
                    "cannot hash running exe".to_string();
                state.store(State::Failed as u8, Ordering::SeqCst);
                return;
            };
            {
                let mut d = data.lock().unwrap_or_else(|x| x.into_inner());
                d.latest = info.tag.clone();
                d.asset_url = info.asset_url.clone();
                d.release_hash = info.sha256;
                d.release_commit.clear();
            }
            let same_file = own_hash == info.sha256;
            let own_commit = version::BUILD_COMMIT;
            let mut same_commit = false;
            let mut rel_commit = String::new();
            if !same_file && is_clean_commit_sha(own_commit) && is_safe_tag(&info.tag) {
                let curl = format!(
                    "https://api.github.com/repos/{}/commits/{}",
                    version::REPO,
                    info.tag
                );
                if let Ok(cresp) = http.get(&curl) {
                    let ctext = String::from_utf8_lossy(&cresp.body);
                    if let Some(sha) = parse_commit_sha_json(&ctext) {
                        same_commit = sha == own_commit;
                        rel_commit = sha;
                        data.lock().unwrap_or_else(|x| x.into_inner()).release_commit =
                            rel_commit.clone();
                    }
                }
            }
            log_write!(
                "update check: release {} commit {:.12}, this build {:.12}, {}",
                info.tag,
                if rel_commit.is_empty() { "?" } else { &rel_commit },
                if own_commit.is_empty() { "?" } else { own_commit },
                if same_file {
                    "same file"
                } else if same_commit {
                    "same commit"
                } else {
                    "differs"
                }
            );
            let next = if same_file || same_commit {
                State::UpToDate
            } else {
                State::Available
            };
            state.store(next as u8, Ordering::SeqCst);
        }));
    }

    pub fn download_async(&mut self) {
        if self.state() != State::Available {
            return;
        }
        self.join();
        self.state.store(State::Downloading as u8, Ordering::SeqCst);
        let http = Arc::clone(&self.http);
        let state = Arc::clone(&self.state);
        let data = Arc::clone(&self.data);

        self.worker = Some(thread::spawn(move || {
            let (exe_url, expected) = {
                let mut d = data.lock().unwrap_or_else(|x| x.into_inner());
                d.verified.clear();
                (d.asset_url.clone(), d.release_hash)
            };
            let resp = match http.get(&exe_url) {
                Ok(r) => r,
                Err(e) => {
                    data.lock().unwrap_or_else(|x| x.into_inner()).error = e;
                    state.store(State::Failed as u8, Ordering::SeqCst);
                    return;
                }
            };
            if resp.body.len() < MIN_EXE_SIZE || &resp.body[..2] != b"MZ" {
                data.lock().unwrap_or_else(|x| x.into_inner()).error = "not an exe".to_string();
                state.store(State::Failed as u8, Ordering::SeqCst);
                return;
            }
            let digest = compute_sha256(&resp.body);
            if digest != expected {
                data.lock().unwrap_or_else(|x| x.into_inner()).error =
                    "downloaded file does not match the release hash".to_string();
                state.store(State::Failed as u8, Ordering::SeqCst);
                return;
            }
            {
                let mut d = data.lock().unwrap_or_else(|x| x.into_inner());
                d.verified = resp.body;
                d.digest = digest;
            }
            state.store(State::Ready as u8, Ordering::SeqCst);
        }));
    }

    pub fn commit_and_restart(&mut self) -> Result<(), String> {
        if self.state() != State::Ready {
            return Err("nothing to install".to_string());
        }
        self.join();
        let (exe, digest) = {
            let mut d = self.data.lock().unwrap_or_else(|x| x.into_inner());
            (std::mem::take(&mut d.verified), d.digest)
        };
        if exe.is_empty() {
            return Err("nothing to install".to_string());
        }
        let self_exe = self_path().ok_or_else(|| "cannot locate current exe".to_string())?;
        let nonce = make_nonce();
        let staged = PathBuf::from(format!("{}.new.{nonce}", self_exe.display()));
        let old = PathBuf::from(format!("{}.old.{nonce}", self_exe.display()));
        let bad = PathBuf::from(format!("{}.bad.{nonce}", self_exe.display()));

        {
            let mut f = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&staged)
                .map_err(|e| format!("cannot create the new exe: {e}"))?;
            f.write_all(&exe)
                .and_then(|_| f.flush())
                .map_err(|e| {
                    let _ = fs::remove_file(&staged);
                    format!("cannot write the new exe: {e}")
                })?;
        }

        if !move_with_retry(&self_exe, &old, MOVEFILE_WRITE_THROUGH) {
            let _ = fs::remove_file(&staged);
            return Err("cannot move the current exe".to_string());
        }

        let rollback = |why: String| -> Result<(), String> {
            let moved_bad = move_with_retry(&self_exe, &bad, MOVEFILE_REPLACE_EXISTING);
            let flags = MOVEFILE_WRITE_THROUGH
                | if moved_bad { 0 } else { MOVEFILE_REPLACE_EXISTING };
            if move_with_retry(&old, &self_exe, flags) {
                if moved_bad {
                    let _ = fs::remove_file(&bad);
                }
                Err(why)
            } else {
                Err(format!(
                    "{why}; restoring the previous exe failed, it is kept as {}",
                    old.file_name().unwrap_or_default().to_string_lossy()
                ))
            }
        };

        if !move_with_retry(&staged, &self_exe, MOVEFILE_WRITE_THROUGH) {
            let _ = fs::remove_file(&staged);
            return rollback("cannot place the new exe".to_string());
        }

        if sha256_file(&self_exe) != Some(digest) {
            return rollback("the new exe changed on disk".to_string());
        }

        let pid = unsafe { GetCurrentProcessId() };
        let event_name = format!("{READY_EVENT_PREFIX}{pid}-{nonce}");
        let wevent = to_wide_null(&event_name);
        let ready = unsafe { CreateEventW(std::ptr::null(), 1, 0, wevent.as_ptr()) };
        if ready.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            if !ready.is_null() {
                unsafe { CloseHandle(ready) };
            }
            return rollback("could not create unique update event".to_string());
        }

        let mut cmd = to_wide_null(&format!(
            "\"{}\" --after-update {READY_ARG_PREFIX}{event_name}",
            self_exe.display()
        ));
        let wself = to_wide_null(&self_exe.to_string_lossy());
        log_write!("update: starting the new version");
        log::close();

        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let created = unsafe {
            CreateProcessW(
                wself.as_ptr(),
                cmd.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                0,
                std::ptr::null(),
                std::ptr::null(),
                &si,
                &mut pi,
            )
        };
        if created == 0 {
            unsafe { CloseHandle(ready) };
            log::reopen();
            let why = format!("cannot start the new version (error {})", unsafe {
                GetLastError()
            });
            log_write!("update: {why}, rolled back");
            return rollback(why);
        }
        unsafe { CloseHandle(pi.hThread) };
        let waits = [ready, pi.hProcess];
        let w = unsafe { WaitForMultipleObjects(2, waits.as_ptr(), 0, READY_TIMEOUT_MS) };
        let started = w == WAIT_OBJECT_0;
        if !started {
            if unsafe { WaitForSingleObject(pi.hProcess, 0) } == WAIT_TIMEOUT {
                unsafe { TerminateProcess(pi.hProcess, 1) };
            }
            unsafe { WaitForSingleObject(pi.hProcess, 5000) };
        }
        unsafe {
            CloseHandle(pi.hProcess);
            CloseHandle(ready);
        }
        if !started {
            log::reopen();
            log_write!("update: the new version did not start, rolled back");
            return rollback("the new version did not start".to_string());
        }
        Ok(())
    }

    pub fn signal_ready() {
        for arg in std::env::args().skip(1) {
            if let Some(cand) = arg.strip_prefix(READY_ARG_PREFIX) {
                if cand.starts_with(READY_EVENT_PREFIX) && cand.len() < 128 {
                    let w = to_wide_null(cand);
                    let h = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, w.as_ptr()) };
                    if !h.is_null() {
                        unsafe {
                            SetEvent(h);
                            CloseHandle(h);
                        }
                    }
                }
                break;
            }
        }
    }

    pub fn cleanup_old_binary() {
        let Some(self_exe) = self_path() else { return };
        let Some(dir) = self_exe.parent().map(Path::to_path_buf) else {
            return;
        };
        let base_old = format!(
            "{}.old",
            self_exe.file_name().unwrap_or_default().to_string_lossy()
        );
        let sweep = |d: &Path, prefix: &str| -> bool {
            let mut any_left = false;
            if let Ok(entries) = fs::read_dir(d) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name == prefix || name.starts_with(&format!("{prefix}.")) {
                        let w = to_wide_null(&e.path().to_string_lossy());
                        if unsafe { DeleteFileW(w.as_ptr()) } == 0 {
                            any_left = true;
                        }
                    }
                }
            }
            any_left
        };
        if !sweep(&dir, &base_old) {
            return;
        }
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        thread::spawn(move || {
            for _ in 0..150 {
                if !sweep(&dir, &base_old) {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            RUNNING.store(false, Ordering::SeqCst);
        });
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.join();
    }
}
