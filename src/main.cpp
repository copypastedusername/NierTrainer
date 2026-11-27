// NieR:Automata trainer — standalone window (Win32 + DX11 + Dear ImGui).

#include <windows.h>
#include <string>
#include <cstdlib>
#include <climits>
#include <d3d11.h>
#include <dwmapi.h>
#include <windowsx.h>

#include "app.h"
#include "hotkeys.h"
#include "update.h"
#include "imgui.h"
#include "imgui_impl_dx11.h"
#include "imgui_impl_win32.h"
#include "ui.h"

extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND, UINT, WPARAM, LPARAM);

namespace {

ID3D11Device* g_device = nullptr;
ID3D11DeviceContext* g_context = nullptr;
IDXGISwapChain* g_swap = nullptr;
ID3D11RenderTargetView* g_rtv = nullptr;
UINT g_resizeW = 0, g_resizeH = 0;
App g_app;
float g_pendingDpi = 0;
constexpr int kShowHotkeyId = 1;

void CreateRenderTarget() {
    ID3D11Texture2D* back = nullptr;
    g_swap->GetBuffer(0, IID_PPV_ARGS(&back));
    if (back) {
        g_device->CreateRenderTargetView(back, nullptr, &g_rtv);
        back->Release();
    }
}

void CleanupRenderTarget() {
    if (g_rtv) { g_rtv->Release(); g_rtv = nullptr; }
}

bool CreateDevice(HWND hwnd) {
    DXGI_SWAP_CHAIN_DESC sd{};
    sd.BufferCount = 2;
    sd.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.OutputWindow = hwnd;
    sd.SampleDesc.Count = 1;
    sd.Windowed = TRUE;
    sd.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    const D3D_FEATURE_LEVEL levels[] = {D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0};
    D3D_FEATURE_LEVEL got;
    HRESULT hr = D3D11CreateDeviceAndSwapChain(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, 0, levels, 2,
                                               D3D11_SDK_VERSION, &sd, &g_swap, &g_device, &got, &g_context);
    if (hr == DXGI_ERROR_UNSUPPORTED) {
        hr = D3D11CreateDeviceAndSwapChain(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, 0, levels, 2, D3D11_SDK_VERSION,
                                           &sd, &g_swap, &g_device, &got, &g_context);
    }
    if (FAILED(hr)) return false;
    CreateRenderTarget();
    return true;
}

void CleanupDevice() {
    CleanupRenderTarget();
    if (g_swap) g_swap->Release();
    if (g_context) g_context->Release();
    if (g_device) g_device->Release();
}

void ApplyScale(float scale) {
    ui::SetScale(scale);
    ui::ApplyStyle(scale);
}

void SaveWindowPos(HWND hwnd);

LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    // Button messages carry their own position: feed it first so a click lands where it was made
    // even if the cursor-left-window notification arrived in between (pen, remote desktop, posted input).
    if ((msg == WM_LBUTTONDOWN || msg == WM_LBUTTONUP || msg == WM_RBUTTONDOWN || msg == WM_RBUTTONUP) &&
        ImGui::GetCurrentContext()) {
        ImGui::GetIO().AddMousePosEvent(static_cast<float>(GET_X_LPARAM(lp)), static_cast<float>(GET_Y_LPARAM(lp)));
    }
    if (ImGui_ImplWin32_WndProcHandler(hwnd, msg, wp, lp)) return 1;
    switch (msg) {
        case WM_NCHITTEST: {
            POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
            ScreenToClient(hwnd, &pt);
            if (g_app.InTitleDrag(pt.x, pt.y)) return HTCAPTION;
            return HTCLIENT;
        }
        case WM_HOTKEY:
            if (wp == kShowHotkeyId) {
                // WM_HOTKEY grants foreground rights, so the window can come over a borderless game.
                if (IsWindowVisible(hwnd) && !IsIconic(hwnd) && GetForegroundWindow() == hwnd) {
                    ShowWindow(hwnd, SW_HIDE);
                } else {
                    ShowWindow(hwnd, SW_SHOWNORMAL);
                    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                    SetForegroundWindow(hwnd);
                }
            }
            return 0;
        case WM_SIZE:
            if (wp != SIZE_MINIMIZED) { g_resizeW = LOWORD(lp); g_resizeH = HIWORD(lp); }
            return 0;
        case WM_DPICHANGED: {
            g_pendingDpi = HIWORD(wp) / 96.0f;
            const RECT* r = reinterpret_cast<const RECT*>(lp);
            SetWindowPos(hwnd, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top,
                         SWP_NOZORDER | SWP_NOACTIVATE);
            return 0;
        }
        case WM_SYSCOMMAND:
            if ((wp & 0xFFF0) == SC_KEYMENU) return 0;  // Alt must not open a window menu
            break;
        case WM_EXITSIZEMOVE:
            SaveWindowPos(hwnd);
            return 0;
        case WM_CLOSE:
            SaveWindowPos(hwnd);
            DestroyWindow(hwnd);
            return 0;
        case WM_ENDSESSION:
            // Windows is logging off or shutting down: the process is ended without WM_CLOSE, so put the game
            // code back now (the game may still be running for a moment and must not keep our jumps).
            if (wp) {
                SaveWindowPos(hwnd);
                g_app.Shutdown();
                PostQuitMessage(0);  // stop the loop: no hotkey may put a hook back after this
            }
            return 0;
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
        default:
            break;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

// Window position is kept in trainer.ini (virtual-screen pixels of the top-left corner).
constexpr int kMinVisible = 120;  // this many pixels of the window must be on a monitor, else it is reset

void SaveWindowPos(HWND hwnd) {
    RECT r;
    if (IsIconic(hwnd) || !GetWindowRect(hwnd, &r)) return;
    const std::string ini = hotkeys::IniPath();
    WritePrivateProfileStringA("settings", "window_x", std::to_string(r.left).c_str(), ini.c_str());
    WritePrivateProfileStringA("settings", "window_y", std::to_string(r.top).c_str(), ini.c_str());
}

// The saved corner if its monitor is still connected and enough of the window would be visible there.
bool SavedWindowPos(int w, int h, POINT& out) {
    const std::string ini = hotkeys::IniPath();
    char buf[32];
    GetPrivateProfileStringA("settings", "window_x", "", buf, sizeof(buf), ini.c_str());
    if (!buf[0]) return false;
    const int x = std::atoi(buf);
    GetPrivateProfileStringA("settings", "window_y", "", buf, sizeof(buf), ini.c_str());
    if (!buf[0]) return false;
    const int y = std::atoi(buf);
    RECT want{x, y, x + w, y + h};
    HMONITOR mon = MonitorFromRect(&want, MONITOR_DEFAULTTONULL);
    if (!mon) return false;
    MONITORINFO mi{sizeof(mi)};
    RECT vis;
    if (!GetMonitorInfoW(mon, &mi) || !IntersectRect(&vis, &want, &mi.rcWork)) return false;
    if (vis.right - vis.left < kMinVisible || vis.bottom - vis.top < kMinVisible / 3 || y < mi.rcWork.top) return false;
    out = {x, y};
    return true;
}

}  // namespace

int WINAPI wWinMain(HINSTANCE inst, HINSTANCE, PWSTR cmd, int) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // One instance only: a second trainer would fight over the same patches.
    // (The updater releases this mutex before it starts the new version.)
    HANDLE mutex = CreateMutexW(nullptr, TRUE, L"Local\\NierAutomataTrainer");
    if (mutex && GetLastError() == ERROR_ALREADY_EXISTS) {
        if (HWND other = FindWindowW(L"NierTrainer", nullptr)) {
            ShowWindow(other, SW_RESTORE);
            SetForegroundWindow(other);
        }
        return 0;
    }

