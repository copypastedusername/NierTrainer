#include "app.h"

#include <shellapi.h>

#include <cmath>
#include <cstdio>
#include <iterator>
#include <thread>

#include "imgui.h"
#include "i18n.h"
#include "chips.h"
#include "items.h"
#include "names_ru.h"
#include "log.h"
#include "storage.h"
#include "version.h"
#include "warps.h"
#include "ui.h"

using game::PatchId;
using game::PatchState;
using hotkeys::Action;

namespace {

constexpr int kFundsCap = 9999999;  // the game's money limit

// 1234567 -> "1 234 567", the way the game and the notifications show amounts.
std::string Grouped(int v) {
    std::string d = std::to_string(v < 0 ? -v : v), out;
    for (size_t i = 0; i < d.size(); ++i) {
        if (i && (d.size() - i) % 3 == 0) out += ' ';
        out += d[i];
    }
    return v < 0 ? "-" + out : out;
}

constexpr float kPad = 16;         // window side inset
constexpr float kRowH = 62;        // two-line row
constexpr float kKeyRowH = 48;     // one-line row
constexpr float kRowInset = 14;    // text inset inside a group
constexpr float kFooterH = 70;
constexpr float kToastSec = 2.4f;
constexpr float kActionW = 128;  // every row action button has the same size



struct RowGeom {
    ImVec2 pos;
    float w, h;
};

RowGeom RowBegin(float h) {
    return RowGeom{ImGui::GetCursorScreenPos(), ImGui::GetContentRegionAvail().x, ui::S(h)};
}

void RowHover(const RowGeom& r, bool hovered) {
    float t = ui::Animate(ImGui::GetID("hover"), hovered ? 1.0f : 0.0f, 24.0f);
    if (t <= 0.0f) return;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    float in = ui::S(4);
    ImVec4 c = ImGui::ColorConvertU32ToFloat4(ui::col::kRaised);
    c.w *= t;
    dl->AddRectFilled(ImVec2(r.pos.x + in, r.pos.y + in), ImVec2(r.pos.x + r.w - in, r.pos.y + r.h - in),
                      ImGui::ColorConvertFloat4ToU32(c), ui::S(7));
}

// Title over hint, clipped before `right` so long text never runs under controls.
void RowText(const RowGeom& r, float right, const char* title, ImU32 titleCol, const char* hint, ImU32 hintCol,
             ImFont* hintFont = nullptr) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ui::Fonts& f = ui::GetFonts();
    dl->PushClipRect(r.pos, ImVec2(right - ui::S(8), r.pos.y + r.h), true);
    float x = r.pos.x + ui::S(kRowInset);
    if (hint) {
        ImVec2 ts = ui::Measure(f.semibold, 14, title);
        ImVec2 hs = ui::Measure(hintFont ? hintFont : f.regular, 12, hint);
        float total = ts.y + ui::S(1) + hs.y;
        float y = r.pos.y + (r.h - total) * 0.5f;
        ui::Text(dl, f.semibold, 14, ImVec2(x, y), titleCol, title);
        ui::Text(dl, hintFont ? hintFont : f.regular, 12, ImVec2(x, y + ts.y + ui::S(1)), hintCol, hint);
    } else {
        ImVec2 ts = ui::Measure(f.semibold, 13, title);
        ui::Text(dl, f.semibold, 13, ImVec2(x, r.pos.y + (r.h - ts.y) * 0.5f), titleCol, title);
    }
    dl->PopClipRect();
}

void RowEnd(const RowGeom& r) {
    ImGui::SetCursorScreenPos(ImVec2(r.pos.x, r.pos.y + r.h));
    ImGui::Dummy(ImVec2(r.w, 0));
}

}  // namespace

void App::Init() {
    const int moved = storage::MigrateFromExeFolder();  // before anything opens its files
    logx::Init();
    if (moved) logx::Write("moved %d old files from the exe folder to %s", moved, logx::DataDir().c_str());
    saves::AutoBackupIfChanged();
    keys_.Load();
    LoadSettings();  // before the update check, so a saved opt-out is honoured
    logx::Write("settings: crash dumps %s", crashDumps_ ? "on" : "off");
    keys_.Start();
    if (checkUpdates_) updater_.CheckAsync();
}

bool App::Shutdown() {
    bool restored = trainer_.RestoreAll();
    crashWatch_.Sync(0, false);
    logx::Write("exit");
    SaveSettings();
    return restored;
}

void App::UpdateFailed(const std::string& error) {
    installTried_ = true;
    updater_.SetFailed(error);
}

void App::LoadSettings() {
    const std::string ini = hotkeys::IniPath();
    sound_ = GetPrivateProfileIntA("settings", "sound", 1, ini.c_str()) != 0;
    checkUpdates_ = GetPrivateProfileIntA("settings", "check_updates", 1, ini.c_str()) != 0;
    crashDumps_ = GetPrivateProfileIntA("settings", "crash_dumps", 0, ini.c_str()) != 0;
    char lang[8] = {};
    GetPrivateProfileStringA("settings", "language", "", lang, sizeof(lang), ini.c_str());
    if (lang[0] == 'r') i18n::SetLang(i18n::Lang::Ru);
    else if (lang[0] == 'e') i18n::SetLang(i18n::Lang::En);
    else i18n::SetLang(i18n::SystemLang());
}

void App::SaveSettings() const {
    const std::string ini = hotkeys::IniPath();
    WritePrivateProfileStringA("settings", "sound", sound_ ? "1" : "0", ini.c_str());
    WritePrivateProfileStringA("settings", "check_updates", checkUpdates_ ? "1" : "0", ini.c_str());
    WritePrivateProfileStringA("settings", "crash_dumps", crashDumps_ ? "1" : "0", ini.c_str());
    WritePrivateProfileStringA("settings", "language", i18n::GetLang() == i18n::Lang::Ru ? "ru" : "en", ini.c_str());
}

void App::Notify(const std::string& text, bool positive) {
    toast_ = text;
    toastPositive_ = positive;
    toastTime_ = kToastSec;
}

void App::Feedback(bool on) {
    if (!sound_) return;
    std::thread([on] { Beep(on ? 880 : 520, 60); }).detach();
}

void App::TogglePatch(PatchId id) {
    game::Patch& p = trainer_.Get(id);
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    const char* name = i18n::PatchName(static_cast<int>(id));
    if (p.state == PatchState::Missing) { Notify(i18n::Format(i18n::S::NotInThisVersion, name), false); return; }
    if (!trainer_.Toggle(id)) { Notify(trainer_.LastError(), false); return; }
    bool on = p.state == PatchState::On;
    Notify(i18n::Format(on ? i18n::S::ToggledOn : i18n::S::ToggledOff, name), on);
    Feedback(on);
}

void App::Update(float dt) {
    trainer_.Tick(dt);
    if (crashDumps_ && trainer_.Attached()) {
        std::vector<crash::Range> ranges;
        for (const auto& [name, r] : trainer_.Caves()) ranges.push_back({name, r.first, r.second});
        crashWatch_.SetRanges(std::move(ranges));
    }
    crashWatch_.Sync(trainer_.Attached() ? trainer_.Pid() : 0, crashDumps_);
    if (toastTime_ > 0) toastTime_ -= dt;

    if (keys_.Capturing()) { keys_.Capture(); return; }

    bool pressed[hotkeys::kActionCount];
    keys_.Poll(pressed);
    auto is = [&](Action a) { return pressed[static_cast<int>(a)]; };

    const std::pair<Action, PatchId> toggles[] = {
        {Action::DoubleJump, PatchId::DoubleJump},
        {Action::AirDash, PatchId::AirDash},         {Action::PodCooldown, PatchId::PodCooldown},
        {Action::MenuAnywhere, PatchId::MenuAnywhere}, {Action::FastDrownWarp, PatchId::FastDrownWarp},
        {Action::PascalAI, PatchId::PascalAI},
        {Action::SaveAnywhere, PatchId::SaveAnywhere},   {Action::InfConsumables, PatchId::InfConsumables},
        {Action::InfBuffs, PatchId::InfBuffs},
        {Action::NoCollision, PatchId::NoCollision},     {Action::KeepSlowWalk, PatchId::KeepSlowWalk},
    };
    if (is(Action::Godmode)) ToggleGodmode();
    if (is(Action::OneHitKill)) ToggleKill();
    if (is(Action::KillWave)) DoKillWave();
    if (is(Action::KillAll)) DoKillAll();
    if (is(Action::AutoTrial)) ToggleAutoTrial();
    if (is(Action::DamageCycle)) {
        constexpr int n = static_cast<int>(std::size(game::Trainer::kDamageSteps));
        int cur = 0;
        for (int i = 0; i < n; ++i) if (game::Trainer::kDamageSteps[i] == trainer_.DamageMultiplier()) cur = i;
        SetDamage((cur + 1) % n);
    }
    for (auto [a, id] : toggles) if (is(a)) TogglePatch(id);

    for (int slot = 0; slot < 2; ++slot) {
        if (is(slot ? Action::Save2 : Action::Save1)) {
            if (trainer_.SavePos(slot)) { Notify(i18n::Format(i18n::S::PointSaved, slot + 1), true); Feedback(true); }
            else Notify(trainer_.Attached() ? trainer_.LastError() : i18n::T(i18n::S::GameNotRunning), false);
        }
        if (is(slot ? Action::Teleport2 : Action::Teleport1)) {
            if (!trainer_.Slot(slot).valid) Notify(i18n::Format(i18n::S::PointEmpty, slot + 1), false);
            else if (trainer_.Teleport(slot)) { Notify(i18n::Format(i18n::S::Teleported, slot + 1), true); Feedback(false); }
            else Notify(trainer_.LastError(), false);
        }
    }
}

void App::CopyReport() {
    std::string utf8 = trainer_.Report();
    int n = MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, nullptr, 0);
    if (n <= 0 || !OpenClipboard(hwnd_)) { Notify(i18n::T(i18n::S::CopyFailed), false); return; }
    EmptyClipboard();
    HGLOBAL mem = GlobalAlloc(GMEM_MOVEABLE, n * sizeof(wchar_t));
    if (mem) {
        MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, static_cast<wchar_t*>(GlobalLock(mem)), n);
        GlobalUnlock(mem);
        if (!SetClipboardData(CF_UNICODETEXT, mem)) GlobalFree(mem);
    }
    CloseClipboard();
    Notify(i18n::T(i18n::S::ReportCopied), true);
}

bool App::InTitleDrag(int x, int y) const {
    return y >= 0 && y < ui::S(kTitleH) && x < titleButtonsX_;
}

// ---------------------------------------------------------------------------------------------

void App::ApplyWindowTitle() {
    if (!hwnd_) return;
    const char* t = i18n::T(i18n::S::WindowTitle);
    wchar_t w[128];
    if (MultiByteToWideChar(CP_UTF8, 0, t, -1, w, 128) > 0) SetWindowTextW(hwnd_, w);
}

