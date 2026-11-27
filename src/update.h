#pragma once
// Self-update from GitHub releases.
//
//  - On start a worker asks GitHub for the latest release of this repository and compares the SHA-256
//    GitHub lists for its exe with the hash of the running exe: any difference means an update.
//  - On request the worker downloads the release exe into memory (GitHub hosts only, this repository's
//    own release asset only).
//  - The main thread, after the game has been restored, swaps the files, starts the new exe and waits
//    for it to report that it is up. If it doesn't, the previous exe is put back.

#include <atomic>
#include <cstdint>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace update {

enum class State { Idle, Checking, UpToDate, Available, Downloading, Ready, Failed };

class Updater {
public:
    Updater() = default;
    ~Updater();
    Updater(const Updater&) = delete;
    Updater& operator=(const Updater&) = delete;

    void CheckAsync();     // GET releases/latest in the background
    void DownloadAsync();  // download the exe; State::Ready when its bytes are in memory

    // Main thread only, after the game is restored and the single-instance mutex is released.
    // Returns true when the new trainer is running (the caller exits); on false the old exe is in place.
    bool CommitAndRestart(std::string& error);

    State GetState() const { return state_; }
    std::string Latest() const;
    std::string Error() const;
    void SetFailed(const std::string& why);

    static void SignalReady();       // new exe: first frame is on screen
    static void CleanupOldBinary();  // remove the previous exe once it is no longer running

private:
    void Join();

    std::atomic<State> state_{State::Idle};
    mutable std::mutex mu_;
    std::string latest_, assetUrl_, error_;
    std::vector<uint8_t> verified_;  // downloaded exe, set by the worker before State::Ready
    uint8_t digest_[32] = {};
    uint8_t releaseHash_[32] = {};  // SHA-256 GitHub lists for the release exe
    std::thread worker_;
};

}  // namespace update
