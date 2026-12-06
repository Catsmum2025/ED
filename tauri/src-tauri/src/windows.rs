//! Windows (main/popup), tray and global hotkeys - the parts of
//! electron/main.ts that are not IPC handlers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use image::GenericImageView;
use tauri::image::Image;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::settings::KeyboardSettings;

/// Set once the user chooses Quit (tray), so CloseRequested can let the main
/// window actually close (Electron's app.isQuitting flag).
pub static QUITTING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub enum PopupKind { Dict, Translate }

impl PopupKind {
    pub fn label(&self) -> &'static str {
        match self { PopupKind::Dict => "popup-dict", PopupKind::Translate => "popup-translate" }
    }
    fn title(&self) -> &'static str {
        match self { PopupKind::Dict => "查词小窗", PopupKind::Translate => "翻译小窗" }
    }
    fn height(&self) -> f64 {
        match self { PopupKind::Dict => 96.0, PopupKind::Translate => 280.0 }
    }
}

/// Timestamp of the last show for each popup. Windows refuses foreground
/// activation when the request does not come from the foreground process, so a
/// freshly shown popup can receive Focused(false) immediately and be hidden
/// ("flashes then disappears"). Blur events inside a short grace window are
/// treated as that focus race instead of the user clicking away.
fn popup_shown_at() -> &'static Mutex<HashMap<String, Instant>> {
    static TIMES: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    TIMES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn mark_popup_shown(label: &str) {
    if let Ok(mut map) = popup_shown_at().lock() {
        map.insert(label.to_string(), Instant::now());
    }
}

pub fn popup_blur_is_spurious(label: &str) -> bool {
    popup_shown_at()
        .lock()
        .ok()
        .and_then(|map| map.get(label).map(|t| t.elapsed() < Duration::from_millis(700)))
        .unwrap_or(false)
}

/// Retry activation shortly after showing: the first SetForegroundWindow is
/// often rejected while the hotkey still holds the foreground, but succeeds
/// once the key event has been processed.
fn focus_popup_later(w: WebviewWindow) {
    std::thread::spawn(move || {
        for delay in [70u64, 240] {
            std::thread::sleep(Duration::from_millis(delay));
            if w.is_visible().unwrap_or(false) {
                let _ = w.set_focus();
            }
        }
    });
}

/// Create-or-focus the popup window (Electron's showPopup).
pub fn show_popup(app: &AppHandle, kind: PopupKind) {
    let label = kind.label();
    mark_popup_shown(label);
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        focus_popup_later(w.clone());
        let _ = w.emit("popup:show", ());
        return;
    }

    // Popup windows carry their own taskbar icon (Electron parity). The image
    // crate decodes the PNG; tauri gets raw RGBA via Image::new_owned.
    let mut icon_img: Option<Image> = None;
    if let Some(rd) = crate::state::resource_dir() {
        for candidate in [rd.join("popup-icon.png"), rd.join("resources").join("popup-icon.png")] {
            if candidate.exists() {
                match image::open(&candidate) {
                    Ok(decoded) => {
                        let (w, h) = decoded.dimensions();
                        icon_img = Some(Image::new_owned(decoded.to_rgba8().into_raw(), w, h));
                        break;
                    }
                    Err(err) => eprintln!("[popup] 图标加载失败: {}", err),
                }
            }
        }
    }

    let builder = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App("index.html".into()))
        .title(kind.title())
        .inner_size(480.0, kind.height())
        .min_inner_size(360.0, 80.0)
        .resizable(true)
        .maximizable(false)
        .decorations(false) // frameless: the popup draws its own title bar
        .always_on_top(true)
        .skip_taskbar(false)
        .visible(false);

    match builder.build() {
        Ok(w) => {
            if let Some(img) = icon_img {
                let _ = w.set_icon(img);
            }
            let _ = w.show();
            let _ = w.set_focus();
            focus_popup_later(w.clone());
        }
        Err(err) => eprintln!("[popup] 创建失败: {}", err),
    }
}

/// The HotkeyRecorder emits Electron-style accelerators (CommandOrControl+...);
/// the global-hotkey crate expects CmdOrCtrl.
fn normalize_accel(a: &str) -> String {
    if a.to_lowercase().starts_with("commandorcontrol") {
        format!("CmdOrCtrl{}", &a["CommandOrControl".len()..])
    } else {
        a.to_string()
    }
}

/// (Re-)register both global shortcuts from settings (Electron's syncHotkeys).
pub fn sync_hotkeys(app: &AppHandle, kb: &KeyboardSettings) {
    let gs = app.global_shortcut();
    // Only our two shortcuts are ever registered, so a clean slate is safe.
    let _ = gs.unregister_all();

    let entries: [(&Option<String>, PopupKind); 2] =
        [(&kb.dict_hotkey, PopupKind::Dict), (&kb.translate_hotkey, PopupKind::Translate)];
    for (accel_opt, kind) in entries {
        let accel = match accel_opt {
            Some(a) if !a.trim().is_empty() => normalize_accel(a.trim()),
            _ => continue,
        };
        let shortcut = match accel.parse::<Shortcut>() {
            Ok(s) => s,
            Err(err) => {
                eprintln!("[hotkey] 无法解析加速器 {} : {:?}", accel, err);
                continue;
            }
        };
        let result = gs.on_shortcut(shortcut, move |app2: &AppHandle, _shortcut, event| {
            if matches!(event.state(), ShortcutState::Pressed) {
                show_popup(app2, kind);
            }
        });
        match result {
            Ok(()) => {}
            Err(e) => eprintln!("[hotkey] 注册失败（可能被其他程序占用）{}: {}", accel, e),
        }
    }
}