bool App::Draw(HWND hwnd) {
    if (hwnd_ != hwnd) {
        hwnd_ = hwnd;
        ApplyWindowTitle();
    }
    ImGuiViewport* vp = ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(vp->Pos);
    ImGui::SetNextWindowSize(vp->Size);
    ImGui::Begin("##root", nullptr,
                 ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoSavedSettings |
                     ImGuiWindowFlags_NoBringToFrontOnFocus | ImGuiWindowFlags_NoScrollWithMouse);

    DrawTitleBar(hwnd);
    ImGui::SetCursorPos(ImVec2(ui::S(kPad), ui::S(kTitleH)));
    ImGui::PushItemWidth(-1);
    ImGui::BeginGroup();
    DrawStatus();
    DrawUpdateBanner();
    ImGui::Dummy(ImVec2(0, ui::S(10)));
    ImGui::SetNextItemWidth(vp->Size.x - 2 * ui::S(kPad));
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(0, 0));
    ImGui::BeginChild("##seg", ImVec2(vp->Size.x - 2 * ui::S(kPad), ui::S(38)), 0, ImGuiWindowFlags_NoScrollbar);
    const char* pages[] = {i18n::T(i18n::S::PageCombat), i18n::T(i18n::S::PageMovement),
                           i18n::T(i18n::S::PageTeleports), i18n::T(i18n::S::PageWorld),
                           i18n::T(i18n::S::PageTrials), i18n::T(i18n::S::PageProgress),
                           i18n::T(i18n::S::PageSaves), i18n::T(i18n::S::PageKeys)};
    const int shownPage = page_;
    ui::Segmented("pages", pages, 8, &page_);
    if (page_ == 6 && shownPage != 6) RefreshSaves();
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::EndGroup();
    ImGui::PopItemWidth();

    // Scrollable page body between the tabs and the pinned footer
    float top = ImGui::GetCursorPosY() + ui::S(4);
    float bodyH = vp->Size.y - top - ui::S(kFooterH);
    ImGui::SetCursorPos(ImVec2(0, top));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(ui::S(kPad), ui::S(4)));
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(ui::S(8), 0));
    ImGui::BeginChild("##body", ImVec2(vp->Size.x, bodyH), ImGuiChildFlags_AlwaysUseWindowPadding);
    switch (page_) {
        case 0: DrawCombatPage(); break;
        case 1: DrawMovementPage(); break;
        case 2: DrawTeleportPage(); break;
        case 3: DrawWorldPage(); break;
        case 4: DrawTrialsPage(); break;
        case 5: DrawProgressPage(); break;
        case 6: DrawSavesPage(); break;
        default: DrawKeysPage(); break;
    }
    ImGui::Dummy(ImVec2(0, ui::S(12)));
    ImGui::EndChild();
    ImGui::PopStyleVar(2);

    DrawFooter();
    DrawRiskModal();
    DrawUpdateModal();
    ImGui::End();
    return !quit_;
}

void App::DrawTitleBar(HWND hwnd) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ui::Fonts& f = ui::GetFonts();
    ImVec2 o = ImGui::GetWindowPos();
    float w = ImGui::GetWindowWidth(), h = ui::S(kTitleH);

    // App mark: the icon's diamond ring, drawn as vectors so it stays sharp at any DPI.
    const float mark = ui::S(18), cx = o.x + ui::S(kPad) + mark * 0.5f, cy = o.y + h * 0.5f;
    const float ro = mark * 0.5f, ri = ro * 0.45f;
    dl->AddQuadFilled(ImVec2(cx, cy - ro), ImVec2(cx + ro, cy), ImVec2(cx, cy + ro), ImVec2(cx - ro, cy), ui::col::kAccent);
    dl->AddQuadFilled(ImVec2(cx, cy - ri), ImVec2(cx + ri, cy), ImVec2(cx, cy + ri), ImVec2(cx - ri, cy), ui::col::kCanvas);
    const float tx = o.x + ui::S(kPad) + mark + ui::S(10);

    ImVec2 ts = ui::Measure(f.semibold, 14, "NieR:Automata");
    float ty = o.y + (h - ts.y) * 0.5f;
    ui::Text(dl, f.semibold, 14, ImVec2(tx, ty), ui::col::kTextStrong, "NieR:Automata");
    ui::Text(dl, f.regular, 14, ImVec2(tx + ts.x + ui::S(6), ty), ui::col::kFaint, i18n::T(i18n::S::TitleSuffix));

    // Window buttons (Segoe Fluent Icons: ChromeMinimize E921, ChromeClose E8BB)
    const float bw = ui::S(46);
    titleButtonsX_ = w - 2 * bw;
    struct Btn { const char* id; const char* glyph; bool close; };
    const Btn btns[] = {{"##min", "\xEE\xA4\xA1", false}, {"##close", "\xEE\xA2\xBB", true}};
    for (int i = 0; i < 2; ++i) {
        ImVec2 p(o.x + titleButtonsX_ + i * bw, o.y);
        ImGui::SetCursorScreenPos(p);
        bool clicked = ImGui::InvisibleButton(btns[i].id, ImVec2(bw, h));
        bool hovered = ImGui::IsItemHovered();
        if (hovered) {
            dl->AddRectFilled(p, ImVec2(p.x + bw, p.y + h), btns[i].close ? ui::col::Rgb(0xC42B1C) : ui::col::kRaised);
        }
        ImVec2 gs = ui::Measure(f.icons, 10, btns[i].glyph);
        ui::Text(dl, f.icons, 10, ImVec2(p.x + (bw - gs.x) * 0.5f, p.y + (h - gs.y) * 0.5f),
                 hovered ? ui::col::kTextStrong : ui::col::kText, btns[i].glyph);
        if (clicked) {
            if (btns[i].close) PostMessageW(hwnd, WM_CLOSE, 0, 0);
            else ShowWindow(hwnd, SW_MINIMIZE);
        }
    }
}

void App::DrawUpdateBanner() {
    const auto st = updater_.GetState();
    if (st != update::State::Available && st != update::State::Downloading && !(st == update::State::Failed && installTried_))
        return;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ui::Fonts& f = ui::GetFonts();
    ImVec2 p = ImGui::GetCursorScreenPos();
    float w = ImGui::GetWindowWidth() - 2 * ui::S(kPad), h = ui::S(44);
    dl->AddRectFilled(p, ImVec2(p.x + w, p.y + h), ui::col::kSurface, ui::S(10));
    dl->AddRect(p, ImVec2(p.x + w, p.y + h), ui::col::kLine, ui::S(10), 0, ui::S(1));

    std::string text;
    ImU32 fg = ui::col::kTextStrong;
    if (st == update::State::Available) text = i18n::Format(i18n::S::UpdateAvailable, updater_.Latest().c_str());
    else if (st == update::State::Downloading) text = i18n::T(i18n::S::UpdateDownloading);
    else { text = i18n::Format(i18n::S::UpdateFailed, updater_.Error().c_str()); fg = ui::col::kWarn; }
    ImVec2 ts = ui::Measure(f.semibold, 13, text.c_str());
    ui::Text(dl, f.semibold, 13, ImVec2(p.x + ui::S(14), p.y + (h - ts.y) * 0.5f), fg, text.c_str());

    if (st == update::State::Available) {
        const char* label = i18n::T(i18n::S::UpdateButton);
        float bw = ui::Measure(f.semibold, 13, label).x + ui::S(28);
        ImGui::SetCursorScreenPos(ImVec2(p.x + w - ui::S(6) - bw, p.y + (h - ui::S(36)) * 0.5f));
        if (ui::Button("update", label, nullptr, bw, ui::ButtonKind::Primary)) {
            installTried_ = true;
            updater_.DownloadAsync();
        }
    }
    ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + h + ui::S(6)));
    ImGui::Dummy(ImVec2(w, 0));
}

void App::DrawStatus() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ui::Fonts& f = ui::GetFonts();
    ImVec2 p = ImGui::GetCursorScreenPos();
    float w = ImGui::GetWindowWidth() - 2 * ui::S(kPad), h = ui::S(26);
    ImGui::Dummy(ImVec2(w, h));

    char buf[128];
    ImU32 dot, fg = ui::col::kText;
    if (trainer_.Attached()) {
        int active = 0, missing = 0;
        for (int i = 0; i < game::kPatchCount; ++i) {
            auto st = trainer_.Get(static_cast<PatchId>(i)).state;
            active += st == PatchState::On;
            missing += st == PatchState::Missing;
        }
        dot = missing ? ui::col::kWarn : ui::col::kSuccess;
        if (trainer_.PlayerFound())
            std::snprintf(buf, sizeof(buf), i18n::T(i18n::S::StatusConnected), trainer_.Pid(), active);
        else
            std::snprintf(buf, sizeof(buf), "%s", i18n::T(i18n::S::StatusNoPlayer));
    } else if (!trainer_.LastError().empty()) {
        dot = ui::col::kDanger;
        fg = ui::col::kDanger;
        std::snprintf(buf, sizeof(buf), "%s", trainer_.LastError().c_str());
    } else {
        // Soft pulse while waiting: the only idle motion, and it means "still looking"
        float pulse = 0.55f + 0.45f * std::sin(static_cast<float>(ImGui::GetTime()) * 3.0f);
        ImVec4 c = ImGui::ColorConvertU32ToFloat4(ui::col::kWarn);
        c.w = pulse;
        dot = ImGui::ColorConvertFloat4ToU32(c);
        fg = ui::col::kFaint;
        std::snprintf(buf, sizeof(buf), "%s", i18n::T(i18n::S::StatusWaiting));
    }
    float r = ui::S(3.5f);
    dl->AddCircleFilled(ImVec2(p.x + ui::S(4) + r, p.y + h * 0.5f), r, dot, 16);
    ImVec2 ts = ui::Measure(f.regular, 13, buf);
    ui::Text(dl, f.regular, 13, ImVec2(p.x + ui::S(18), p.y + (h - ts.y) * 0.5f), fg, buf);

    if (toastTime_ > 0 && !toast_.empty()) {
        float a = std::fmin(1.0f, toastTime_ / 0.3f) * std::fmin(1.0f, (kToastSec - toastTime_) / 0.12f);
        ImVec4 c = ImGui::ColorConvertU32ToFloat4(toastPositive_ ? ui::col::kAccent : ui::col::kWarn);
        c.w = a;
        ImVec2 ms = ui::Measure(f.semibold, 12, toast_.c_str());
        float x = p.x + w - ms.x;
        if (x > p.x + ui::S(18) + ts.x + ui::S(12)) {
            ui::Text(dl, f.semibold, 12, ImVec2(x, p.y + (h - ms.y) * 0.5f + (1 - a) * ui::S(3)),
                     ImGui::ColorConvertFloat4ToU32(c), toast_.c_str());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Rows

void App::PatchRow(PatchId id, Action action, bool first) {
    game::Patch& p = trainer_.Get(id);
    const bool attached = trainer_.Attached();
    const bool missing = p.state == PatchState::Missing;
    const bool usable = attached && !missing;
    const bool on = p.state == PatchState::On;

    ImGui::PushID(static_cast<int>(id));
    if (!first) ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const float toggleX = r.pos.x + r.w - ui::S(kRowInset) - ui::S(ui::kToggleW);
    std::string label = keys_.Label(action);
    bool capturing = keys_.CapturingAction(action);
    float cw = ui::ChipWidth(label.c_str(), capturing);
    float chipX = (missing ? r.pos.x + r.w - ui::S(kRowInset) : toggleX - ui::S(12)) - cw;
    ImVec2 chipPos(chipX, r.pos.y + (r.h - ui::S(24)) * 0.5f);
    ui::ChipHit chip = ui::ChipItem("##key", label.c_str(), chipPos, capturing);

    bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h));
    bool hovered = ImGui::IsItemHovered() && usable;
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    RowHover(r, hovered || (chip.hovered && usable));
    ui::ChipPaint(label.c_str(), chipPos, capturing, chip.hovered);
    if (chip.clicked) {
        capturing ? keys_.CancelCapture() : keys_.BeginCapture(action);
        clicked = false;
    }

    if (missing) {
        RowText(r, chipX, i18n::PatchName(static_cast<int>(id)), ui::col::kFaint, i18n::T(i18n::S::NotFoundVersion), ui::col::kWarn);
    } else {
        RowText(r, chipX, i18n::PatchName(static_cast<int>(id)), usable ? ui::col::kTextStrong : ui::col::kText,
                i18n::PatchHint(static_cast<int>(id)), ui::col::kFaint);
        float t = ui::Animate(ImGui::GetID("toggle"), on ? 1.0f : 0.0f);
        ui::DrawToggle(ImGui::GetWindowDrawList(), ImVec2(toggleX, r.pos.y + (r.h - ui::S(ui::kToggleH)) * 0.5f), t,
                       usable);
    }
    if (clicked && usable) TogglePatch(id);
    RowEnd(r);
    ImGui::PopID();
}

