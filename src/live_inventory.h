#pragma once
// The running game's inventory block: read once per frame, every change written straight into the game.

#include <cstring>
#include <vector>

#include "game.h"
#include "inventory.h"

class LiveInventory : public inv::View {
public:
    explicit LiveInventory(game::Trainer& t) : t_(t) {}

    bool Refresh() { return ok_ = t_.ReadInventoryBlock(d_); }
    bool Ok() const { return ok_; }

    int I32(size_t at) const override {
        int v = -1;
        if (at + 4 <= d_.size()) std::memcpy(&v, d_.data() + at, 4);
        return v;
    }
    void Put(size_t at, const void* p, size_t n) override {
        if (at + n > d_.size() || !t_.WriteInventoryBytes(at, p, n)) return;
        std::memcpy(d_.data() + at, p, n);  // so the rest of this frame sees it too
    }

private:
    game::Trainer& t_;
    std::vector<uint8_t> d_;
    bool ok_ = false;
};
