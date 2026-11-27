#include "ui.h"

#include "i18n.h"

#include <windows.h>

#include <cfloat>
#include <cstdio>
#include <algorithm>
#include <cmath>
#include <vector>

#include "imgui_internal.h"

namespace ui {
namespace {

float g_scale = 1.0f;
constexpr float kTextScale = 1.25f;  // all UI text a step larger than the base metrics
Fonts g_fonts;

struct GroupState {
    ImVec2 start;
    float width;
    bool open = false;
};
GroupState g_group;

constexpr float kGroupRadius = 10;
constexpr float kChipH = 24;
constexpr float kButtonH = 36;

ImU32 Lerp(ImU32 a, ImU32 b, float t) {
    ImVec4 fa = ImGui::ColorConvertU32ToFloat4(a), fb = ImGui::ColorConvertU32ToFloat4(b);
    return ImGui::ColorConvertFloat4ToU32(ImLerp(fa, fb, t));
}

ImU32 Alpha(ImU32 c, float mul) {
    ImVec4 f = ImGui::ColorConvertU32ToFloat4(c);
    f.w *= mul;
    return ImGui::ColorConvertFloat4ToU32(f);
}

ImFont* LoadFirst(ImGuiIO& io, const char* const* paths, int n, float size) {
    for (int i = 0; i < n; ++i) {
        if (GetFileAttributesA(paths[i]) == INVALID_FILE_ATTRIBUTES) continue;
        if (ImFont* f = io.Fonts->AddFontFromFileTTF(paths[i], size)) return f;
    }
    return nullptr;
}

}  // namespace

float S(float px) { return std::round(px * g_scale); }
void SetScale(float scale) { g_scale = scale; }
float Scale() { return g_scale; }
Fonts& GetFonts() { return g_fonts; }

void LoadFonts(float /*scale*/) {
    ImGuiIO& io = ImGui::GetIO();
    io.Fonts->Clear();
    const char* regular[] = {"C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\arial.ttf"};
    const char* semibold[] = {"C:\\Windows\\Fonts\\seguisb.ttf", "C:\\Windows\\Fonts\\segoeuib.ttf",
                              "C:\\Windows\\Fonts\\segoeui.ttf"};
    const char* mono[] = {"C:\\Windows\\Fonts\\CascadiaMono.ttf", "C:\\Windows\\Fonts\\consola.ttf"};
    const char* icons[] = {"C:\\Windows\\Fonts\\SegoeIcons.ttf", "C:\\Windows\\Fonts\\segmdl2.ttf"};
    // ImGui 1.92 rasterizes glyphs on demand, so Cyrillic needs no glyph ranges.
    g_fonts.regular = LoadFirst(io, regular, 2, 14);
    if (!g_fonts.regular) g_fonts.regular = io.Fonts->AddFontDefault();
    g_fonts.semibold = LoadFirst(io, semibold, 3, 14);
    g_fonts.mono = LoadFirst(io, mono, 2, 14);
    g_fonts.icons = LoadFirst(io, icons, 2, 14);
    if (!g_fonts.semibold) g_fonts.semibold = g_fonts.regular;
    if (!g_fonts.mono) g_fonts.mono = g_fonts.regular;
    if (!g_fonts.icons) g_fonts.icons = g_fonts.regular;
    io.FontDefault = g_fonts.regular;
}

void ApplyStyle(float scale) {
    ImGuiStyle& s = ImGui::GetStyle();
    s = ImGuiStyle();
    s.WindowPadding = ImVec2(0, 0);
    s.WindowBorderSize = 0;
    s.WindowRounding = 0;
    s.FramePadding = ImVec2(8, 6);
    s.FrameRounding = 6;
    s.GrabRounding = 6;
    s.GrabMinSize = 14;
    s.ItemSpacing = ImVec2(8, 0);
    s.ScrollbarSize = 8;
    s.ScrollbarRounding = 4;
    s.ScaleAllSizes(scale);
    s.FontScaleDpi = scale;
    s.FontSizeBase = 16;
    s.FontScaleMain = 1.1f;  // ImGui's own widgets (inputs, lists, popups) a step larger too

    ImVec4* c = s.Colors;
    auto f4 = [](ImU32 u) { return ImGui::ColorConvertU32ToFloat4(u); };
    c[ImGuiCol_WindowBg] = f4(col::kCanvas);
    c[ImGuiCol_ChildBg] = f4(col::kCanvas);
    c[ImGuiCol_Text] = f4(col::kText);
    c[ImGuiCol_TextDisabled] = f4(col::kFainter);
    c[ImGuiCol_FrameBg] = f4(col::kFill);
    c[ImGuiCol_FrameBgHovered] = f4(col::kFillHover);
    c[ImGuiCol_FrameBgActive] = f4(col::kFillHover);
    c[ImGuiCol_SliderGrab] = f4(col::kAccent);
    c[ImGuiCol_SliderGrabActive] = f4(col::kAccentHover);
    c[ImGuiCol_ScrollbarBg] = ImVec4(0, 0, 0, 0);
    c[ImGuiCol_ScrollbarGrab] = f4(col::kFill);
    c[ImGuiCol_ScrollbarGrabHovered] = f4(col::kFillHover);
    c[ImGuiCol_ScrollbarGrabActive] = f4(col::kFillHover);
    c[ImGuiCol_NavCursor] = f4(col::kAccent);
    c[ImGuiCol_TextSelectedBg] = f4(col::Rgb(0xD9CFAE, 60));
    c[ImGuiCol_Button] = f4(col::kRaised);
    c[ImGuiCol_ButtonHovered] = f4(col::kFillHover);
    c[ImGuiCol_ButtonActive] = f4(col::kFill);
    c[ImGuiCol_Header] = f4(col::kFill);
    c[ImGuiCol_HeaderHovered] = f4(col::kFillHover);
    c[ImGuiCol_HeaderActive] = f4(col::kFillHover);
    c[ImGuiCol_PopupBg] = f4(col::kSurface);
    c[ImGuiCol_Border] = f4(col::kLine);
    c[ImGuiCol_CheckMark] = f4(col::kAccent);
}

float Animate(ImGuiID id, float target, float speed) {
    ImGuiStorage* st = ImGui::GetStateStorage();
    float* v = st->GetFloatRef(id, target);
    float k = 1.0f - std::exp(-ImGui::GetIO().DeltaTime * speed);
    *v += (target - *v) * k;
    if (std::fabs(target - *v) < 0.001f) *v = target;
    return *v;
}

ImVec2 Measure(ImFont* f, float size, const char* text) {
    return f->CalcTextSizeA(std::round(size * kTextScale * g_scale), FLT_MAX, 0.0f, text);
}

void Text(ImDrawList* dl, ImFont* f, float size, ImVec2 pos, ImU32 color, const char* text) {
    dl->AddText(f, std::round(size * kTextScale * g_scale), ImVec2(std::round(pos.x), std::round(pos.y)), color, text);
}

void DrawToggle(ImDrawList* dl, ImVec2 p, float t, bool enabled) {
    const float w = S(kToggleW), h = S(kToggleH), pad = S(2), r = h * 0.5f;
    ImU32 track = Lerp(col::kFill, col::kAccent, t);
    ImU32 knob = Lerp(col::Rgb(0xB9B9C0), col::kAccentInk, t);
    if (!enabled) { track = Alpha(track, 0.4f); knob = Alpha(knob, 0.4f); }
    dl->AddRectFilled(p, ImVec2(p.x + w, p.y + h), track, r);
    float kr = r - pad;
    float cx = p.x + pad + kr + t * (w - 2 * pad - 2 * kr);
    dl->AddCircleFilled(ImVec2(cx, p.y + r), kr, knob, 24);
}

float ChipWidth(const char* label, bool capturing) {
    const char* text = capturing ? i18n::T(i18n::S::PressKey) : label;
    return Measure(GetFonts().semibold, 12, text).x + S(16);
}

ChipHit ChipItem(const char* id, const char* label, ImVec2 pos, bool capturing, bool enabled) {
    ImVec2 size(ChipWidth(label, capturing), S(kChipH));
    ImVec2 back = ImGui::GetCursorScreenPos();
    ImGui::SetCursorScreenPos(pos);
    ChipHit hit;
    hit.clicked = ImGui::InvisibleButton(id, size) && enabled;
    hit.hovered = ImGui::IsItemHovered() && enabled;
    ImGui::SetCursorScreenPos(back);
    if (hit.hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
    return hit;
}

void ChipPaint(const char* label, ImVec2 pos, bool capturing, bool hovered, bool enabled) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const char* text = capturing ? i18n::T(i18n::S::PressKey) : label;
    ImVec2 size(ChipWidth(label, capturing), S(kChipH));
    ImVec2 end(pos.x + size.x, pos.y + size.y);
    ImU32 bg = capturing ? col::Rgb(0xD9CFAE, 28) : (hovered ? col::kFillHover : col::kFill);
    dl->AddRectFilled(pos, end, bg, S(6));
    if (capturing) dl->AddRect(pos, end, col::kAccent, S(6), 0, S(1));
    ImU32 fg = capturing ? col::kAccent : (hovered ? col::kTextStrong : col::kText);
    if (!enabled) fg = col::kFainter;
    ImVec2 ts = Measure(GetFonts().semibold, 12, text);
    Text(dl, GetFonts().semibold, 12, ImVec2(pos.x + (size.x - ts.x) * 0.5f, pos.y + (size.y - ts.y) * 0.5f), fg,
         text);
}

bool Chip(const char* id, const char* label, ImVec2 pos, bool capturing, bool enabled) {
    ChipHit hit = ChipItem(id, label, pos, capturing, enabled);
    ChipPaint(label, pos, capturing, hit.hovered, enabled);
    return hit.clicked;
}

bool Button(const char* id, const char* label, const char* key, float width, ButtonKind kind, bool enabled) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 p = ImGui::GetCursorScreenPos();
    ImVec2 size(width, S(kButtonH));
    ImGui::PushID(id);
    bool clicked = ImGui::InvisibleButton("##b", size) && enabled;
    bool hovered = ImGui::IsItemHovered() && enabled;
    bool held = ImGui::IsItemActive() && enabled;
    ImGui::PopID();
    if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);

    ImU32 bg, fg, keyFg;
    switch (kind) {
        case ButtonKind::Primary:
            bg = hovered ? col::kAccentHover : col::kAccent;
            fg = col::kAccentInk;
            keyFg = Alpha(col::kAccentInk, 0.55f);
            break;
        case ButtonKind::Danger:
            bg = hovered ? col::kDangerSoftHover : col::kDangerSoft;
            fg = col::kDanger;
            keyFg = Alpha(col::kDanger, 0.6f);
            break;
        default:
            bg = hovered ? col::kFillHover : col::kFill;
            fg = col::kTextStrong;
            keyFg = col::kFaint;
            break;
    }
    if (!enabled) { bg = Alpha(col::kFill, 0.55f); fg = col::kFainter; keyFg = col::kFainter; }  // one disabled look
    float press = Animate(ImGui::GetID(id), held ? 1.0f : 0.0f, 30.0f);
    float inset = press * S(1);
    dl->AddRectFilled(ImVec2(p.x + inset, p.y + inset), ImVec2(p.x + size.x - inset, p.y + size.y - inset), bg,
                      S(8));

    ImFont* f = GetFonts().semibold;
    ImVec2 ls = Measure(f, 13, label);
    float gap = key ? S(8) : 0;
    ImVec2 ks = key ? Measure(f, 12, key) : ImVec2(0, 0);
    float x = p.x + (size.x - (ls.x + gap + ks.x)) * 0.5f;
    Text(dl, f, 13, ImVec2(x, p.y + (size.y - ls.y) * 0.5f), fg, label);
    const float labelTop = p.y + (size.y - ls.y) * 0.5f;
    if (key) Text(dl, f, 12, ImVec2(x + ls.x + gap, labelTop + ls.y - ks.y), keyFg, key);
    return clicked;
}