void App::ToggleGodmode() {
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    bool on = !trainer_.Godmode();
    if (!trainer_.SetGodmode(on)) {
        Notify(trainer_.LastError().empty() ? i18n::T(i18n::S::NotFoundVersion) : trainer_.LastError(), false);
        if (!on) return;
    }
    Notify(on ? i18n::T(i18n::S::GodmodeOn) : i18n::T(i18n::S::GodmodeOff), on);
    Feedback(on);
}

void App::GodmodeRow() {
    ImGui::PushID("god");
    RowGeom r = RowBegin(kRowH);
    const bool attached = trainer_.Attached();
    const bool on = trainer_.Godmode();
    const float toggleX = r.pos.x + r.w - ui::S(kRowInset) - ui::S(ui::kToggleW);
    std::string label = keys_.Label(Action::Godmode);
    bool capturing = keys_.CapturingAction(Action::Godmode);
    float chipX = toggleX - ui::S(12) - ui::ChipWidth(label.c_str(), capturing);
    ImVec2 chipPos(chipX, r.pos.y + (r.h - ui::S(24)) * 0.5f);
    ui::ChipHit chip = ui::ChipItem("##key", label.c_str(), chipPos, capturing);

    bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h));
    bool hovered = ImGui::IsItemHovered() && attached;
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    RowHover(r, hovered || (chip.hovered && attached));
    ui::ChipPaint(label.c_str(), chipPos, capturing, chip.hovered);
    if (chip.clicked) {
        capturing ? keys_.CancelCapture() : keys_.BeginCapture(Action::Godmode);
        clicked = false;
    }
    int hp = 0, maxHp = 0;
    char hint[96];
    if (attached && trainer_.ReadHp(hp, maxHp)) std::snprintf(hint, sizeof(hint), i18n::T(i18n::S::GodmodeHintHp), hp, maxHp);
    else std::snprintf(hint, sizeof(hint), "%s", i18n::T(i18n::S::GodmodeHint));
    RowText(r, chipX, i18n::T(i18n::S::Godmode), attached ? ui::col::kTextStrong : ui::col::kText, hint, ui::col::kFaint);
    float t = ui::Animate(ImGui::GetID("toggle"), on ? 1.0f : 0.0f);
    ui::DrawToggle(ImGui::GetWindowDrawList(), ImVec2(toggleX, r.pos.y + (r.h - ui::S(ui::kToggleH)) * 0.5f), t,
                   attached);
    if (clicked && attached) ToggleGodmode();
    RowEnd(r);
    ImGui::PopID();
}

void App::ToggleKill() {
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    bool on = !trainer_.OneHitKill();
    if (!trainer_.SetOneHitKill(on)) { Notify(trainer_.LastError(), false); return; }
    Notify(on ? i18n::T(i18n::S::OneHitKillOn) : i18n::T(i18n::S::OneHitKillOff), on);
    Feedback(on);
}

void App::KillRow() {
    ImGui::PushID("kill");
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const bool attached = trainer_.Attached();
    const bool usable = attached && trainer_.DamageAvailable();
    const bool on = trainer_.OneHitKill();
    const float toggleX = r.pos.x + r.w - ui::S(kRowInset) - ui::S(ui::kToggleW);
    std::string label = keys_.Label(Action::OneHitKill);
    bool capturing = keys_.CapturingAction(Action::OneHitKill);
    float chipX = toggleX - ui::S(12) - ui::ChipWidth(label.c_str(), capturing);
    ImVec2 chipPos(chipX, r.pos.y + (r.h - ui::S(24)) * 0.5f);
    ui::ChipHit chip = ui::ChipItem("##key", label.c_str(), chipPos, capturing);

    bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h));
    bool hovered = ImGui::IsItemHovered() && usable;
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    RowHover(r, hovered || (chip.hovered && usable));
    ui::ChipPaint(label.c_str(), chipPos, capturing, chip.hovered);
    if (chip.clicked) {
        capturing ? keys_.CancelCapture() : keys_.BeginCapture(Action::OneHitKill);
        clicked = false;
    }
    if (attached && !trainer_.DamageAvailable()) {
        RowText(r, chipX, i18n::T(i18n::S::OneHitKill), ui::col::kFaint, i18n::T(i18n::S::NotFoundVersion), ui::col::kWarn);
    } else {
        RowText(r, chipX, i18n::T(i18n::S::OneHitKill), usable ? ui::col::kTextStrong : ui::col::kText,
                i18n::T(i18n::S::OneHitKillHint), ui::col::kFaint);
        float t = ui::Animate(ImGui::GetID("toggle"), on ? 1.0f : 0.0f);
        ui::DrawToggle(ImGui::GetWindowDrawList(), ImVec2(toggleX, r.pos.y + (r.h - ui::S(ui::kToggleH)) * 0.5f), t,
                       usable);
    }
    if (clicked && usable) ToggleKill();
    RowEnd(r);
    ImGui::PopID();
}

void App::DoKillWave() {
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    if (!trainer_.KillWave()) { Notify(trainer_.LastError(), false); return; }
    Notify(i18n::T(i18n::S::WaveKilled), true);
    Feedback(true);
}

void App::DoKillAll() {
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    if (!trainer_.KillAll()) { Notify(trainer_.LastError(), false); return; }
    Notify(i18n::T(i18n::S::AllKilled), true);
    Feedback(true);
}

// Kill everything around: action button, the key goes in the hint.
void App::KillAllRow() {
    const bool attached = trainer_.Attached(), usable = attached && trainer_.KillAllAvailable();
    ImGui::PushID("killall");
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const float bw = ui::S(kActionW);
    const float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
    ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(36)) * 0.5f));
    if (ui::Button("kill", i18n::T(i18n::S::KillButton), nullptr, bw, ui::ButtonKind::Secondary, usable)) DoKillAll();
    std::string hint = attached && !trainer_.KillAllAvailable()
                           ? std::string(i18n::T(i18n::S::NotFoundVersion))
                           : std::string(i18n::T(i18n::S::KillAllHint)) + "  ·  " + keys_.Label(Action::KillAll);
    RowText(r, bx, i18n::T(i18n::S::KillAll), usable ? ui::col::kTextStrong : ui::col::kText, hint.c_str(),
            attached && !trainer_.KillAllAvailable() ? ui::col::kWarn : ui::col::kFaint);
    RowEnd(r);
    ImGui::PopID();
}

void App::ToggleAutoTrial() {
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    bool on = !trainer_.AutoTrial();
    if (!trainer_.SetAutoTrial(on)) { Notify(trainer_.LastError(), false); return; }
    Notify(on ? i18n::T(i18n::S::AutoTrialOn) : i18n::T(i18n::S::AutoTrialOff), on);
    Feedback(on);
}

void App::TrialRows() {
    const bool attached = trainer_.Attached(), usable = attached && trainer_.TrialAvailable();
    const ui::Fonts& f = ui::GetFonts();
    {   // Kill the wave: action button + key in the hint
        ImGui::PushID("killwave");
        RowGeom r = RowBegin(kRowH);
        const float bw = ui::S(kActionW);
        const float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
        ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(36)) * 0.5f));
        if (ui::Button("kill", i18n::T(i18n::S::KillButton), nullptr, bw, ui::ButtonKind::Primary, usable)) DoKillWave();
        std::string hint = attached && !trainer_.TrialAvailable()
                               ? std::string(i18n::T(i18n::S::NotFoundVersion))
                               : std::string(i18n::T(i18n::S::KillWaveHint)) + "  ·  " + keys_.Label(Action::KillWave);
        RowText(r, bx, i18n::T(i18n::S::KillWave), usable ? ui::col::kTextStrong : ui::col::kText, hint.c_str(),
                attached && !trainer_.TrialAvailable() ? ui::col::kWarn : ui::col::kFaint);
        (void)f;
        RowEnd(r);
        ImGui::PopID();
    }
    {   // Auto-skip toggle with a rebindable chip
        ImGui::PushID("autotrial");
        ui::RowDivider();
        RowGeom r = RowBegin(kRowH);
        const bool on = trainer_.AutoTrial();
        const float toggleX = r.pos.x + r.w - ui::S(kRowInset) - ui::S(ui::kToggleW);
        std::string label = keys_.Label(Action::AutoTrial);
        bool capturing = keys_.CapturingAction(Action::AutoTrial);
        float chipX = toggleX - ui::S(12) - ui::ChipWidth(label.c_str(), capturing);
        ImVec2 chipPos(chipX, r.pos.y + (r.h - ui::S(24)) * 0.5f);
        ui::ChipHit chip = ui::ChipItem("##key", label.c_str(), chipPos, capturing);
        bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h));
        bool hovered = ImGui::IsItemHovered() && usable;
        if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
        RowHover(r, hovered || (chip.hovered && usable));
        ui::ChipPaint(label.c_str(), chipPos, capturing, chip.hovered);
        if (chip.clicked) {
            capturing ? keys_.CancelCapture() : keys_.BeginCapture(Action::AutoTrial);
            clicked = false;
        }
        RowText(r, chipX, i18n::T(i18n::S::AutoTrial), usable ? ui::col::kTextStrong : ui::col::kText,
                i18n::T(i18n::S::AutoTrialHint), ui::col::kFaint);
        float t = ui::Animate(ImGui::GetID("toggle"), on ? 1.0f : 0.0f);
        ui::DrawToggle(ImGui::GetWindowDrawList(), ImVec2(toggleX, r.pos.y + (r.h - ui::S(ui::kToggleH)) * 0.5f), t,
                       usable);
        if (clicked && usable) ToggleAutoTrial();
        RowEnd(r);
        ImGui::PopID();
    }
}

void App::SetDamage(int index) {
    const int m = game::Trainer::kDamageSteps[index];
    if (!trainer_.Attached()) { Notify(i18n::T(i18n::S::GameNotRunning), false); return; }
    if (!trainer_.SetDamageMultiplier(m)) { Notify(trainer_.LastError(), false); return; }
    Notify(m == 1 ? std::string(i18n::T(i18n::S::DamageNormal)) : i18n::Format(i18n::S::DamageX, m), m > 1);
    Feedback(m > 1);
}

void App::DamageRow() {
    ImGui::PushID("dmg");
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const bool attached = trainer_.Attached();
    const bool available = attached && trainer_.DamageAvailable();
    static const char* kLabels[] = {"×1", "×2", "×3", "×4", "×5", "×10"};
    constexpr int n = static_cast<int>(std::size(game::Trainer::kDamageSteps));
    int sel = 0;
    for (int i = 0; i < n; ++i) if (game::Trainer::kDamageSteps[i] == trainer_.DamageMultiplier()) sel = i;

    const float segW = ui::S(222), segH = ui::S(32);
    const float segX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - segW;
    if (attached && !trainer_.DamageAvailable()) {
        RowText(r, r.pos.x + r.w - ui::S(kRowInset), i18n::T(i18n::S::DamageMultiplier), ui::col::kFaint,
                i18n::T(i18n::S::NotFoundVersion), ui::col::kWarn);
    } else {
        int pick = sel;
        if (ui::SegmentedAt("##m", kLabels, n, &pick, ImVec2(segX, r.pos.y + (r.h - segH) * 0.5f), segW, segH, 12) &&
            available) {
            SetDamage(pick);
        }
        std::string hint = i18n::Format(i18n::S::DamageHint, keys_.Label(Action::DamageCycle).c_str());
        RowText(r, segX, i18n::T(i18n::S::Damage), available ? ui::col::kTextStrong : ui::col::kText, hint.c_str(), ui::col::kFaint);
    }
    RowEnd(r);
    ImGui::PopID();
}

