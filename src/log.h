#pragma once
// Plain-text log in %APPDATA%\NierTrainer (NierTrainer.log). Thread-safe, flushed on every line.

#include <string>

namespace logx {

std::string DataDir();  // %APPDATA%\NierTrainer, with a trailing backslash (narrow-char safe)
void Init();           // opens the log; the previous one is kept as NierTrainer.old.log
void Write(const char* fmt, ...);
void Close();   // releases the file (before the updated exe starts and opens it)
void Reopen();  // appends again (the update was rolled back)

}  // namespace logx
