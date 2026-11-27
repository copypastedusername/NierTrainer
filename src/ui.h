#pragma once
// Theme, fonts and custom widgets drawn with ImDrawList (Stageshow-style dark surfaces).

#include "imgui.h"

namespace ui {

struct Fonts {
    ImFont* regular = nullptr;
    ImFont* semibold = nullptr;
    ImFont* mono = nullptr;
    ImFont* icons = nullptr;  // Segoe Fluent Icons / MDL2
};

namespace col {
constexpr ImU32 Rgb(unsigned hex, unsigned a = 255) {
    return IM_COL32((hex >> 16) & 0xFF, (hex >> 8) & 0xFF, hex & 0xFF, a);
}
inline constexpr ImU32 kCanvas = Rgb(0x111113);
inline constexpr ImU32 kSurface = Rgb(0x1A1A1D);
inline constexpr ImU32 kRaised = Rgb(0x232327);
inline constexpr ImU32 kFill = Rgb(0x2D2D32);
inline constexpr ImU32 kFillHover = Rgb(0x36363C);
inline constexpr ImU32 kLine = Rgb(0xFFFFFF, 14);
inline constexpr ImU32 kTextStrong = Rgb(0xF2F2F2);
inline constexpr ImU32 kText = Rgb(0xC8C8CD);
inline constexpr ImU32 kFaint = Rgb(0x8B8B93);
inline constexpr ImU32 kFainter = Rgb(0x5C5C64);
inline constexpr ImU32 kAccent = Rgb(0xD9CFAE);      // NieR sand
inline constexpr ImU32 kAccentHover = Rgb(0xE4DBBD);
inline constexpr ImU32 kAccentInk = Rgb(0x1B1912);
inline constexpr ImU32 kSuccess = Rgb(0x4ADE80);
inline constexpr ImU32 kWarn = Rgb(0xF5B94A);
inline constexpr ImU32 kDanger = Rgb(0xF87171);
inline constexpr ImU32 kDangerSoft = Rgb(0xF87171, 30);
inline constexpr ImU32 kDangerSoftHover = Rgb(0xF87171, 46);
}  // namespace col

// Logical px -> physical px
float S(float px);
void SetScale(float scale);
float Scale();

Fonts& GetFonts();
void LoadFonts(float scale);
void ApplyStyle(float scale);

// Smoothly moves a stored value toward target; returns the current value.
float Animate(ImGuiID id, float target, float speed = 18.0f);

ImVec2 Measure(ImFont* f, float size, const char* text);
void Text(ImDrawList* dl, ImFont* f, float size, ImVec2 pos, ImU32 color, const char* text);

// Draws a pill toggle with its top-left at pos. `t` is 0..1 animated position.
void DrawToggle(ImDrawList* dl, ImVec2 pos, float t, bool enabled);
constexpr float kToggleW = 34, kToggleH = 20;

// Hotkey chip. Returns true when clicked. `capturing` shows the "press a key" state.
bool Chip(const char* id, const char* label, ImVec2 pos, bool capturing, bool enabled = true);
// Split form for chips inside clickable rows: submit the chip's hit area *before* the row's
// button so it wins the hover, then paint it after the row background.
struct ChipHit { bool clicked = false, hovered = false; };
ChipHit ChipItem(const char* id, const char* label, ImVec2 pos, bool capturing, bool enabled = true);
void ChipPaint(const char* label, ImVec2 pos, bool capturing, bool hovered, bool enabled = true);
float ChipWidth(const char* label, bool capturing);

enum class ButtonKind { Secondary, Primary, Danger };
// Button of given width at the cursor; `key` is shown faint on the right (may be null).
bool Button(const char* id, const char* label, const char* key, float width, ButtonKind kind, bool enabled = true);

// Grouped surface: rows drawn between Begin/End get one rounded background.
void BeginGroup();
void EndGroup();
void Caption(const char* text);
// Hairline between rows inside a group (call before every row but the first).
void RowDivider();

// Segmented control. Returns true when selection changed.
bool Segmented(const char* id, const char* const* labels, int count, int* selected);
// Same, at an explicit position and size (for use inside a row).
bool SegmentedAt(const char* id, const char* const* labels, int count, int* selected, ImVec2 pos, float w, float h,
                 float fontSize = 13);

}  // namespace ui