void App::FundsRow() {
    ImGui::PushID("funds");
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const bool attached = trainer_.Attached();
    const ui::Fonts& f = ui::GetFonts();
    auto bw = [&](const char* label) { return ui::Measure(f.semibold, 13, label).x + ui::S(24); };
    const char* maxLabel = i18n::T(i18n::S::MoneyMax);
    const char* big = "+100 000";
    const char* small = "+10 000";
    float maxW = bw(maxLabel), bigW = bw(big), smallW = bw(small);
    float by = r.pos.y + (r.h - ui::S(36)) * 0.5f;
    float maxX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - maxW;
    float bigX = maxX - ui::S(8) - bigW;
    float smallX = bigX - ui::S(8) - smallW;

    int funds = 0;
    bool have = attached && trainer_.ReadFunds(funds);
    auto add = [&](int amount) {
        if (trainer_.AddFunds(amount)) {
            Notify(i18n::Format(i18n::S::MoneyAdded, Grouped(amount).c_str()), true);
            Feedback(true);
        }
        else Notify(trainer_.LastError(), false);
    };
    const bool canAdd = have && funds < kFundsCap;  // at the cap the buttons dim, like the level ones
    ImGui::SetCursorScreenPos(ImVec2(smallX, by));
    if (ui::Button("small", small, nullptr, smallW, ui::ButtonKind::Secondary, canAdd)) add(10000);
    ImGui::SetCursorScreenPos(ImVec2(bigX, by));
    if (ui::Button("big", big, nullptr, bigW, ui::ButtonKind::Secondary, canAdd)) add(100000);
    ImGui::SetCursorScreenPos(ImVec2(maxX, by));
    if (ui::Button("max", maxLabel, nullptr, maxW, ui::ButtonKind::Secondary, canAdd)) {
        if (trainer_.SetFundsMax()) { Notify(i18n::T(i18n::S::MoneyMaxed), true); Feedback(true); }
        else Notify(trainer_.LastError(), false);
    }

    char hint[64];
    if (have) std::snprintf(hint, sizeof(hint), "%s G", Grouped(funds).c_str());
    else std::snprintf(hint, sizeof(hint), "%s", i18n::T(i18n::S::LoadSave));
    RowText(r, smallX, i18n::T(i18n::S::Money), ui::col::kTextStrong, hint, have ? ui::col::kText : ui::col::kFainter,
            have ? f.mono : nullptr);
    RowEnd(r);
    ImGui::PopID();
}

void App::SlotRow(int slot, bool first) {
    ImGui::PushID(slot);
    if (!first) ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const game::SavedPos& s = trainer_.Slot(slot);
    const bool attached = trainer_.Attached();

    const std::string saveKey = keys_.Label(slot ? Action::Save2 : Action::Save1);
    const std::string tpKey = keys_.Label(slot ? Action::Teleport2 : Action::Teleport1);
    const ui::Fonts& f = ui::GetFonts();
    const float bw = ui::S(kActionW);
    const float by = r.pos.y + (r.h - ui::S(36)) * 0.5f;
    const float tpX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
    const float saveX = tpX - ui::S(8) - bw;

    ImGui::SetCursorScreenPos(ImVec2(saveX, by));
    if (ui::Button("save", i18n::T(i18n::S::SaveButton), nullptr, bw, ui::ButtonKind::Secondary, attached)) {
        if (trainer_.SavePos(slot)) Notify(i18n::Format(i18n::S::PointSaved, slot + 1), true);
        else Notify(trainer_.LastError(), false);
    }
    ImGui::SetCursorScreenPos(ImVec2(tpX, by));
    if (ui::Button("tp", i18n::T(i18n::S::GoButton), nullptr, bw, ui::ButtonKind::Primary, attached && s.valid)) {
        if (trainer_.Teleport(slot)) Notify(i18n::Format(i18n::S::Teleported, slot + 1), true);
        else Notify(trainer_.LastError(), false);
    }

    // The keys live in the hint line, so the buttons stay identical.
    char title[32], hint[128];
    std::snprintf(title, sizeof(title), i18n::T(i18n::S::PointN), slot + 1);
    if (s.valid)
        std::snprintf(hint, sizeof(hint), "%.1f  %.1f  %.1f  ·  %s / %s", s.pos.x, s.pos.y, s.pos.z, saveKey.c_str(),
                      tpKey.c_str());
    else
        std::snprintf(hint, sizeof(hint), "%s  ·  %s / %s", i18n::T(i18n::S::Empty), saveKey.c_str(), tpKey.c_str());
    RowText(r, saveX, title, ui::col::kTextStrong, hint, s.valid ? ui::col::kText : ui::col::kFaint,
            s.valid ? f.mono : nullptr);
    RowEnd(r);
    ImGui::PopID();
}

void App::KeyRow(const char* title, Action action, bool first) {
    ImGui::PushID(static_cast<int>(action));
    if (!first) ui::RowDivider();
    RowGeom r = RowBegin(kKeyRowH);
    std::string label = keys_.Label(action);
    bool capturing = keys_.CapturingAction(action);
    float cw = ui::ChipWidth(label.c_str(), capturing);
    float chipX = r.pos.x + r.w - ui::S(kRowInset) - cw;
    ImVec2 chipPos(chipX, r.pos.y + (r.h - ui::S(24)) * 0.5f);
    ui::ChipHit chip = ui::ChipItem("##key", label.c_str(), chipPos, capturing);

    bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h)) || chip.clicked;
    bool hovered = ImGui::IsItemHovered() || chip.hovered;
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    RowHover(r, hovered);
    ui::ChipPaint(label.c_str(), chipPos, capturing, chip.hovered);
    RowText(r, chipX, title, ui::col::kTextStrong, nullptr, 0);
    if (clicked) capturing ? keys_.CancelCapture() : keys_.BeginCapture(action);
    RowEnd(r);
    ImGui::PopID();
}

bool App::BoolRow(const char* id, const char* title, const char* hint, bool on, bool first) {
    ImGui::PushID(id);
    if (!first) ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    bool clicked = ImGui::InvisibleButton("##row", ImVec2(r.w, r.h));
    bool hovered = ImGui::IsItemHovered();
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    RowHover(r, hovered);
    float toggleX = r.pos.x + r.w - ui::S(kRowInset) - ui::S(ui::kToggleW);
    RowText(r, toggleX, title, ui::col::kTextStrong, hint, ui::col::kFaint);
    float t = ui::Animate(ImGui::GetID("toggle"), on ? 1.0f : 0.0f);
    ui::DrawToggle(ImGui::GetWindowDrawList(), ImVec2(toggleX, r.pos.y + (r.h - ui::S(ui::kToggleH)) * 0.5f), t, true);
    RowEnd(r);
    ImGui::PopID();
    return clicked;
}

// ---------------------------------------------------------------------------------------------
// Pages

void App::DrawCombatPage() {
    ui::Caption(i18n::T(i18n::S::CapCombat));
    ui::BeginGroup();
    GodmodeRow();
    KillRow();
    DamageRow();
    KillAllRow();
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapAbilities));
    ui::BeginGroup();
    PatchRow(PatchId::PodCooldown, Action::PodCooldown, true);
    ui::EndGroup();
}

void App::DrawTrialsPage() {
    ui::Caption(i18n::T(i18n::S::CapTrials));
    ui::BeginGroup();
    TrialRows();
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapArenaWarps));
    ui::BeginGroup();
    bool first = true;
    for (const auto& w : warps::kArenas) { WarpRow(w, first); first = false; }
    ui::EndGroup();
}

void App::DrawMovementPage() {
    ui::Caption(i18n::T(i18n::S::CapMovement));
    ui::BeginGroup();
    PatchRow(PatchId::NoCollision, Action::NoCollision, true);
    PatchRow(PatchId::DoubleJump, Action::DoubleJump, false);
    PatchRow(PatchId::AirDash, Action::AirDash, false);
    ui::EndGroup();
}

void App::WarpRow(const warps::Warp& w, bool first) {
    const bool ru = i18n::GetLang() == i18n::Lang::Ru;
    const char* name = ru ? w.ru : w.en;
    const char* hint = ru ? w.hintRu : w.hintEn;
    const game::Vec3& pos = w.pos;
    ImGui::PushID(&w);
    if (!first) ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const char* go = i18n::T(i18n::S::GoButton);
    const float bw = ui::S(kActionW);
    float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
    ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(36)) * 0.5f));
    if (ui::Button("go", go, nullptr, bw, ui::ButtonKind::Secondary, trainer_.Attached() && trainer_.PlayerFound())) {
        if (trainer_.TeleportTo(pos)) { Notify(i18n::Format(i18n::S::TeleportedTo, name), true); Feedback(false); }
        else Notify(trainer_.LastError(), false);
    }
    RowText(r, bx, name, ui::col::kTextStrong, hint, ui::col::kFaint);
    RowEnd(r);
    ImGui::PopID();
}

void App::DrawTeleportPage() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ui::Fonts& f = ui::GetFonts();

    ui::Caption(i18n::T(i18n::S::CapNow));
    ui::BeginGroup();
    RowGeom r = RowBegin(74);
    game::Vec3 pos{};
    bool have = trainer_.Attached() && trainer_.ReadPos(pos);
    const char* names[] = {"X", i18n::T(i18n::S::AxisY), "Z"};
    const float vals[] = {pos.x, pos.y, pos.z};
    float colW = (r.w - 2 * ui::S(kRowInset)) / 3;
    for (int i = 0; i < 3; ++i) {
        float x = r.pos.x + ui::S(kRowInset) + i * colW;
        ui::Text(dl, f.semibold, 12, ImVec2(x, r.pos.y + ui::S(12)), ui::col::kFaint, names[i]);
        char v[32];
        if (have) std::snprintf(v, sizeof(v), "%.2f", vals[i]);
        else std::snprintf(v, sizeof(v), "—");
        ui::Text(dl, f.mono, 18, ImVec2(x, r.pos.y + ui::S(34)), have ? ui::col::kTextStrong : ui::col::kFainter, v);
    }
    RowEnd(r);
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapCustomPoints));
    ui::BeginGroup();
    SlotRow(0, true);
    SlotRow(1, false);
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapWarps));
    {
        ImVec2 p = ImGui::GetCursorScreenPos();
        float w = ImGui::GetContentRegionAvail().x, h = ui::S(34);
        const char* routes[] = {i18n::T(i18n::S::WarpsLocations), i18n::T(i18n::S::WarpsRedDots),
                                i18n::T(i18n::S::WarpsAEnding)};
        ui::SegmentedAt("##route", routes, 3, &route_, p, w, h, 12);
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + h + ui::S(8)));
        ImGui::Dummy(ImVec2(w, 0));
    }
    ui::BeginGroup();
    bool first = true;
    if (route_ == 0) {
        for (const auto& w : warps::kLocations) { WarpRow(w, first); first = false; }
    } else if (route_ == 1) {
        for (const auto& w : warps::kRedDots) { WarpRow(w, first); first = false; }
    } else {
        for (const auto& w : warps::kAEnding) { WarpRow(w, first); first = false; }
    }
    ui::EndGroup();

    ImGui::Dummy(ImVec2(0, ui::S(10)));
    ImVec2 p = ImGui::GetCursorScreenPos();
    ImGui::PushFont(f.regular, 15);
    ImGui::PushStyleColor(ImGuiCol_Text, ImGui::ColorConvertU32ToFloat4(ui::col::kFaint));
    ImGui::SetCursorScreenPos(ImVec2(p.x + ui::S(4), p.y));
    ImGui::PushTextWrapPos(ImGui::GetCursorPosX() + ImGui::GetContentRegionAvail().x - ui::S(4));
    ImGui::TextUnformatted(i18n::T(i18n::S::TeleportNote));
    if (route_ != 0) {  // speedrun points only: each belongs to its own area
        ImGui::Dummy(ImVec2(0, ui::S(4)));
        ImGui::SetCursorScreenPos(ImVec2(p.x + ui::S(4), ImGui::GetCursorScreenPos().y));  // same indent as above
        ImGui::TextUnformatted(i18n::T(i18n::S::WarpNote));
    }
    ImGui::PopTextWrapPos();
    ImGui::PopStyleColor();
    ImGui::PopFont();
}