void BeginGroup() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    dl->ChannelsSplit(2);
    dl->ChannelsSetCurrent(1);
    g_group.start = ImGui::GetCursorScreenPos();
    g_group.width = ImGui::GetContentRegionAvail().x;
    g_group.open = true;
}

void EndGroup() {
    if (!g_group.open) return;
    ImDrawList* dl = ImGui::GetWindowDrawList();
    float bottom = ImGui::GetCursorScreenPos().y;
    dl->ChannelsSetCurrent(0);
    ImVec2 a = g_group.start, b(a.x + g_group.width, bottom);
    dl->AddRectFilled(a, b, col::kSurface, S(kGroupRadius));
    dl->AddRect(a, b, col::kLine, S(kGroupRadius), 0, S(1));
    dl->ChannelsMerge();
    g_group.open = false;
}

void Caption(const char* text) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 p = ImGui::GetCursorScreenPos();
    ImGui::Dummy(ImVec2(0, S(20)));
    ImVec2 ts = Measure(GetFonts().semibold, 12, text);
    Text(dl, GetFonts().semibold, 12, ImVec2(p.x + S(4), p.y + S(20) - ts.y), col::kFaint, text);
    ImGui::Dummy(ImVec2(0, S(8)));
}

void RowDivider() {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 p = ImGui::GetCursorScreenPos();
    dl->AddLine(ImVec2(p.x + S(14), p.y), ImVec2(p.x + g_group.width - S(14), p.y), col::kLine, S(1));
}

