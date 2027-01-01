#![windows_subsystem = "windows"]

use std::time::{Duration, Instant};

use nier_trainer::ipc::{self, AppBackend, WindowGeometry};
use serde_json::{json, Value};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::{ResizeDirection, WindowBuilder};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_INSERT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    LoadImageW, MessageBoxW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE,
    MB_ICONERROR, MB_OK, WM_SETICON,
};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{WebContext, WebViewBuilder};

enum UserEvent {
    Tick,
    Ipc(String),
    ToggleOverlay,
    ShowFallback,
}

fn serve_asset(path: &str) -> (&'static str, &'static [u8]) {
    match path {
        "" | "index.html" => ("text/html; charset=utf-8", include_bytes!("../ui/index.html")),
        "styles.css" => ("text/css; charset=utf-8", include_bytes!("../ui/styles.css")),
        "app.js" => ("application/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
        "i18n.js" => ("application/javascript; charset=utf-8", include_bytes!("../ui/i18n.js")),
        "icons.js" => ("application/javascript; charset=utf-8", include_bytes!("../ui/icons.js")),
        "fonts/GolosText-Regular.ttf" => (
            "font/ttf",
            include_bytes!("../vendor/fonts/GolosText-Regular.ttf"),
        ),
        "fonts/GolosText-Medium.ttf" => (
            "font/ttf",
            include_bytes!("../vendor/fonts/GolosText-Medium.ttf"),
        ),
        "fonts/GolosText-SemiBold.ttf" => (
            "font/ttf",
            include_bytes!("../vendor/fonts/GolosText-SemiBold.ttf"),
        ),
        "fonts/JetBrainsMono-Regular.ttf" => (
            "font/ttf",
            include_bytes!("../vendor/fonts/JetBrainsMono-Regular.ttf"),
        ),
        "fonts/JetBrainsMono-Medium.ttf" => (
            "font/ttf",
            include_bytes!("../vendor/fonts/JetBrainsMono-Medium.ttf"),
        ),
        _ => ("text/plain; charset=utf-8", b"Not found"),
    }
}

fn parse_resize_dir(dir: &str) -> Option<ResizeDirection> {
    match dir {
        "n" => Some(ResizeDirection::North),
        "s" => Some(ResizeDirection::South),
        "e" => Some(ResizeDirection::East),
        "w" => Some(ResizeDirection::West),
        "nw" => Some(ResizeDirection::NorthWest),
        "ne" => Some(ResizeDirection::NorthEast),
        "sw" => Some(ResizeDirection::SouthWest),
        "se" => Some(ResizeDirection::SouthEast),
        _ => None,
    }
}

fn save_geometry(window: &tao::window::Window) {
    let maximized = window.is_maximized();
    let scale = window.scale_factor();
    let pos = window.outer_position().unwrap_or(PhysicalPosition::new(100, 100));
    let size = window.inner_size();
    let w = ((size.width as f64) / scale).round() as i32;
    let h = ((size.height as f64) / scale).round() as i32;
    if w >= 960 && h >= 620 {
        ipc::save_window_geometry(WindowGeometry {
            x: pos.x,
            y: pos.y,
            w,
            h,
            maximized,
        });
    }
}

fn push_snapshot(webview: &wry::WebView, backend: &mut AppBackend, last_json: &mut String, force: bool) {
    let snap = backend.build_snapshot();
    if let Ok(s) = serde_json::to_string(&snap) {
        if !force && s == *last_json {
            return;
        }
        *last_json = s.clone();
        let js = format!("window.__nierPushState && window.__nierPushState({s});");
        let _ = webview.evaluate_script(&js);
    }
}

fn send_reply(webview: &wry::WebView, id: u64, resp: Value) {
    if let Ok(s) = serde_json::to_string(&resp) {
        let js = format!("window.__nierIpcReply && window.__nierIpcReply({id}, {s});");
        let _ = webview.evaluate_script(&js);
    }
}

fn main() {
    let mut backend = AppBackend::new();
    backend.init();

    if let Err(err) = nier_trainer::webview2::ensure_webview2_runtime() {
        let title: Vec<u16> = "NierTrainer\0".encode_utf16().collect();
        let body: Vec<u16> = format!(
            "Microsoft Edge WebView2 Runtime is required and could not be installed automatically.\n\n{err}\0"
        )
        .encode_utf16()
        .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
        backend.shutdown();
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let saved = ipc::load_window_geometry();
    let mut wb = WindowBuilder::new()
        .with_title("NieR:Automata — NierTrainer")
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(false)
        .with_min_inner_size(LogicalSize::new(960.0, 620.0));

    if let Some(g) = saved {
        wb = wb
            .with_inner_size(LogicalSize::new(g.w as f64, g.h as f64))
            .with_position(PhysicalPosition::new(g.x, g.y))
            .with_maximized(g.maximized);
    } else {
        wb = wb.with_inner_size(LogicalSize::new(1260.0, 800.0));
    }

    let window = wb.build(&event_loop).expect("failed to create window");
    unsafe {
        let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
        let hinst = GetModuleHandleW(std::ptr::null());
        let icon_res = 1usize as *const u16;
        let big = LoadImageW(hinst, icon_res, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE);
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
        }
        let small = LoadImageW(hinst, icon_res, IMAGE_ICON, 16, 16, 0);
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
        }
    }
    let _ = window.set_inner_size(if let Some(g) = saved {
        let s = window.scale_factor();
        PhysicalSize::new((g.w as f64 * s).round() as u32, (g.h as f64 * s).round() as u32)
    } else {
        let s = window.scale_factor();
        PhysicalSize::new((1260.0 * s).round() as u32, (800.0 * s).round() as u32)
    });

    let web_data = nier_trainer::log::data_dir().join("webview2");
    let _ = std::fs::create_dir_all(&web_data);
    let mut web_context = WebContext::new(Some(web_data));

    let ipc_proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_background_color((0xD5, 0xCF, 0xBA, 0xFF))
        .with_custom_protocol("nier".into(), |_id, req| {
            let path = req.uri().path().trim_start_matches('/');
            let (mime, bytes) = serve_asset(path);
            let status = if bytes == b"Not found" { 404 } else { 200 };
            Response::builder()
                .status(status)
                .header(CONTENT_TYPE, mime)
                .header("Access-Control-Allow-Origin", "*")
                .body(std::borrow::Cow::Borrowed(bytes))
                .unwrap()
        })
        .with_initialization_script(
            "document.addEventListener('contextmenu', function(e){ e.preventDefault(); }, true);\
             window.addEventListener('wheel', function(e){ if(e.ctrlKey) e.preventDefault(); }, {passive:false});",
        )
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.into_body()));
        })
        .with_url("nier://localhost/index.html")
        .with_devtools(false)
        .build(&window)
        .expect("failed to create webview");

    std::thread::spawn(move || {
        let mut ins_down = false;
        let mut sub = 0u32;
        let mut ticks = 0u32;
        loop {
            std::thread::sleep(Duration::from_millis(33));
            ticks = ticks.saturating_add(1);
            if ticks == 24 {
                let _ = proxy.send_event(UserEvent::ShowFallback);
            }
            let now_down = unsafe { (GetAsyncKeyState(VK_INSERT as i32) as u16 & 0x8000) != 0 };
            if now_down && !ins_down {
                let _ = proxy.send_event(UserEvent::ToggleOverlay);
            }
            ins_down = now_down;
            sub = (sub + 1) % 3;
            if sub == 0 && proxy.send_event(UserEvent::Tick).is_err() {
                break;
            }
        }
    });

    let mut last_tick = Instant::now();
    let mut visible = false;
    let mut shown_once = false;
    let mut last_snap_json = String::new();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_geometry(&window);
                backend.shutdown();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::ShowFallback) => {
                if !shown_once {
                    shown_once = true;
                    visible = true;
                    window.set_visible(true);
                    window.set_focus();
                }
            }
            Event::UserEvent(UserEvent::ToggleOverlay) => {
                if shown_once && backend.keys.capturing().is_none() {
                    visible = !visible;
                    window.set_visible(visible);
                    if visible {
                        window.set_focus();
                    }
                }
            }
            Event::UserEvent(UserEvent::Tick) => {
                let now = Instant::now();
                let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.25);
                last_tick = now;
                backend.tick(dt);
                if backend.quit_requested() || backend.update_ready() {
                    save_geometry(&window);
                    backend.shutdown();
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                if visible {
                    push_snapshot(&webview, &mut backend, &mut last_snap_json, false);
                }
            }
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                let Ok(v) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                let method = v.get("method").and_then(|x| x.as_str()).unwrap_or("");
                let params = v.get("params").cloned().unwrap_or_else(|| json!({}));

                match method {
                    "window.ready" => {
                        if !shown_once {
                            shown_once = true;
                            visible = true;
                            window.set_visible(true);
                            window.set_focus();
                        }
                        send_reply(&webview, id, json!({ "ok": true, "data": null }));
                    }
                    "window.drag" => {
                        let _ = window.drag_window();
                        send_reply(&webview, id, json!({ "ok": true, "data": null }));
                    }
                    "window.resize" => {
                        if let Some(dir) = params
                            .get("dir")
                            .and_then(|x| x.as_str())
                            .and_then(parse_resize_dir)
                        {
                            let _ = window.drag_resize_window(dir);
                        }
                        send_reply(&webview, id, json!({ "ok": true, "data": null }));
                    }
                    "window.minimize" => {
                        window.set_minimized(true);
                        send_reply(&webview, id, json!({ "ok": true, "data": null }));
                    }
                    "window.toggle_maximize" => {
                        let next = !window.is_maximized();
                        window.set_maximized(next);
                        send_reply(
                            &webview,
                            id,
                            json!({ "ok": true, "data": { "maximized": next } }),
                        );
                    }
                    "window.close" => {
                        send_reply(&webview, id, json!({ "ok": true, "data": null }));
                        save_geometry(&window);
                        backend.shutdown();
                        *control_flow = ControlFlow::Exit;
                    }
                    _ => {
                        let resp = match backend.handle_request(method, &params) {
                            Ok(data) => json!({ "ok": true, "data": data }),
                            Err(err) => json!({ "ok": false, "error": err }),
                        };
                        send_reply(&webview, id, resp);
                        if backend.quit_requested() {
                            save_geometry(&window);
                            backend.shutdown();
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        push_snapshot(&webview, &mut backend, &mut last_snap_json, false);
                    }
                }
            }
            _ => {}
        }
    });
}