void App::DrawWorldPage() {
    ui::Caption(i18n::T(i18n::S::CapItems));
    ui::BeginGroup();
    PatchRow(PatchId::InfConsumables, Action::InfConsumables, true);
    PatchRow(PatchId::InfBuffs, Action::InfBuffs, false);
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapWorld));
    ui::BeginGroup();
    PatchRow(PatchId::SaveAnywhere, Action::SaveAnywhere, true);
    PatchRow(PatchId::MenuAnywhere, Action::MenuAnywhere, false);
    PatchRow(PatchId::FastDrownWarp, Action::FastDrownWarp, false);
    PatchRow(PatchId::PascalAI, Action::PascalAI, false);
    PatchRow(PatchId::KeepSlowWalk, Action::KeepSlowWalk, false);
    ui::EndGroup();
}

// Materials and consumables the "Give" buttons hand out (item ids from the save format).
namespace {
constexpr int kMaterialIds[] = {
    510, 515, 516, 517, 518, 520, 521, 525, 526, 530, 531, 535, 536, 540, 545, 546, 550, 551, 555, 560,
    570, 571, 572, 573, 580, 581, 582, 590, 600, 601, 602, 603, 610, 621, 622, 623, 624, 625, 626, 627,
    628, 629, 630, 631, 632, 633, 634, 635, 636, 637, 638, 639, 640, 641, 642, 643, 644, 645, 646, 680,
    686, 687, 688, 690};
constexpr int kConsumableIds[] = {0, 1, 2, 3, 50, 60, 70, 75, 80, 90, 100, 102, 110, 112, 120, 122,
                                  130, 132, 140, 142, 150, 152, 160, 162};
constexpr int kStack = 99;

// Story and key items: giving one out of order can break quests and scripts, so it needs a confirmation.
// Names in the interface language: Russian from the fan translation where it has one, else English.
bool Ru() { return i18n::GetLang() == i18n::Lang::Ru; }
const char* ItemName(int id) {
    const char* ru = Ru() ? names_ru::Find(names_ru::kItems, id) : nullptr;
    return ru ? ru : items::Find(items::kItems, id);
}
const char* WeaponName(int id) {
    const char* ru = Ru() ? names_ru::Find(names_ru::kWeapons, id) : nullptr;
    return ru ? ru : items::Find(items::kWeapons, id);
}
const char* ChipName(const chips::Type& t) {
    const char* ru = Ru() ? names_ru::Find(names_ru::kChips, t.baseId) : nullptr;
    return ru ? ru : t.name;
}
const char* PodName(int k) {
    const char* ru = Ru() ? names_ru::Find(names_ru::kPods, chips::kPods[k].id) : nullptr;
    return ru ? ru : chips::kPods[k].name;
}

bool RiskyItem(int id) { return (id >= 690 && id <= 693) || (id >= 700 && id <= 852) || id == 875; }
constexpr int kOsChipType = 0x2a;
}  // namespace

bool App::ActionRow(const char* id, const char* title, const char* hint, const char* button, bool enabled) {
    ImGui::PushID(id);
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const float bw = ui::S(kActionW);
    const float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
    ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(36)) * 0.5f));
    const bool clicked = ui::Button("go", button, nullptr, bw, ui::ButtonKind::Secondary, enabled);
    RowText(r, bx, title, enabled ? ui::col::kTextStrong : ui::col::kText, hint, ui::col::kFaint);
    RowEnd(r);
    ImGui::PopID();
    return clicked;
}

void App::LevelRow() {
    ImGui::PushID("level");
    RowGeom r = RowBegin(kRowH);
    const ui::Fonts& f = ui::GetFonts();
    int level = 0, exp = 0;
    const bool have = trainer_.Attached() && trainer_.ReadLevel(level, exp);
    const int top = have ? trainer_.MaxLevel() : 0;
    const char* upLabel = i18n::T(i18n::S::LevelUp);
    const char* maxLabel = i18n::T(i18n::S::LevelMax);
    auto bw = [&](const char* label) { return ui::Measure(f.semibold, 13, label).x + ui::S(28); };
    const float maxW = bw(maxLabel), upW = bw(upLabel);
    const float by = r.pos.y + (r.h - ui::S(36)) * 0.5f;
    const float maxX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - maxW;
    const float upX = maxX - ui::S(8) - upW;
    auto set = [&](int target) {
        if (trainer_.SetLevel(target)) {
            Notify(i18n::Format(i18n::S::LevelSet, std::min(target, top)), true);
            Feedback(true);
        } else {
            Notify(trainer_.LastError(), false);
        }
    };
    const bool canRaise = have && level < top;
    ImGui::SetCursorScreenPos(ImVec2(upX, by));
    if (ui::Button("up", upLabel, nullptr, upW, ui::ButtonKind::Secondary, canRaise)) set(level + 1);
    ImGui::SetCursorScreenPos(ImVec2(maxX, by));
    if (ui::Button("max", maxLabel, nullptr, maxW, ui::ButtonKind::Secondary, canRaise)) set(top);
    std::string hint = have ? i18n::Format(i18n::S::LevelHint, level, Grouped(exp).c_str()) : std::string(i18n::T(i18n::S::LoadSave));
    RowText(r, upX, i18n::T(i18n::S::Level), ui::col::kTextStrong, hint.c_str(), have ? ui::col::kText : ui::col::kFainter,
            have ? f.mono : nullptr);
    RowEnd(r);
    ImGui::PopID();
}

void App::DrawProgressPage() {
    const bool ready = trainer_.Attached() && trainer_.PlayerFound();
    ui::Caption(i18n::T(i18n::S::PageCharacter));
    ui::BeginGroup();
    LevelRow();
    FundsRow();
    ui::EndGroup();

    if (ready && live_.Refresh()) {
        InventoryEditor(live_);
    } else {
        ui::Caption(i18n::T(i18n::S::CapInventory));
        ui::BeginGroup();
        RowGeom r = RowBegin(kKeyRowH);
        RowText(r, r.pos.x + r.w, i18n::T(i18n::S::ErrProgress), ui::col::kText, nullptr, 0);
        RowEnd(r);
        ui::EndGroup();
    }
}

void App::CheckNowRow() {
    const auto st = updater_.GetState();
    const bool busy = st == update::State::Checking || st == update::State::Downloading;
    std::string hint = i18n::T(i18n::S::CheckNowHint);
    if (manualCheck_) {
        if (st == update::State::Checking) hint = i18n::T(i18n::S::CheckChecking);
        else if (st == update::State::UpToDate) hint = i18n::T(i18n::S::CheckUpToDate);
        else if (st == update::State::Failed) hint = i18n::Format(i18n::S::CheckFailed, updater_.Error().c_str());
        else if (st == update::State::Available) hint = i18n::Format(i18n::S::CheckAvailable, updater_.Latest().c_str());
    }
    if (ActionRow("checknow", i18n::T(i18n::S::CheckNow), hint.c_str(), i18n::T(i18n::S::CheckButton), !busy)) {
        manualCheck_ = true;
        updater_.CheckAsync();
    }
}

void App::RefreshSaves() {
    saveSlots_ = saves::CurrentSlots();
    backups_ = saves::ListBackups();
    savesRefreshAt_ = ImGui::GetTime() + 2.0;
}

