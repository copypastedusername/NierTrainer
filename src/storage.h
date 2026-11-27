#pragma once
// Where the trainer keeps its files: %APPDATA%\NierTrainer (settings, logs, crash dumps, save backups).

#include <filesystem>
#include <string>

namespace storage {

std::filesystem::path Dir();  // created on first use
std::string DirA();           // the same folder for narrow-char APIs (8.3 short path, always ASCII), trailing '\'

// Once per start, before anything opens its files: moves what older versions left next to the exe
// (trainer.ini, logs, crash dumps, save_backups) into Dir(). Returns how many entries were moved.
int MigrateFromExeFolder();

}  // namespace storage