/// Tray with the same four actions as Electron's tray menu.
pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_main = MenuItemBuilder::with_id("show-main", "显示主窗口").build(app)?;
    let dict = MenuItemBuilder::with_id("popup-dict", "查词小窗").build(app)?;
    let translate = MenuItemBuilder::with_id("popup-translate", "翻译小窗").build(app)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItemBuilder::with_id("quit", "退出").build(app)?;

    let menu = MenuBuilder::new(app)
        .items(&[&show_main, &dict, &translate, &sep, &quit])
        .build()?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("ED")
        .on_menu_event(|app: &AppHandle, event| {
            let id = event.id().as_ref();
            match id {
                "show-main" => {
                    if let Some(w) = app.get_webview_window("main") { let _ = w.show(); let _ = w.unminimize(); let _ = w.set_focus(); }
                }
                "popup-dict" => show_popup(app, PopupKind::Dict),
                "popup-translate" => show_popup(app, PopupKind::Translate),
                "quit" => {
                    QUITTING.store(true, Ordering::SeqCst);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            // Left-click toggles the main window (Electron parity).
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    if w.is_visible().unwrap_or(false) { let _ = w.hide(); }
                    else { let _ = w.show(); let _ = w.set_focus(); }
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

// ── Window commands ───────────────────────────────────────────────────────

#[tauri::command]
pub fn window_hide(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
pub fn window_close(window: WebviewWindow) {
    let _ = window.close();
}

/// Surface the main window (used when a background task fails while the user
/// has hidden it to the tray, so the error is never silent).
#[tauri::command]
pub fn window_show_main(app: AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

/// Hide the popup, surface the main window and ask it to navigate.
/// Open a folder in Windows Explorer. The opener plugin's open_path command is
/// ACL-scoped and failed silently for the dictionary directory, so this uses
/// Explorer directly (creating the directory first if it does not exist).
#[tauri::command]
pub fn open_in_explorer(path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("词库目录为空".to_string());
    }
    let p = std::path::PathBuf::from(trimmed);
    if !p.exists() {
        std::fs::create_dir_all(&p).map_err(|e| format!("创建目录失败：{}", e))?;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW keeps explorer.exe from flashing a console.
        std::process::Command::new("explorer.exe")
            .arg(&p)
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("打开资源管理器失败：{}", e))?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = p;
        Err("当前平台暂不支持".to_string())
    }
}

/// Sample the *rendered* screen colour at a point given in CSS pixels relative
/// to the webview's client area. Used to auto-pick black/white foregrounds on
/// translucent surfaces: the returned pixel already includes the window's own
/// tint, the acrylic blur and whatever desktop/window is behind it.
#[tauri::command]
pub fn sample_screen_luminance(window: WebviewWindow, x: f64, y: f64) -> Option<f64> {
    let pos = window.inner_position().ok()?;
    let scale = window.scale_factor().ok()?;
    let sx = pos.x + (x * scale).round() as i32;
    let sy = pos.y + (y * scale).round() as i32;
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetDC(hwnd: isize) -> isize;
            fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
        }
        #[link(name = "gdi32")]
        extern "system" {
            fn CreateCompatibleDC(dc: isize) -> isize;
            fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
            fn SelectObject(dc: isize, obj: isize) -> isize;
            fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
            fn GetPixel(dc: isize, x: i32, y: i32) -> u32;
            fn DeleteObject(obj: isize) -> i32;
            fn DeleteDC(dc: isize) -> i32;
        }
        unsafe {
            let screen = GetDC(0);
            if screen == 0 {
                return None;
            }
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, 1, 1);
            let old = SelectObject(mem, bmp);
            let copied = BitBlt(mem, 0, 0, 1, 1, screen, sx, sy, 0x00CC_0020);
            let px = GetPixel(mem, 0, 0);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(0, screen);
            if copied == 0 {
                return None;
            }
            let r = (px & 0xFF) as f64;
            let g = ((px >> 8) & 0xFF) as f64;
            let b = ((px >> 16) & 0xFF) as f64;
            Some((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (sx, sy);
        None
    }
}

#[tauri::command]
pub fn window_switch_to_main(app: AppHandle, window: WebviewWindow, route: String, query: Option<Value>) {
    let _ = window.hide();
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
        let payload = json!({ "route": route, "query": query });
        let _ = main.emit("main:navigate", payload);
    }
}

/// Resize the popup to fit its content height (Electron's window:fitContent).
#[tauri::command]
pub fn window_fit_content(window: WebviewWindow, height: f64) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let inner = match window.inner_size() { Ok(s) => s, Err(_) => return };
    let width_logical = inner.width as f64 / scale;
    let next = height.max(80.0).min(720.0).ceil();
    let _ = window.set_size(tauri::LogicalSize::new(width_logical, next));
}