void App::DrawSavesPage() {
    if (edit_.Loaded()) { DrawSlotEditor(); return; }
    if (ImGui::GetTime() > savesRefreshAt_) RefreshSaves();
    auto slotText = [](const saves::Slot& s) {
        if (!s.exists) return std::string(i18n::T(i18n::S::SlotEmpty));
        const std::string time = i18n::Format(i18n::S::Playtime, static_cast<int>(s.playSeconds / 3600),
                                              static_cast<int>(s.playSeconds / 60 % 60));
        return i18n::Format(i18n::S::SlotLine, s.name.empty() ? "—" : s.name.c_str(), time.c_str(), Grouped(s.money).c_str(),
                            s.savedAt.c_str());
    };

    // back + actions
    {
        const ui::Fonts& f = ui::GetFonts();
        auto bw = [&](const char* label) { return ui::Measure(f.semibold, 13, label).x + ui::S(28); };
        const char* make = i18n::T(i18n::S::MakeBackup);
        const char* folder = i18n::T(i18n::S::OpenFolder);
        ImVec2 p = ImGui::GetCursorScreenPos();
        const float w = ImGui::GetContentRegionAvail().x;
        const float makeW = bw(make), folderW = bw(folder);
        ImGui::SetCursorScreenPos(ImVec2(p.x + w - makeW, p.y + ui::S(6)));
        if (ui::Button("make", make, nullptr, makeW, ui::ButtonKind::Primary, true)) {
            std::string err;
            if (saves::MakeBackup(saves::Kind::Manual, err)) { Notify(i18n::T(i18n::S::BackupDone), true); Feedback(true); }
            else Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
            RefreshSaves();
        }
        ImGui::SetCursorScreenPos(ImVec2(p.x + w - makeW - ui::S(8) - folderW, p.y + ui::S(6)));
        if (ui::Button("folder", folder, nullptr, folderW, ui::ButtonKind::Secondary, true))
            ShellExecuteW(nullptr, L"open", saves::SaveDir().c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + ui::S(48)));
        ImGui::Dummy(ImVec2(w, 0));
    }

    ui::Caption(i18n::T(i18n::S::SavesNow));
    ui::BeginGroup();
    bool first = true;
    for (const auto& s : saveSlots_) {
        if (!first) ui::RowDivider();
        first = false;
        ImGui::PushID(s.index);
        RowGeom r = RowBegin(kRowH);
        const std::string title = i18n::Format(i18n::S::SlotN, s.index + 1);
        const std::string text = slotText(s);
        float right = r.pos.x + r.w;
        if (s.exists) {
            const float bw = ui::S(kActionW);
            right = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bw;
            ImGui::SetCursorScreenPos(ImVec2(right, r.pos.y + (r.h - ui::S(36)) * 0.5f));
            if (ui::Button("edit", i18n::T(i18n::S::EditButton), nullptr, bw, ui::ButtonKind::Secondary, true)) {
                std::string err;
                if (edit_.Load(s.index, err)) {
                    std::snprintf(nameBuf_, sizeof(nameBuf_), "%s", edit_.Name().c_str());
                } else {
                    Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
                }
            }
        }
        RowText(r, right, title.c_str(), s.exists ? ui::col::kTextStrong : ui::col::kText, text.c_str(), ui::col::kFaint);
        RowEnd(r);
        ImGui::PopID();
    }
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapBackups));
    ui::BeginGroup();
    if (backups_.empty()) {
        RowGeom r = RowBegin(kKeyRowH);
        RowText(r, r.pos.x + r.w, i18n::T(i18n::S::NoBackups), ui::col::kText, nullptr, 0);
        RowEnd(r);
    }
    first = true;
    const double now = ImGui::GetTime();
    for (const auto& b : backups_) {
        ImGui::PushID(b.dir.filename().string().c_str());
        if (!first) ui::RowDivider();
        first = false;
        RowGeom r = RowBegin(kRowH);
        const ui::Fonts& f = ui::GetFonts();
        const std::string key = b.dir.filename().string();
        const bool confirm = pendingDelete_ == key && now < pendingDeleteUntil_;
        const char* del = confirm ? i18n::T(i18n::S::SureButton) : i18n::T(i18n::S::DeleteButton);
        const char* res = i18n::T(i18n::S::RestoreButton);
        const float delW = ui::Measure(f.semibold, 13, i18n::T(i18n::S::DeleteButton)).x + ui::S(28);
        const float resW = ui::Measure(f.semibold, 13, res).x + ui::S(28);
        const float by = r.pos.y + (r.h - ui::S(36)) * 0.5f;
        const float delX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - delW;
        const float resX = delX - ui::S(8) - resW;
        ImGui::SetCursorScreenPos(ImVec2(resX, by));
        if (ui::Button("restore", res, nullptr, resW, ui::ButtonKind::Secondary, true)) {
            std::string err;
            if (saves::Restore(b, err)) { Notify(i18n::T(i18n::S::RestoreDone), true); Feedback(true); }
            else Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
            RefreshSaves();
            ImGui::PopID();
            break;  // the list changed
        }
        ImGui::SetCursorScreenPos(ImVec2(delX, by));
        if (ui::Button("delete", del, nullptr, delW, confirm ? ui::ButtonKind::Danger : ui::ButtonKind::Secondary, true)) {
            if (!confirm) {
                pendingDelete_ = key;
                pendingDeleteUntil_ = now + 3.0;
            } else {
                std::string err;
                if (saves::Remove(b, err)) Notify(i18n::T(i18n::S::DeleteDone), true);
                else Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
                pendingDelete_.clear();
                RefreshSaves();
                ImGui::PopID();
                break;
            }
        }
        std::string title = b.when;
        if (b.kind == saves::Kind::Auto) title += std::string(" · ") + i18n::T(i18n::S::BackupKindAuto);
        if (b.kind == saves::Kind::BeforeRestore) title += std::string(" · ") + i18n::T(i18n::S::BackupKindBefore);
        if (b.kind == saves::Kind::BeforeEdit) title += std::string(" · ") + i18n::T(i18n::S::BackupKindEdit);
        std::string hint;
        for (const auto& s : b.slots) {
            if (!s.exists) continue;
            if (!hint.empty()) hint += "  ·  ";
            hint += i18n::Format(i18n::S::SlotN, s.index + 1) + " " +
                    i18n::Format(i18n::S::Playtime, static_cast<int>(s.playSeconds / 3600),
                                 static_cast<int>(s.playSeconds / 60 % 60));
        }
        RowText(r, resX, title.c_str(), ui::col::kTextStrong, hint.c_str(), ui::col::kFaint);
        RowEnd(r);
        ImGui::PopID();
    }
    ui::EndGroup();

    ImGui::Dummy(ImVec2(0, ui::S(10)));
    ImVec2 p = ImGui::GetCursorScreenPos();
    ImGui::PushFont(ui::GetFonts().regular, 13);
    ImGui::PushStyleColor(ImGuiCol_Text, ImGui::ColorConvertU32ToFloat4(ui::col::kFaint));
    ImGui::SetCursorScreenPos(ImVec2(p.x + ui::S(4), p.y));
    ImGui::PushTextWrapPos(ImGui::GetCursorPosX() + ImGui::GetContentRegionAvail().x - ui::S(4));
    ImGui::TextUnformatted(i18n::T(i18n::S::SavesNote));
    ImGui::PopTextWrapPos();
    ImGui::PopStyleColor();
    ImGui::PopFont();
}

// Pick lists (items, chips): roomy rows and padding like the rest of the window; the global style keeps
// ItemSpacing.y and WindowPadding at 0, which leaves ImGui's own popup cramped.
static bool BeginPickList(const char* id, const char* preview) {
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(ui::S(10), ui::S(6)));
    ImGui::PushStyleVar(ImGuiStyleVar_PopupRounding, ui::S(8));
    ImGui::PushStyleVar(ImGuiStyleVar_PopupBorderSize, ui::S(1));
    ImGui::PushStyleVar(ImGuiStyleVar_SelectableTextAlign, ImVec2(0.0f, 0.5f));
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(ui::S(8), ui::S(2)));
    if (ImGui::BeginCombo(id, preview, ImGuiComboFlags_HeightLarge)) return true;
    ImGui::PopStyleVar(5);
    return false;
}

static bool PickItem(const char* label, bool selected) {
    return ImGui::Selectable(label, selected, 0, ImVec2(0, ui::S(30)));
}

static void EndPickList() {
    ImGui::EndCombo();
    ImGui::PopStyleVar(5);
}

// Items and weapons of either the save slot file or the running game (same layout, see inventory.h).
void App::InventoryEditor(inv::View& v) {
    const ui::Fonts& f = ui::GetFonts();
    auto bw = [&](const char* label) { return ui::Measure(f.semibold, 13, label).x + ui::S(28); };
    const float fieldH = ui::S(30);
    auto fieldAt = [&](const RowGeom& r, float w) {
        const float x = r.pos.x + r.w - ui::S(kRowInset) - w;
        ImGui::SetCursorScreenPos(ImVec2(x, r.pos.y + (r.h - fieldH) * 0.5f));
        ImGui::SetNextItemWidth(w);
        return x;
    };
    ImGui::PushStyleVar(ImGuiStyleVar_FramePadding, ImVec2(ui::S(10), ui::S(9)));
    ImGui::PushFont(f.regular, 15);
    // inventory
    ui::Caption(i18n::T(i18n::S::CapInventory));
    {
        const char* mats = i18n::T(i18n::S::AllMaterials);
        const char* cons = i18n::T(i18n::S::AllConsumables);
        ImVec2 p = ImGui::GetCursorScreenPos();
        bool full = false;
        if (ui::Button("mats", mats, nullptr, bw(mats), ui::ButtonKind::Secondary, true))
            for (int id : kMaterialIds) full |= !v.GiveItem(id, kStack);
        ImGui::SetCursorScreenPos(ImVec2(p.x + bw(mats) + ui::S(8), p.y));
        if (ui::Button("cons", cons, nullptr, bw(cons), ui::ButtonKind::Secondary, true))
            for (int id : kConsumableIds) full |= !v.GiveItem(id, kStack);
        if (full) Notify(i18n::T(i18n::S::EditorFull), false);
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + ui::S(44)));
        // add one item
        const float addW = bw(i18n::T(i18n::S::AddItem));
        const float comboW = ImGui::GetContentRegionAvail().x - addW - ui::S(8);
        ImGui::SetNextItemWidth(comboW);
        if (BeginPickList("##additem", ItemName(items::kItems[addItem_].id))) {
            for (int i = 0; i < static_cast<int>(std::size(items::kItems)); ++i)
                if (PickItem(ItemName(items::kItems[i].id), i == addItem_)) addItem_ = i;
            EndPickList();
        }
        ImGui::SameLine(0, ui::S(8));
        if (ui::Button("add", i18n::T(i18n::S::AddItem), nullptr, addW, ui::ButtonKind::Secondary, true)) {
            const items::Entry it = items::kItems[addItem_];
            auto give = [this, &v, id = it.id] {
                if (!v.GiveItem(id, kStack)) Notify(i18n::T(i18n::S::EditorFull), false);
            };
            if (RiskyItem(it.id)) AskRisky(i18n::Format(i18n::S::RiskItem, ItemName(it.id)), give);
            else give();
        }
        ImGui::Dummy(ImVec2(0, ui::S(8)));
    }
    ui::BeginGroup();
    bool first = true;
    for (int i = 0; i < inv::View::kItemSlots; ++i) {
        if (!v.ItemHeld(i)) continue;
        ImGui::PushID(i);
        if (!first) ui::RowDivider();
        first = false;
        RowGeom r = RowBegin(42);
        const char* name = ItemName(v.ItemId(i));
        char fallback[32];
        if (!name) { std::snprintf(fallback, sizeof(fallback), "#%d", v.ItemId(i)); name = fallback; }
        int count = v.ItemCount(i);
        fieldAt(r, ui::S(110));
        if (ImGui::InputInt("##count", &count, 1, 10)) v.SetItemCount(i, std::clamp(count, 0, 99));
        RowText(r, r.pos.x + r.w - ui::S(130), name, ui::col::kText, nullptr, 0);
        RowEnd(r);
        ImGui::PopID();
    }
    ui::EndGroup();

    // weapons
    ui::Caption(i18n::T(i18n::S::Weapons));
    {
        const char* all = i18n::T(i18n::S::AllWeaponsMax);
        if (ui::Button("allw", all, nullptr, bw(all), ui::ButtonKind::Secondary, true))
            for (int i = 0; i < inv::View::kWeaponSlots; ++i)
                if (v.WeaponId(i) >= 1000 && v.WeaponId(i) <= 1999) v.SetWeaponLevel(i, 4);
        ImGui::Dummy(ImVec2(0, ui::S(8)));
    }
    ui::BeginGroup();
    first = true;
    for (int i = 0; i < inv::View::kWeaponSlots; ++i) {
        const int id = v.WeaponId(i);
        if (id < 1000 || id > 1999) continue;
        ImGui::PushID(1000 + i);
        if (!first) ui::RowDivider();
        first = false;
        RowGeom r = RowBegin(42);
        const char* name = WeaponName(id);
        char fallback[32];
        if (!name) { std::snprintf(fallback, sizeof(fallback), "#%d", id); name = fallback; }
        // Level 1..4 as a segmented picker: every level is visible, one click sets it.
        static const char* kLevels[] = {"1", "2", "3", "4"};
        int pick = std::clamp(v.WeaponLevel(i), 1, 4) - 1;
        const float segW = ui::S(160), segH = ui::S(30);
        const float segX = r.pos.x + r.w - ui::S(kRowInset) - segW;
        if (ui::SegmentedAt("##wl", kLevels, 4, &pick, ImVec2(segX, r.pos.y + (r.h - segH) * 0.5f), segW, segH, 12))
            v.SetWeaponLevel(i, pick + 1);
        const std::string label = std::string(name) + "  ·  " + i18n::Format(i18n::S::WeaponLevelN, pick + 1);
        RowText(r, segX - ui::S(8), label.c_str(), ui::col::kText, nullptr, 0);
        RowEnd(r);
        ImGui::PopID();
    }
    if (first) {
        RowGeom r = RowBegin(kKeyRowH);
        RowText(r, r.pos.x + r.w, i18n::T(i18n::S::EditorNoWeapons), ui::col::kText, nullptr, 0);
        RowEnd(r);
    }
    ui::EndGroup();


    // pod programs
    ui::Caption(i18n::T(i18n::S::CapPods));
    {
        const char* all = i18n::T(i18n::S::GiveAllPods);
        if (ui::Button("allpods", all, nullptr, bw(all), ui::ButtonKind::Secondary, true)) {
            int n = 0;
            for (int k = 0; k < static_cast<int>(std::size(chips::kPods)); ++k)
                if (!v.HasPod(k)) { v.GivePod(k); ++n; }
            Notify(i18n::Format(i18n::S::PodsGiven, n), true);
            Feedback(true);
        }
        ImGui::Dummy(ImVec2(0, ui::S(8)));
    }
    ui::BeginGroup();
    for (int k = 0; k < static_cast<int>(std::size(chips::kPods)); ++k) {
        ImGui::PushID(3000 + k);
        if (k) ui::RowDivider();
        RowGeom r = RowBegin(42);
        const bool have = v.HasPod(k);
        const float bwid = ui::S(kActionW);
        const float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bwid;
        if (have) {
            RowText(r, bx, PodName(k), ui::col::kText, nullptr, 0);
            const char* t = i18n::T(i18n::S::PodHave);
            const ImVec2 ts = ui::Measure(f.regular, 13, t);
            ui::Text(ImGui::GetWindowDrawList(), f.regular, 13,
                     ImVec2(r.pos.x + r.w - ui::S(kRowInset) - ts.x, r.pos.y + (r.h - ts.y) * 0.5f), ui::col::kFaint, t);
        } else {
            ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(32)) * 0.5f));
            if (ui::Button("give", i18n::T(i18n::S::GiveButton), nullptr, bwid, ui::ButtonKind::Secondary, true)) v.GivePod(k);
            RowText(r, bx, PodName(k), ui::col::kTextStrong, nullptr, 0);
        }
        RowEnd(r);
        ImGui::PopID();
    }
    ui::EndGroup();

    // plug-in chips
    ui::Caption(i18n::T(i18n::S::CapChips));
    {
        auto giveable = [](const chips::Type& t) { return t.type != kOsChipType; };  // bulk never adds a second OS chip
        const char* all = i18n::T(i18n::S::GiveAllChips);
        ImVec2 p = ImGui::GetCursorScreenPos();
        if (ui::Button("allchips", all, nullptr, bw(all), ui::ButtonKind::Secondary, true)) {
            int n = 0;
            bool full = false;
            for (const auto& t : chips::kTypes) {
                if (!giveable(t) || v.HasChip(t, inv::kChipMaxLevel)) continue;
                if (!v.GiveChip(t, inv::kChipMaxLevel)) { full = true; break; }
                ++n;
            }
            Notify(full ? std::string(i18n::T(i18n::S::ChipsFull)) : i18n::Format(i18n::S::ChipsGiven, n), !full);
            if (!full) Feedback(true);
        }
        const std::string used = i18n::Format(i18n::S::ChipsUsed, v.ChipsUsed());
        const ImVec2 us = ui::Measure(f.regular, 13, used.c_str());
        ui::Text(ImGui::GetWindowDrawList(), f.regular, 13,
                 ImVec2(p.x + bw(all) + ui::S(12), p.y + (ui::S(36) - us.y) * 0.5f), ui::col::kFaint, used.c_str());
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + ui::S(44)));
        const float addW = bw(i18n::T(i18n::S::AddChip));
        ImGui::SetNextItemWidth(ImGui::GetContentRegionAvail().x - addW - ui::S(8));
        if (BeginPickList("##addchip", ChipName(chips::kTypes[addChip_]))) {
            for (int i = 0; i < static_cast<int>(std::size(chips::kTypes)); ++i)
                if (PickItem(ChipName(chips::kTypes[i]), i == addChip_)) addChip_ = i;
            EndPickList();
        }
        ImGui::SameLine(0, ui::S(8));
        if (ui::Button("addchip", i18n::T(i18n::S::AddChip), nullptr, addW, ui::ButtonKind::Secondary, true)) {
            auto give = [this, &v, t = chips::kTypes[addChip_]] {
                if (v.GiveChip(t, inv::kChipMaxLevel)) Feedback(true);
                else Notify(i18n::T(i18n::S::ChipsFull), false);
            };
            if (!giveable(chips::kTypes[addChip_])) AskRisky(i18n::T(i18n::S::RiskChipOs), give);
            else give();
        }
        ImGui::Dummy(ImVec2(0, ui::S(8)));
    }

    // cosmetics: these are inventory items, the Accessories menu shows what is held
    ui::Caption(i18n::T(i18n::S::CapCosmetics));
    ui::BeginGroup();
    {
        RowGeom r = RowBegin(kRowH);
        const float bwid = ui::S(kActionW);
        const float bx = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - bwid;
        ImGui::SetCursorScreenPos(ImVec2(bx, r.pos.y + (r.h - ui::S(36)) * 0.5f));
        if (ui::Button("cosm", i18n::T(i18n::S::GiveAll), nullptr, bwid, ui::ButtonKind::Secondary, true)) {
            bool full = false;
            for (const auto& it : items::kItems) {
                const bool cosmetic = (it.id >= 870 && it.id <= 898 && it.id != 875) || (it.id >= 950 && it.id <= 961) ||
                                      (it.id >= 980 && it.id <= 999);
                if (cosmetic) full |= !v.GiveItem(it.id, 1);
            }
            if (full) Notify(i18n::T(i18n::S::EditorFull), false);
            else Feedback(true);
        }
        RowText(r, bx, i18n::T(i18n::S::CapCosmetics), ui::col::kTextStrong, i18n::T(i18n::S::CosmeticsHint), ui::col::kFaint);
        RowEnd(r);
    }
    ui::EndGroup();
    ImGui::PopFont();
    ImGui::PopStyleVar();
}

