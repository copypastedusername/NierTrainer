#pragma once
// Minimal x64 emitter for the trainer's code caves.

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <initializer_list>
#include <utility>
#include <vector>

namespace game {

// Minimal x64 emitter with forward/backward rel32 labels.
struct Asm {
    std::vector<uint8_t> b;
    uintptr_t base;
    std::vector<std::pair<size_t, int>> fix;  // rel32 position -> label
    std::vector<size_t> labels;
    explicit Asm(uintptr_t at) : base(at) {}
    void bytes(std::initializer_list<uint8_t> v) { b.insert(b.end(), v); }
    void imm32(uint32_t v) { uint8_t t[4]; std::memcpy(t, &v, 4); b.insert(b.end(), t, t + 4); }
    void imm64(uint64_t v) { uint8_t t[8]; std::memcpy(t, &v, 8); b.insert(b.end(), t, t + 8); }
    int label() { labels.push_back(SIZE_MAX); return static_cast<int>(labels.size()) - 1; }
    void bind(int l) { labels[l] = b.size(); }
    void rel(int l) { fix.push_back({b.size(), l}); imm32(0); }
    // rel32 to an absolute address, measured from the end of the instruction (extra = bytes after the disp)
    void relAbs(uintptr_t target, int extra = 0) {
        uintptr_t next = base + b.size() + 4 + extra;
        imm32(static_cast<uint32_t>(static_cast<int64_t>(target) - static_cast<int64_t>(next)));
    }
    void callAbs(uintptr_t fn) { bytes({0x48, 0xB8}); imm64(fn); bytes({0xFF, 0xD0}); }  // mov rax,fn ; call rax
    bool finish() {
        for (auto [pos, l] : fix) {
            if (labels[l] == SIZE_MAX) return false;
            int32_t r = static_cast<int32_t>(static_cast<int64_t>(labels[l]) - static_cast<int64_t>(pos + 4));
            std::memcpy(&b[pos], &r, 4);
        }
        return true;
    }
};


}  // namespace game
