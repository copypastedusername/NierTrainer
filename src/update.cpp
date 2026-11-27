#include "update.h"
#include "log.h"

#include <windows.h>
#include <bcrypt.h>
#include <winhttp.h>

#include <cctype>
#include <cstdio>
#include <cstdlib>
#include <cstring>

#include "version.h"
#include "build_commit.h"

namespace update {
namespace {

constexpr DWORD kResolveMs = 5000, kConnectMs = 5000, kSendMs = 10000, kReceiveMs = 30000;
constexpr size_t kMinExeSize = 64 * 1024;
constexpr size_t kMaxDownload = 64 * 1024 * 1024;
constexpr int kMaxRedirects = 5;
constexpr DWORD kReadyTimeoutMs = 20000;
constexpr wchar_t kReadyEvent[] = L"Local\\NierTrainerUpdateReady";

std::wstring Widen(const std::string& s) {
    int n = MultiByteToWideChar(CP_UTF8, 0, s.c_str(), -1, nullptr, 0);
    std::wstring w(n > 0 ? n - 1 : 0, L'\0');
    if (n > 1) MultiByteToWideChar(CP_UTF8, 0, s.c_str(), -1, w.data(), n);
    return w;
}

std::string WinError(const char* what) { return std::string(what) + " (error " + std::to_string(GetLastError()) + ")"; }

// Only GitHub may serve the API answer and the release files. Downloads redirect from github.com to one
// of GitHub's asset hosts; every hop is validated before it is requested.
bool TrustedHost(const std::wstring& host) {
    for (const wchar_t* h : {L"api.github.com", L"github.com", L"objects.githubusercontent.com",
                             L"release-assets.githubusercontent.com"})
        if (_wcsicmp(host.c_str(), h) == 0) return true;
    return false;
}

struct Handle {
    HINTERNET h = nullptr;
    ~Handle() { if (h) WinHttpCloseHandle(h); }
};

bool CrackTrusted(const std::wstring& url, std::wstring& host, std::wstring& path) {
    URL_COMPONENTS uc{sizeof(uc)};
    wchar_t h[256] = {}, p[4096] = {}, extra[4096] = {};
    uc.lpszHostName = h;
    uc.dwHostNameLength = 256;
    uc.lpszUrlPath = p;
    uc.dwUrlPathLength = 4096;
    uc.lpszExtraInfo = extra;
    uc.dwExtraInfoLength = 4096;
    if (!WinHttpCrackUrl(url.c_str(), 0, 0, &uc) || uc.nScheme != INTERNET_SCHEME_HTTPS ||
        uc.nPort != INTERNET_DEFAULT_HTTPS_PORT || !TrustedHost(h))
        return false;
    host = h;
    std::wstring query = extra;
    size_t hash = query.find(L'#');  // fragments are never sent
    if (hash != std::wstring::npos) query.resize(hash);
    path = std::wstring(p) + query;  // signed asset URLs carry their token in the query
    return true;
}

bool HttpGet(const std::string& url, std::vector<uint8_t>& body, std::string& err) {
    Handle session{WinHttpOpen(L"NierTrainer-Updater/" NIER_TRAINER_VERSION_W, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                               WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0)};
    if (!session.h) { err = WinError("WinHttpOpen"); return false; }
    WinHttpSetTimeouts(session.h, kResolveMs, kConnectMs, kSendMs, kReceiveMs);

    std::wstring next = Widen(url);
    for (int hop = 0; hop <= kMaxRedirects; ++hop) {
        std::wstring host, path;
        if (!CrackTrusted(next, host, path)) { err = "untrusted url"; return false; }
        Handle conn{WinHttpConnect(session.h, host.c_str(), INTERNET_DEFAULT_HTTPS_PORT, 0)};
        if (!conn.h) { err = WinError("connect"); return false; }
        Handle req{WinHttpOpenRequest(conn.h, L"GET", path.c_str(), nullptr, WINHTTP_NO_REFERER,
                                      WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE)};
        if (!req.h) { err = WinError("request"); return false; }
        DWORD noRedirects = WINHTTP_DISABLE_REDIRECTS;  // followed below, after validation
        if (!WinHttpSetOption(req.h, WINHTTP_OPTION_DISABLE_FEATURE, &noRedirects, sizeof(noRedirects))) {
            err = WinError("redirect policy");
            return false;
        }
        const wchar_t* headers = L"Accept: application/vnd.github+json, application/octet-stream\r\n";
        if (!WinHttpSendRequest(req.h, headers, static_cast<DWORD>(-1L), WINHTTP_NO_REQUEST_DATA, 0, 0, 0) ||
            !WinHttpReceiveResponse(req.h, nullptr)) {
            err = WinError("no connection");
            return false;
        }
        DWORD status = 0, size = sizeof(status);
        WinHttpQueryHeaders(req.h, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_HEADER_NAME_BY_INDEX,
                            &status, &size, WINHTTP_NO_HEADER_INDEX);
        if (status == 301 || status == 302 || status == 303 || status == 307 || status == 308) {
            DWORD len = 0;
            WinHttpQueryHeaders(req.h, WINHTTP_QUERY_LOCATION, WINHTTP_HEADER_NAME_BY_INDEX, WINHTTP_NO_OUTPUT_BUFFER,
                                &len, WINHTTP_NO_HEADER_INDEX);
            if (!len || len > 16384) { err = "bad redirect"; return false; }
            std::wstring location(len / sizeof(wchar_t), L'\0');
            if (!WinHttpQueryHeaders(req.h, WINHTTP_QUERY_LOCATION, WINHTTP_HEADER_NAME_BY_INDEX, location.data(), &len,
                                     WINHTTP_NO_HEADER_INDEX)) {
                err = "bad redirect";
                return false;
            }
            location.resize(len / sizeof(wchar_t));
            if (location.rfind(L"//", 0) == 0) next = L"https:" + location;           // scheme-relative
            else if (!location.empty() && location[0] == L'/') next = L"https://" + host + location;  // path
            else next = location;  // absolute; anything else fails CrackTrusted
            continue;
        }
        if (status != 200) { err = "HTTP " + std::to_string(status); return false; }
        body.clear();
        for (;;) {
            DWORD avail = 0;
            if (!WinHttpQueryDataAvailable(req.h, &avail)) { err = WinError("read"); return false; }
            if (!avail) break;
            size_t at = body.size();
            if (at + avail > kMaxDownload) { err = "too large"; return false; }
            body.resize(at + avail);
            DWORD got = 0;
            if (!WinHttpReadData(req.h, body.data() + at, avail, &got)) { err = WinError("read"); return false; }
            body.resize(at + got);
        }
        return true;
    }
    err = "too many redirects";
    return false;
}

// "key": "string" inside the GitHub release object (no escapes in the fields we read).
std::string JsonString(const std::string& json, const std::string& key, size_t from = 0, size_t* end = nullptr) {
    size_t k = json.find("\"" + key + "\"", from);
    if (k == std::string::npos) return {};
    size_t colon = json.find(':', k);
    size_t q1 = json.find('"', colon + 1);
    size_t q2 = q1 == std::string::npos ? q1 : json.find('"', q1 + 1);
    if (colon == std::string::npos || q2 == std::string::npos) return {};
    if (end) *end = q2;
    return json.substr(q1 + 1, q2 - q1 - 1);
}

std::wstring SelfPath() {
    wchar_t buf[MAX_PATH];
    DWORD n = GetModuleFileNameW(nullptr, buf, MAX_PATH);
    return std::wstring(buf, n);
}

bool Sha256(const uint8_t* data, size_t size, uint8_t out[32]) {
    return BCryptHash(BCRYPT_SHA256_ALG_HANDLE, nullptr, 0, const_cast<PUCHAR>(data), static_cast<ULONG>(size), out,
                      32) == 0;
}

bool SameFileContent(HANDLE f, const uint8_t expected[32]) {
    LARGE_INTEGER size{};
    if (!GetFileSizeEx(f, &size) || size.QuadPart <= 0 || size.QuadPart > static_cast<LONGLONG>(kMaxDownload))
        return false;
    std::vector<uint8_t> data(static_cast<size_t>(size.QuadPart));
    LARGE_INTEGER zero{};
    DWORD got = 0;
    if (!SetFilePointerEx(f, zero, nullptr, FILE_BEGIN) ||
        !ReadFile(f, data.data(), static_cast<DWORD>(data.size()), &got, nullptr) || got != data.size())
        return false;
    uint8_t digest[32];
    return Sha256(data.data(), data.size(), digest) && std::memcmp(digest, expected, 32) == 0;
}

bool ParseSha256(const std::string& text, uint8_t out[32]) {
    // GitHub's asset "digest": "sha256:<64 hex>"
    const std::string prefix = "sha256:";
    if (text.size() != prefix.size() + 64 || text.compare(0, prefix.size(), prefix) != 0) return false;
    for (int i = 0; i < 32; ++i) {
        unsigned v = 0;
        if (std::sscanf(text.c_str() + prefix.size() + i * 2, "%2x", &v) != 1) return false;
        out[i] = static_cast<uint8_t>(v);
    }
    return true;
}

// SHA-256 of the exe this process was started from.
// Commit the release tag points at ("" if unknown). The tag comes from GitHub's JSON, so only plain tag
// characters go into the URL.
std::string ReleaseCommit(const std::string& tag) {
    if (tag.empty() || tag.size() > 64) return "";
    for (char ch : tag)
        if (!std::isalnum(static_cast<unsigned char>(ch)) && ch != '.' && ch != '-' && ch != '_') return "";
    std::vector<uint8_t> body;
    std::string err;
    if (!HttpGet("https://api.github.com/repos/" NIER_TRAINER_REPO "/commits/" + tag, body, err)) return "";
    std::string sha = JsonString(std::string(body.begin(), body.end()), "sha");  // the commit's own sha comes first
    if (sha.size() != 40) return "";
    for (char ch : sha)
        if (!std::isxdigit(static_cast<unsigned char>(ch))) return "";
    return sha;
}

bool SelfHash(uint8_t out[32]) {
    HANDLE f = CreateFileW(SelfPath().c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE, nullptr,
                           OPEN_EXISTING, 0, nullptr);
    if (f == INVALID_HANDLE_VALUE) return false;
    LARGE_INTEGER size{};
    std::vector<uint8_t> data;
    DWORD got = 0;
    bool ok = GetFileSizeEx(f, &size) && size.QuadPart > 0 && size.QuadPart < static_cast<LONGLONG>(kMaxDownload);
    if (ok) {
        data.resize(static_cast<size_t>(size.QuadPart));
        ok = ReadFile(f, data.data(), static_cast<DWORD>(data.size()), &got, nullptr) && got == data.size();
    }
    CloseHandle(f);
    return ok && Sha256(data.data(), data.size(), out);
}

}  // namespace

Updater::~Updater() { Join(); }

void Updater::Join() {
    if (worker_.joinable()) worker_.join();
}

void Updater::SetFailed(const std::string& why) {
    std::lock_guard<std::mutex> lock(mu_);
    error_ = why;
    state_ = State::Failed;
}

std::string Updater::Latest() const {
    std::lock_guard<std::mutex> lock(mu_);
    return latest_;
}

std::string Updater::Error() const {
    std::lock_guard<std::mutex> lock(mu_);
    return error_;
}

void Updater::CheckAsync() {
    State s = state_;
    if (s == State::Checking || s == State::Downloading || s == State::Ready) return;  // an install is pending
    Join();
    state_ = State::Checking;
    worker_ = std::thread([this] {
        std::vector<uint8_t> body;
        std::string err;
        if (!HttpGet("https://api.github.com/repos/" NIER_TRAINER_REPO "/releases/latest", body, err)) {
            SetFailed(err);
            return;
        }
        std::string json(body.begin(), body.end());
        std::string tag = JsonString(json, "tag_name");
        // Assets of this repository's own release only, by exact name.
        const std::string prefix = "https://github.com/" NIER_TRAINER_REPO "/releases/download/";
        const std::string exeName = "/" NIER_TRAINER_ASSET;
        auto pick = [&](const std::string& u, const std::string& suffix) {
            return u.size() > prefix.size() + suffix.size() && u.compare(0, prefix.size(), prefix) == 0 &&
                   u.compare(u.size() - suffix.size(), suffix.size(), suffix) == 0 &&
                   u.find("..") == std::string::npos && u.find('?') == std::string::npos;
        };
        // The exe asset of this repository's own release, by exact name, and its SHA-256 from GitHub.
        // In GitHub's asset objects "digest" comes before "browser_download_url".
        std::string exeUrl;
        uint8_t releaseHash[32] = {};
        bool haveHash = false;
        size_t assets = json.find("\"assets\"");
        for (size_t pos = assets == std::string::npos ? json.size() : assets;;) {
            size_t end = 0;
            std::string u = JsonString(json, "browser_download_url", pos, &end);
            if (u.empty()) break;
            if (pick(u, exeName)) {
                exeUrl = u;
                size_t objStart = json.rfind('{', json.rfind("\"browser_download_url\"", end));
                haveHash = ParseSha256(JsonString(json, "digest", objStart), releaseHash);
                break;
            }
            pos = end + 1;
        }
        uint8_t own[32];
        if (exeUrl.empty() || !haveHash || !SelfHash(own)) {
            SetFailed("release has no exe hash");
            return;
        }
        {
            std::lock_guard<std::mutex> lock(mu_);
            latest_ = tag;
            assetUrl_ = exeUrl;
            std::memcpy(releaseHash_, releaseHash, 32);
        }
        // Up to date when this exe is the release file, or when it was built from the commit the release tag
        // points at (another compiler gives other bytes for the same sources). Without a commit on either
        // side only the file hash decides.
        const std::string ownCommit = NIER_TRAINER_COMMIT, releaseCommit = ReleaseCommit(tag);
        const bool sameFile = std::memcmp(own, releaseHash, 32) == 0;
        const bool sameCommit = !ownCommit.empty() && ownCommit == releaseCommit;
        logx::Write("update check: release %s commit %.12s, this build %.12s, %s", tag.c_str(),
                    releaseCommit.empty() ? "?" : releaseCommit.c_str(), ownCommit.empty() ? "?" : ownCommit.c_str(),
                    sameFile ? "same file" : sameCommit ? "same commit" : "differs");
        state_ = sameFile || sameCommit ? State::UpToDate : State::Available;
    });
}

void Updater::DownloadAsync() {
    if (state_ != State::Available) return;
    Join();
    state_ = State::Downloading;
    worker_ = std::thread([this] {
        std::string exeUrl;
        {
            std::lock_guard<std::mutex> lock(mu_);
            exeUrl = assetUrl_;
        }
        std::vector<uint8_t> exe;
        std::string err;
        if (!HttpGet(exeUrl, exe, err)) { SetFailed(err); return; }
        if (exe.size() < kMinExeSize || exe[0] != 'M' || exe[1] != 'Z') { SetFailed("not an exe"); return; }
        uint8_t digest[32], expected[32];
        {
            std::lock_guard<std::mutex> lock(mu_);
            std::memcpy(expected, releaseHash_, 32);
        }
        // The download must be exactly the build GitHub lists for the release.
        if (!Sha256(exe.data(), exe.size(), digest) || std::memcmp(digest, expected, 32) != 0) {
            SetFailed("downloaded file does not match the release hash");
            return;
        }
        {
            std::lock_guard<std::mutex> lock(mu_);
            verified_ = std::move(exe);
            std::memcpy(digest_, digest, 32);
        }
        state_ = State::Ready;  // nothing touches the disk until the main thread commits
    });
}

bool Updater::CommitAndRestart(std::string& error) {
    if (state_ != State::Ready) { error = "nothing to install"; return false; }
    Join();
    std::vector<uint8_t> exe;
    uint8_t digest[32];
    {
        std::lock_guard<std::mutex> lock(mu_);
        exe = verified_;
        std::memcpy(digest, digest_, 32);
    }
    const std::wstring self = SelfPath(), staged = self + L".new", old = self + L".old", bad = self + L".bad";

    // 1) Write the verified bytes to a fresh file (CREATE_NEW: never reuse something placed there).
    DeleteFileW(staged.c_str());
    HANDLE f = CreateFileW(staged.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (f == INVALID_HANDLE_VALUE) { error = WinError("cannot create the new exe"); return false; }
    DWORD written = 0;
    bool ok = WriteFile(f, exe.data(), static_cast<DWORD>(exe.size()), &written, nullptr) && written == exe.size() &&
              FlushFileBuffers(f);
    CloseHandle(f);
    if (!ok) { DeleteFileW(staged.c_str()); error = WinError("cannot write the new exe"); return false; }

    // 2) Swap: the running exe can be renamed, not overwritten. It stays as .old until the new one is up.
    DeleteFileW(old.c_str());
    if (!MoveFileExW(self.c_str(), old.c_str(), MOVEFILE_WRITE_THROUGH)) {
        error = WinError("cannot move the current exe");
        DeleteFileW(staged.c_str());
        return false;
    }
    auto rollback = [&](const std::string& why) {
        MoveFileExW(self.c_str(), bad.c_str(), MOVEFILE_REPLACE_EXISTING);
        if (MoveFileExW(old.c_str(), self.c_str(), MOVEFILE_WRITE_THROUGH)) {
            DeleteFileW(bad.c_str());
            error = why;
        } else {
            error = why + "; restoring the previous exe failed, it is kept as " NIER_TRAINER_ASSET ".old";
        }
        return false;
    };
    if (!MoveFileExW(staged.c_str(), self.c_str(), MOVEFILE_WRITE_THROUGH)) {
        DeleteFileW(staged.c_str());
        return rollback(WinError("cannot place the new exe"));
    }

    // 3) Lock the file against writes/deletes and make sure it still holds exactly the verified bytes.
    HANDLE lock = CreateFileW(self.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (lock == INVALID_HANDLE_VALUE) return rollback(WinError("cannot open the new exe"));
    if (!SameFileContent(lock, digest)) {
        CloseHandle(lock);
        return rollback("the new exe changed on disk");
    }

    // 4) Start it and wait until it reports its first frame.
    HANDLE ready = CreateEventW(nullptr, TRUE, FALSE, kReadyEvent);
    std::wstring cmd = L"\"" + self + L"\" --after-update";
    logx::Write("update: starting the new version");
    logx::Close();  // the new instance opens NierTrainer.log itself
    STARTUPINFOW si{sizeof(si)};
    PROCESS_INFORMATION pi{};
    if (!ready || !CreateProcessW(self.c_str(), cmd.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) {
        std::string why = WinError("cannot start the new version");
        if (ready) CloseHandle(ready);
        CloseHandle(lock);
        logx::Reopen();
        logx::Write("update: %s, rolled back", why.c_str());
        return rollback(why);
    }
    CloseHandle(pi.hThread);
    HANDLE waits[] = {ready, pi.hProcess};
    DWORD w = WaitForMultipleObjects(2, waits, FALSE, kReadyTimeoutMs);
    bool started = w == WAIT_OBJECT_0;
    if (!started && WaitForSingleObject(pi.hProcess, 0) == WAIT_TIMEOUT) TerminateProcess(pi.hProcess, 1);
    if (!started) WaitForSingleObject(pi.hProcess, 5000);
    CloseHandle(pi.hProcess);
    CloseHandle(ready);
    CloseHandle(lock);
    if (!started) {
        logx::Reopen();
        logx::Write("update: the new version did not start, rolled back");
        return rollback("the new version did not start");
    }
    return true;
}

void Updater::SignalReady() {
    if (HANDLE e = OpenEventW(EVENT_MODIFY_STATE, FALSE, kReadyEvent)) {
        SetEvent(e);
        CloseHandle(e);
    }
}

void Updater::CleanupOldBinary() {
    // The previous exe is locked until the old process exits: retry for a short while in the background.
    std::thread([] {
        const std::wstring old = SelfPath() + L".old";
        for (int i = 0; i < 30 && GetFileAttributesW(old.c_str()) != INVALID_FILE_ATTRIBUTES; ++i) {
            if (DeleteFileW(old.c_str())) break;
            Sleep(1000);
        }
    }).detach();
}

}  // namespace update