void App::DrawSlotEditor() {
    const ui::Fonts& f = ui::GetFonts();
    auto bw = [&](const char* label) { return ui::Measure(f.semibold, 13, label).x + ui::S(28); };
    const float fieldH = ui::S(30);
    auto fieldAt = [&](const RowGeom& r, float w) {
        const float x = r.pos.x + r.w - ui::S(kRowInset) - w;
        ImGui::SetCursorScreenPos(ImVec2(x, r.pos.y + (r.h - fieldH) * 0.5f));
        ImGui::SetNextItemWidth(w);
        return x;
    };
    ImGui::PushStyleVar(ImGuiStyleVar_FramePadding, ImVec2(ui::S(10), ui::S(9)));
    ImGui::PushFont(f.regular, 15);

    // back / write
    {
        const char* back = i18n::T(i18n::S::EditorBack);
        const std::string write = i18n::Format(i18n::S::EditorWrite, edit_.Index() + 1);
        ImVec2 p = ImGui::GetCursorScreenPos();
        const float w = ImGui::GetContentRegionAvail().x;
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + ui::S(6)));
        bool close = ui::Button("back", back, nullptr, bw(back), ui::ButtonKind::Secondary, true);
        const float writeW = bw(write.c_str());
        ImGui::SetCursorScreenPos(ImVec2(p.x + w - writeW, p.y + ui::S(6)));
        if (ui::Button("write", write.c_str(), nullptr, writeW, ui::ButtonKind::Primary, true)) {
            edit_.SetName(nameBuf_);
            std::string err;
            if (edit_.Save(err)) {
                Notify(i18n::Format(i18n::S::EditorSaved, edit_.Index() + 1), true);
                Feedback(true);
                close = true;
            } else {
                Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
            }
        }
        ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + ui::S(48)));
        ImGui::Dummy(ImVec2(w, 0));
        if (close) {
            edit_ = saves::SlotFile{};
            RefreshSaves();
            ImGui::PopFont();
            ImGui::PopStyleVar();
            return;
        }
    }

    ui::Caption(i18n::Format(i18n::S::SlotN, edit_.Index() + 1).c_str());
    ui::BeginGroup();
    {
        RowGeom r = RowBegin(kRowH);
        fieldAt(r, ui::S(200));
        ImGui::InputText("##name", nameBuf_, sizeof(nameBuf_));
        RowText(r, r.pos.x + r.w - ui::S(220), i18n::T(i18n::S::EditorName), ui::col::kTextStrong, nullptr, 0);
        RowEnd(r);
    }
    {
        ui::RowDivider();
        RowGeom r = RowBegin(kRowH);
        int money = edit_.Money();
        fieldAt(r, ui::S(160));
        if (ImGui::InputInt("##money", &money, 0, 0)) edit_.SetMoney(std::clamp(money, 0, 9999999));
        RowText(r, r.pos.x + r.w - ui::S(180), i18n::T(i18n::S::Money), ui::col::kTextStrong, nullptr, 0);
        RowEnd(r);
    }
    {
        ui::RowDivider();
        RowGeom r = RowBegin(kRowH);
        int level = edit_.Level();
        fieldAt(r, ui::S(120));
        if (ImGui::InputInt("##level", &level, 1, 10)) edit_.SetLevel(level);
        const std::string hint = i18n::Format(i18n::S::EditorExp, edit_.Exp());
        RowText(r, r.pos.x + r.w - ui::S(140), i18n::T(i18n::S::Level), ui::col::kTextStrong, hint.c_str(), ui::col::kFaint);
        RowEnd(r);
    }
    ui::EndGroup();

    InventoryEditor(edit_);

    ImGui::Dummy(ImVec2(0, ui::S(10)));
    ImVec2 p = ImGui::GetCursorScreenPos();
    ImGui::PushStyleColor(ImGuiCol_Text, ImGui::ColorConvertU32ToFloat4(ui::col::kFaint));
    ImGui::SetCursorScreenPos(ImVec2(p.x + ui::S(4), p.y));
    ImGui::PushTextWrapPos(ImGui::GetCursorPosX() + ImGui::GetContentRegionAvail().x - ui::S(4));
    ImGui::TextUnformatted(i18n::T(i18n::S::EditorNote));
    ImGui::PopTextWrapPos();
    ImGui::PopStyleColor();
    ImGui::PopFont();
    ImGui::PopStyleVar();
}

void App::AskRisky(std::string text, std::function<void()> action) {
    riskText_ = std::move(text);
    riskAction_ = std::move(action);
    riskBackedUp_ = false;
}

namespace {
// Word-wrapped text with every line centred in `width` (current font).
void CenteredWrapped(const std::string& text, float width) {
    const float x0 = ImGui::GetCursorPosX();
    std::string line, word;
    auto flush = [&] {
        const float lw = ImGui::CalcTextSize(line.c_str()).x;
        ImGui::SetCursorPosX(x0 + std::fmax(0.0f, (width - lw) * 0.5f));
        ImGui::TextUnformatted(line.c_str());
        line.clear();
    };
    for (size_t i = 0; i <= text.size(); ++i) {
        const char c = i < text.size() ? text[i] : ' ';
        if (c != ' ' && c != '\n') { word.push_back(c); continue; }
        if (!word.empty()) {
            const std::string tryLine = line.empty() ? word : line + " " + word;
            if (!line.empty() && ImGui::CalcTextSize(tryLine.c_str()).x > width) flush(), line = word;
            else line = tryLine;
            word.clear();
        }
        if (c == '\n' && !line.empty()) flush();
    }
    if (!line.empty()) flush();
}
}  // namespace