bool SegmentedAt(const char* id, const char* const* labels, int count, int* selected, ImVec2 p, float w, float h,
                 float fontSize) {
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const float pad = S(3);
    dl->AddRectFilled(p, ImVec2(p.x + w, p.y + h), col::kSurface, S(9));
    dl->AddRect(p, ImVec2(p.x + w, p.y + h), col::kLine, S(9), 0, S(1));

    float segW = (w - 2 * pad) / count;
    // Every segment has the same width; the text shrinks (down to 10 px) until the longest label fits with room.
    float widest = 0;
    for (int i = 0; i < count; ++i) widest = std::fmax(widest, Measure(GetFonts().semibold, fontSize, labels[i]).x);
    const float room = segW - S(8);
    if (widest > room && widest > 0) fontSize = std::fmax(10.0f, fontSize * room / widest);
    float pos = Animate(ImGui::GetID(id), static_cast<float>(*selected), 22.0f);
    ImVec2 pa(p.x + pad + pos * segW, p.y + pad);
    dl->AddRectFilled(pa, ImVec2(pa.x + segW, p.y + h - pad), col::kFill, S(7));

    ImVec2 back = ImGui::GetCursorScreenPos();
    bool changed = false;
    ImGui::PushID(id);
    for (int i = 0; i < count; ++i) {
        ImVec2 sp(p.x + pad + i * segW, p.y + pad);
        ImGui::SetCursorScreenPos(sp);
        ImGui::PushID(i);
        if (ImGui::InvisibleButton("##s", ImVec2(segW, h - 2 * pad)) && *selected != i) {
            *selected = i;
            changed = true;
        }
        bool hovered = ImGui::IsItemHovered();
        ImGui::PopID();
        if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
        float on = 1.0f - std::fmin(1.0f, std::fabs(pos - i));
        ImU32 fg = Lerp(hovered ? col::kText : col::kFaint, col::kTextStrong, on);
        ImVec2 ts = Measure(GetFonts().semibold, fontSize, labels[i]);
        Text(dl, GetFonts().semibold, fontSize,
             ImVec2(sp.x + (segW - ts.x) * 0.5f, sp.y + (h - 2 * pad - ts.y) * 0.5f), fg, labels[i]);
    }
    ImGui::PopID();
    ImGui::SetCursorScreenPos(back);
    return changed;
}