    WNDCLASSEXW wc{sizeof(wc), CS_CLASSDC, WndProc, 0, 0, inst};
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hIcon = static_cast<HICON>(LoadImageW(inst, MAKEINTRESOURCEW(1), IMAGE_ICON, GetSystemMetrics(SM_CXICON),
                                             GetSystemMetrics(SM_CYICON), LR_DEFAULTCOLOR));
    wc.hIconSm = static_cast<HICON>(LoadImageW(inst, MAKEINTRESOURCEW(1), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON),
                                               GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR));
    wc.lpszClassName = L"NierTrainer";
    RegisterClassExW(&wc);

    POINT origin{0, 0};
    HMONITOR mon = MonitorFromPoint(origin, MONITOR_DEFAULTTOPRIMARY);
    POINT saved{};
    const bool haveSaved = SavedWindowPos(static_cast<int>(App::kWidth), static_cast<int>(App::kHeight), saved);
    if (haveSaved) mon = MonitorFromPoint(saved, MONITOR_DEFAULTTOPRIMARY);  // size for that monitor's DPI
    UINT dpiX = 96, dpiY = 96;
    using GetDpiForMonitorFn = HRESULT(WINAPI*)(HMONITOR, int, UINT*, UINT*);
    if (HMODULE shcore = LoadLibraryW(L"shcore.dll")) {
        if (auto fn = reinterpret_cast<GetDpiForMonitorFn>(GetProcAddress(shcore, "GetDpiForMonitor"))) {
            fn(mon, 0, &dpiX, &dpiY);
        }
    }
    float scale = dpiX / 96.0f;
    int w = static_cast<int>(App::kWidth * scale), h = static_cast<int>(App::kHeight * scale);
    MONITORINFO mi{sizeof(mi)};
    GetMonitorInfoW(mon, &mi);
    int x = mi.rcWork.left + (mi.rcWork.right - mi.rcWork.left - w) / 2;
    int y = mi.rcWork.top + (mi.rcWork.bottom - mi.rcWork.top - h) / 2;
    POINT scaled{};
    if (haveSaved && SavedWindowPos(w, h, scaled)) {
        x = scaled.x;
        y = scaled.y;
    }

    HWND hwnd = CreateWindowExW(0, wc.lpszClassName, L"NieR:Automata trainer",
                                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, x, y, w, h, nullptr, nullptr, inst, nullptr);

    // Windows 11: rounded corners, dark frame, no white flash
    const DWORD round = 2;  // DWMWCP_ROUND
    DwmSetWindowAttribute(hwnd, 33 /*DWMWA_WINDOW_CORNER_PREFERENCE*/, &round, sizeof(round));
    const COLORREF border = RGB(0x2A, 0x2A, 0x2F);
    DwmSetWindowAttribute(hwnd, 34 /*DWMWA_BORDER_COLOR*/, &border, sizeof(border));
    const BOOL dark = TRUE;
    DwmSetWindowAttribute(hwnd, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &dark, sizeof(dark));

    if (!CreateDevice(hwnd)) {
        CleanupDevice();
        MessageBoxW(nullptr, L"Could not create a Direct3D 11 device.", L"NieR:Automata trainer", MB_ICONERROR);
        return 1;
    }

    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO();
    io.IniFilename = nullptr;
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    ImGui_ImplWin32_Init(hwnd);
    ImGui_ImplDX11_Init(g_device, g_context);
    ui::LoadFonts(scale);
    ApplyScale(scale);

    g_app.Init();
    RegisterHotKey(hwnd, kShowHotkeyId, MOD_NOREPEAT, VK_INSERT);  // show/hide over the game
    ShowWindow(hwnd, SW_SHOWDEFAULT);
    // Started fine: the previous exe kept by the updater is no longer needed.

    UpdateWindow(hwnd);

    LARGE_INTEGER freq, last, now;
    QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&last);
    const float clear[4] = {0x11 / 255.f, 0x11 / 255.f, 0x13 / 255.f, 1.f};

    bool running = true;
    bool readySignalled = false;
    while (running) {
        MSG msg;
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if (msg.message == WM_QUIT) running = false;
        }
        if (!running) break;

        QueryPerformanceCounter(&now);
        float dt = static_cast<float>(now.QuadPart - last.QuadPart) / static_cast<float>(freq.QuadPart);
        last = now;
        if (dt > 0.25f) dt = 0.25f;
        g_app.Update(dt);  // hotkeys keep working while minimized
        if (g_app.QuitRequested()) break;  // also when hidden or minimized (Draw is skipped then)
        if (g_app.UpdateReady()) {
            // Hand over to the new version: restore the game, free the instance, start it.
            std::string error;
            if (!g_app.Shutdown()) {
                g_app.UpdateFailed("the game could not be restored, update cancelled");
            } else {
                if (mutex) { ReleaseMutex(mutex); CloseHandle(mutex); mutex = nullptr; }
                if (g_app.CommitUpdate(error)) break;
                mutex = CreateMutexW(nullptr, TRUE, L"Local\\NierAutomataTrainer");
                g_app.UpdateFailed(error);
            }
        }

        if (IsIconic(hwnd) || !IsWindowVisible(hwnd)) { Sleep(10); continue; }
        if (g_pendingDpi > 0) { ApplyScale(g_pendingDpi); g_pendingDpi = 0; }
        if (g_resizeW) {
            CleanupRenderTarget();
            g_swap->ResizeBuffers(0, g_resizeW, g_resizeH, DXGI_FORMAT_UNKNOWN, 0);
            g_resizeW = g_resizeH = 0;
            CreateRenderTarget();
        }

        ImGui_ImplDX11_NewFrame();
        ImGui_ImplWin32_NewFrame();
        ImGui::NewFrame();
        if (!g_app.Draw(hwnd)) running = false;
        ImGui::Render();
        g_context->OMSetRenderTargets(1, &g_rtv, nullptr);
        g_context->ClearRenderTargetView(g_rtv, clear);
        ImGui_ImplDX11_RenderDrawData(ImGui::GetDrawData());
        g_swap->Present(1, 0);
        if (!readySignalled) {
            // First frame is on screen: tell the updater that launched us (if any) and drop its backup.
            readySignalled = true;
            update::Updater::SignalReady();
            update::Updater::CleanupOldBinary();
        }
    }

    UnregisterHotKey(hwnd, kShowHotkeyId);
    g_app.Shutdown();  // every patch goes back to the original bytes
    ImGui_ImplDX11_Shutdown();
    ImGui_ImplWin32_Shutdown();
    ImGui::DestroyContext();
    CleanupDevice();
    if (IsWindow(hwnd)) DestroyWindow(hwnd);
    UnregisterClassW(wc.lpszClassName, inst);
    if (mutex) {
        ReleaseMutex(mutex);
        CloseHandle(mutex);
    }
    return 0;
}