// Full-window warning: dims the whole trainer and waits for an explicit choice.
void App::DrawRiskModal() {
    if (!riskAction_) return;
    const ImGuiViewport* vp = ImGui::GetMainViewport();
    if (!ImGui::IsPopupOpen("##risk")) ImGui::OpenPopup("##risk");
    const float w = vp->Size.x - 2 * ui::S(kPad);
    const float pad = ui::S(22), inner = w - 2 * pad;
    ImGui::SetNextWindowPos(ImVec2(vp->Pos.x + vp->Size.x * 0.5f, vp->Pos.y + vp->Size.y * 0.5f), ImGuiCond_Always,
                            ImVec2(0.5f, 0.5f));
    ImGui::SetNextWindowSize(ImVec2(w, 0));
    ImGui::PushStyleColor(ImGuiCol_PopupBg, ImGui::ColorConvertU32ToFloat4(ui::col::kSurface));
    ImGui::PushStyleColor(ImGuiCol_Border, ImGui::ColorConvertU32ToFloat4(ui::col::kDanger));
    ImGui::PushStyleColor(ImGuiCol_ModalWindowDimBg, ImVec4(0, 0, 0, 0.78f));  // the whole trainer window, under the warning
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(pad, ui::S(20)));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, ui::S(1));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, ui::S(12));
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(ui::S(10), ui::S(4)));
    if (ImGui::BeginPopupModal("##risk", nullptr,
                               ImGuiWindowFlags_NoTitleBar | ImGuiWindowFlags_NoResize | ImGuiWindowFlags_NoMove |
                                   ImGuiWindowFlags_AlwaysAutoResize)) {
        const ui::Fonts& f = ui::GetFonts();
        ImGui::PushFont(f.semibold, 22);
        ImGui::PushStyleColor(ImGuiCol_Text, ImGui::ColorConvertU32ToFloat4(ui::col::kDanger));
        CenteredWrapped(i18n::T(i18n::S::RiskTitle), inner);
        ImGui::PopStyleColor();
        ImGui::PopFont();
        ImGui::Dummy(ImVec2(0, ui::S(8)));
        ImGui::PushFont(f.regular, 16);
        CenteredWrapped(riskText_, inner);
        ImGui::PopFont();
        ImGui::Dummy(ImVec2(0, ui::S(16)));

        // back up right here
        const char* backup = riskBackedUp_ ? i18n::T(i18n::S::RiskBackedUp) : i18n::T(i18n::S::RiskBackup);
        if (ui::Button("backup", backup, nullptr, inner, ui::ButtonKind::Primary, !riskBackedUp_)) {
            std::string err;
            if (saves::MakeBackup(saves::Kind::Manual, err)) {
                riskBackedUp_ = true;
                Feedback(true);
            } else {
                Notify(i18n::Format(i18n::S::SaveError, err.c_str()), false);
            }
        }
        ImGui::Dummy(ImVec2(0, ui::S(6)));
        const float half = (inner - ui::S(10)) * 0.5f;
        bool close = false;
        if (ui::Button("cancel", i18n::T(i18n::S::RiskCancel), nullptr, half, ui::ButtonKind::Secondary, true)) close = true;
        ImGui::SameLine(0, ui::S(10));
        if (ui::Button("confirm", i18n::T(i18n::S::RiskConfirm), nullptr, half, ui::ButtonKind::Danger, true)) {
            riskAction_();
            close = true;
        }
        if (close || ImGui::IsKeyPressed(ImGuiKey_Escape)) {
            riskAction_ = nullptr;
            ImGui::CloseCurrentPopup();
        }
        ImGui::EndPopup();
    }
    ImGui::PopStyleVar(4);
    ImGui::PopStyleColor(3);
}

// Full-window notice when a new build is found (once per start; the banner stays).
void App::DrawUpdateModal() {
    if (updateModalShown_ || riskAction_ || updater_.GetState() != update::State::Available) return;
    const ImGuiViewport* vp = ImGui::GetMainViewport();
    if (!ImGui::IsPopupOpen("##update")) ImGui::OpenPopup("##update");
    const float w = vp->Size.x - 2 * ui::S(kPad);
    const float pad = ui::S(22), inner = w - 2 * pad;
    ImGui::SetNextWindowPos(ImVec2(vp->Pos.x + vp->Size.x * 0.5f, vp->Pos.y + vp->Size.y * 0.5f), ImGuiCond_Always,
                            ImVec2(0.5f, 0.5f));
    ImGui::SetNextWindowSize(ImVec2(w, 0));
    ImGui::PushStyleColor(ImGuiCol_PopupBg, ImGui::ColorConvertU32ToFloat4(ui::col::kSurface));
    ImGui::PushStyleColor(ImGuiCol_Border, ImGui::ColorConvertU32ToFloat4(ui::col::kAccent));
    ImGui::PushStyleColor(ImGuiCol_ModalWindowDimBg, ImVec4(0, 0, 0, 0.78f));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(pad, ui::S(20)));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, ui::S(1));
    ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, ui::S(12));
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(ui::S(10), ui::S(4)));
    if (ImGui::BeginPopupModal("##update", nullptr,
                               ImGuiWindowFlags_NoTitleBar | ImGuiWindowFlags_NoResize | ImGuiWindowFlags_NoMove |
                                   ImGuiWindowFlags_AlwaysAutoResize)) {
        const ui::Fonts& f = ui::GetFonts();
        ImGui::PushFont(f.semibold, 22);
        ImGui::PushStyleColor(ImGuiCol_Text, ImGui::ColorConvertU32ToFloat4(ui::col::kAccent));
        CenteredWrapped(i18n::T(i18n::S::UpdateTitle), inner);
        ImGui::PopStyleColor();
        ImGui::PopFont();
        ImGui::Dummy(ImVec2(0, ui::S(8)));
        ImGui::PushFont(f.regular, 17);
        CenteredWrapped(i18n::T(i18n::S::UpdateModalText), inner);
        ImGui::PopFont();
        ImGui::Dummy(ImVec2(0, ui::S(16)));
        const float half = (inner - ui::S(10)) * 0.5f;
        bool close = false;
        if (ui::Button("later", i18n::T(i18n::S::UpdateLater), nullptr, half, ui::ButtonKind::Secondary, true)) close = true;
        ImGui::SameLine(0, ui::S(10));
        if (ui::Button("now", i18n::T(i18n::S::UpdateNow), nullptr, half, ui::ButtonKind::Primary, true)) {
            installTried_ = true;
            updater_.DownloadAsync();
            close = true;
        }
        if (close || ImGui::IsKeyPressed(ImGuiKey_Escape)) {
            updateModalShown_ = true;
            ImGui::CloseCurrentPopup();
        }
        ImGui::EndPopup();
    }
    ImGui::PopStyleVar(4);
    ImGui::PopStyleColor(3);
}

void App::LanguageRow() {
    ImGui::PushID("lang");
    ui::RowDivider();
    RowGeom r = RowBegin(kRowH);
    const float segW = ui::S(170), segH = ui::S(32);
    const float segX = r.pos.x + r.w - ui::S(kRowInset) + ui::S(4) - segW;
    static const char* kLangs[] = {"English", "Русский"};
    int sel = i18n::GetLang() == i18n::Lang::Ru ? 1 : 0;
    if (ui::SegmentedAt("##l", kLangs, 2, &sel, ImVec2(segX, r.pos.y + (r.h - segH) * 0.5f), segW, segH, 12)) {
        i18n::SetLang(sel ? i18n::Lang::Ru : i18n::Lang::En);
        SaveSettings();
        ApplyWindowTitle();
    }
    RowText(r, segX, i18n::T(i18n::S::Language), ui::col::kTextStrong, i18n::T(i18n::S::LanguageHint), ui::col::kFaint);
    RowEnd(r);
    ImGui::PopID();
}

void App::DrawKeysPage() {
    ui::Caption(i18n::T(i18n::S::CapKeys));
    ui::BeginGroup();
    using i18n::S;
    auto pn = [](PatchId id) { return i18n::PatchName(static_cast<int>(id)); };
    const std::pair<const char*, Action> rows[] = {
        {i18n::T(S::Godmode), Action::Godmode},          {i18n::T(S::OneHitKill), Action::OneHitKill},
        {i18n::T(S::ActDamageCycle), Action::DamageCycle},
        {i18n::T(S::KillAll), Action::KillAll},
        {i18n::T(S::KillWave), Action::KillWave},       {i18n::T(S::AutoTrial), Action::AutoTrial},
        {pn(PatchId::NoCollision), Action::NoCollision}, {pn(PatchId::DoubleJump), Action::DoubleJump},
        {pn(PatchId::AirDash), Action::AirDash},         {pn(PatchId::PodCooldown), Action::PodCooldown},
        {i18n::T(S::ActSave1), Action::Save1},           {i18n::T(S::ActTeleport1), Action::Teleport1},
        {i18n::T(S::ActSave2), Action::Save2},           {i18n::T(S::ActTeleport2), Action::Teleport2},
        {pn(PatchId::InfConsumables), Action::InfConsumables}, {pn(PatchId::InfBuffs), Action::InfBuffs},
        {pn(PatchId::SaveAnywhere), Action::SaveAnywhere},
        {pn(PatchId::MenuAnywhere), Action::MenuAnywhere}, {pn(PatchId::FastDrownWarp), Action::FastDrownWarp},
        {pn(PatchId::PascalAI), Action::PascalAI},       {pn(PatchId::KeepSlowWalk), Action::KeepSlowWalk},
    };
    bool first = true;
    for (auto [title, action] : rows) { KeyRow(title, action, first); first = false; }
    ui::EndGroup();

    ui::Caption(i18n::T(i18n::S::CapOther));
    ui::BeginGroup();
    if (BoolRow("sound", i18n::T(i18n::S::Sound), i18n::T(i18n::S::SoundHint), sound_, true)) {
        sound_ = !sound_;
        SaveSettings();
    }
    LanguageRow();
    {
        std::string hint = i18n::Format(i18n::S::CheckUpdatesHint, NIER_TRAINER_VERSION);
        if (BoolRow("updates", i18n::T(i18n::S::CheckUpdates), hint.c_str(), checkUpdates_, false)) {
            checkUpdates_ = !checkUpdates_;
            SaveSettings();
            if (checkUpdates_) updater_.CheckAsync();
        }
    }
    CheckNowRow();
    ui::EndGroup();


    ui::Caption(i18n::T(i18n::S::CapTrouble));
    ui::BeginGroup();
    {
        std::string hint = crashWatch_.Active() ? i18n::Format(i18n::S::CrashDumpsActive, crashWatch_.Dumps())
                                                : std::string(i18n::T(i18n::S::CrashDumpsHint));
        if (BoolRow("crashdumps", i18n::T(i18n::S::CrashDumps), hint.c_str(), crashDumps_, true)) {
            crashDumps_ = !crashDumps_;
            SaveSettings();
            logx::Write("crash dumps %s", crashDumps_ ? "on" : "off");
        }
    }
    ui::EndGroup();
    ImGui::Dummy(ImVec2(0, ui::S(8)));
    ImGui::SetCursorPosX(ImGui::GetCursorPosX());
    if (ui::Button("report", i18n::T(i18n::S::CopyReport), nullptr, ImGui::GetContentRegionAvail().x,
                   ui::ButtonKind::Secondary, trainer_.Attached())) {
        CopyReport();
    }
}

void App::DrawFooter() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 o = ImGui::GetWindowPos();
    float w = ImGui::GetWindowWidth(), h = ImGui::GetWindowHeight();
    float y0 = o.y + h - ui::S(kFooterH);
    dl->AddLine(ImVec2(o.x, y0), ImVec2(o.x + w, y0), ui::col::kLine, ui::S(1));

    float pad = ui::S(kPad), gap = ui::S(8);
    float bw = (w - 2 * pad - gap) * 0.5f;
    float by = y0 + (ui::S(kFooterH) - ui::S(36)) * 0.5f;
    bool attached = trainer_.Attached();

    ImGui::SetCursorScreenPos(ImVec2(o.x + pad, by));
    if (ui::Button("off", i18n::T(i18n::S::TurnOffAll), nullptr, bw, ui::ButtonKind::Secondary, attached)) {
        trainer_.RestoreAll();
        Notify(i18n::T(i18n::S::AllOff), false);
        Feedback(false);
    }
    ImGui::SetCursorScreenPos(ImVec2(o.x + pad + bw + gap, by));
    if (ui::Button("unload", i18n::T(i18n::S::Unload), nullptr, bw, ui::ButtonKind::Danger)) {
        trainer_.RestoreAll();
        quit_ = true;
    }
}