// Page tabs: each tab is as wide as its label plus the same padding, and the spare width is shared equally,
// so the gap between any two neighbouring labels is the same and every highlight hugs its word the same way.
bool Segmented(const char* id, const char* const* labels, int count, int* selected) {
    ImVec2 p = ImGui::GetCursorScreenPos();
    const float w = ImGui::GetContentRegionAvail().x, h = S(38), pad = S(3);
    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ImFont* font = GetFonts().semibold;
    float fontSize = 13.0f;
    std::vector<float> tw(count), xs(count + 1);
    auto measure = [&] {
        float sum = 0;
        for (int i = 0; i < count; ++i) sum += tw[i] = Measure(GetFonts().semibold, fontSize, labels[i]).x;
        return sum;
    };
    float textSum = measure();
    const float minGap = S(14);  // at least this much room around every label
    if (textSum + count * minGap > w - 2 * pad && textSum > 0) {
        fontSize = std::fmax(10.0f, fontSize * (w - 2 * pad - count * minGap) / textSum);
        textSum = measure();
    }
    const float extra = (w - 2 * pad - textSum) / count;  // equal room per tab
    xs[0] = p.x + pad;
    for (int i = 0; i < count; ++i) xs[i + 1] = xs[i] + tw[i] + extra;
    (void)font;

    dl->AddRectFilled(p, ImVec2(p.x + w, p.y + h), col::kSurface, S(9));
    dl->AddRect(p, ImVec2(p.x + w, p.y + h), col::kLine, S(9), 0, S(1));
    const float pos = Animate(ImGui::GetID(id), static_cast<float>(*selected), 22.0f);
    const int a = std::clamp(static_cast<int>(std::floor(pos)), 0, count - 1), b = std::min(a + 1, count - 1);
    const float t = pos - a;
    const float x0 = xs[a] + (xs[b] - xs[a]) * t, x1 = xs[a + 1] + (xs[b + 1] - xs[a + 1]) * t;
    dl->AddRectFilled(ImVec2(x0, p.y + pad), ImVec2(x1, p.y + h - pad), col::kFill, S(7));

    ImVec2 back = ImGui::GetCursorScreenPos();
    bool changed = false;
    ImGui::PushID(id);
    for (int i = 0; i < count; ++i) {
        const float segW = xs[i + 1] - xs[i];
        ImGui::SetCursorScreenPos(ImVec2(xs[i], p.y + pad));
        ImGui::PushID(i);
        if (ImGui::InvisibleButton("##s", ImVec2(segW, h - 2 * pad)) && *selected != i) {
            *selected = i;
            changed = true;
        }
        const bool hovered = ImGui::IsItemHovered();
        ImGui::PopID();
        if (hovered) ImGui::SetMouseCursor(ImGuiMouseCursor_Hand);
        const float on = 1.0f - std::fmin(1.0f, std::fabs(pos - i));
        const ImU32 fg = Lerp(hovered ? col::kText : col::kFaint, col::kTextStrong, on);
        const ImVec2 ts = Measure(GetFonts().semibold, fontSize, labels[i]);
        Text(dl, GetFonts().semibold, fontSize, ImVec2(xs[i] + (segW - ts.x) * 0.5f, p.y + pad + (h - 2 * pad - ts.y) * 0.5f),
             fg, labels[i]);
    }
    ImGui::PopID();
    ImGui::SetCursorScreenPos(back);
    ImGui::SetCursorScreenPos(ImVec2(p.x, p.y + h));
    ImGui::Dummy(ImVec2(w, 0));
    return changed;
}

}  // namespace ui
