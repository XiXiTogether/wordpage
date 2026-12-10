#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod display_bounds;

use backend::Backend;
use display_bounds::{clamp_to_area, clamp_to_displays};
use serde_json::Value;

use std::sync::{Arc, Mutex};
use tauri::{
    App, AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};



#[derive(Default)]
struct ShortcutLabel(String);
struct LaunchToken(String);
#[tauri::command]
fn desktop_run_id(token: State<'_, LaunchToken>) -> String { token.0.clone() }

#[tauri::command]
fn desktop_hotkey(label: State<'_, ShortcutLabel>) -> String { label.0.clone() }

#[derive(Default)]
struct WindowMode {
    compact: bool,
    pinned: bool,
    compact_anchor: Option<PhysicalPosition<i32>>,
    main_bounds: Option<(PhysicalPosition<i32>,PhysicalSize<u32>)>,

}

#[tauri::command]
async fn desktop_api(
    worker: State<'_, Arc<Backend>>, method: String, path: String, body: Option<Value>,
) -> Result<Value,String> {
    if path.len() > 1024 || !path.starts_with("/api/") || path.contains("..") ||
        (method != "GET" && method != "POST") {
        return Err("无效的本地接口".into());
    }
    let backend = worker.inner().clone();
    tauri::async_runtime::spawn_blocking(move || backend.request(method,path,body))
        .await.map_err(|err| err.to_string())?
}



macro_rules! keep_compact_visible {
    ($window:expr, $pos:expr, $size:expr, $state:expr) => {{
        let areas: Vec<_> = $window.available_monitors().unwrap_or_default()
            .into_iter().map(|m| {
                let a = m.work_area();
                (a.position, a.size)
            }).collect();
        let size = $size;
        let pos = clamp_to_displays($pos, size, &areas, $state.compact_anchor);
        $state.compact_anchor = Some(center_of(pos, size));
        pos
    }};
}

fn center_of(pos: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> PhysicalPosition<i32> {
    PhysicalPosition::new(pos.x + (size.width / 2) as i32, pos.y + (size.height / 2) as i32)
}

fn app_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn reveal(app: &AppHandle) {
    if let Some(w) = app_window(app) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn toggle(app: &AppHandle) {
    if let Some(w) = app_window(app) {
        if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) {
            let _ = w.hide();
        } else {
            reveal(app);
        }
    }
}

#[tauri::command]
fn desktop_window(window: WebviewWindow, mode: State<'_, Mutex<WindowMode>>, action: String, strip_height: Option<u32>) -> Result<bool,String> {
    let mut state = mode.lock().map_err(|_| "窗口忙，请重试".to_string())?;
    let err = |e: tauri::Error| e.to_string();
    match action.as_str() {
        "compact" | "full" => {
            let compact = action == "compact";
            if compact && !state.compact { state.main_bounds = window.outer_position().ok().zip(window.inner_size().ok()); }
            window.set_resizable(true).map_err(err)?;
            window.set_decorations(!compact).map_err(err)?;
            window.set_skip_taskbar(compact).map_err(err)?;
            if compact {
                window.set_min_size(Some(LogicalSize::new(310., 52.))).map_err(err)?;
                window.set_size(LogicalSize::new(312., 52.)).map_err(err)?;
                window.set_resizable(false).map_err(err)?;
                state.pinned = true;
                if let Ok(Some(m)) = window.current_monitor() {
                    let area = m.work_area();

                    let scale = m.scale_factor();
                    let x = area.position.x + area.size.width as i32 - (335.0 * scale).round() as i32;
                    let y = area.position.y + area.size.height as i32 - (74.0 * scale).round() as i32;
                    if let Ok(size) = window.outer_size() {
                        let pos = clamp_to_area(PhysicalPosition::new(x,y),size,(area.position,area.size));
                        state.compact_anchor = Some(center_of(pos, size));
                        let _ = window.set_position(pos);
                    }
                }
            } else {
                window.set_min_size(Some(LogicalSize::new(780., 610.))).map_err(err)?;
                window.set_size(LogicalSize::new(1180., 820.)).map_err(err)?;
                state.pinned = false;
                state.compact_anchor = None;

                if let Some((pos,size)) = state.main_bounds {
                    window.set_size(size).map_err(err)?;
                    window.set_position(pos).map_err(err)?;
                } else { window.center().map_err(err)?; }
            }
            state.compact = compact;
            window.set_always_on_top(state.pinned).map_err(err)?;
        }
        "reveal-answer" | "reveal-sentence" | "reveal-detection" | "show-strip-meaning" | "hide-answer" if state.compact => {
            let height = match action.as_str() { "reveal-sentence" => 326., "reveal-answer" => 264., "reveal-detection" => 238., "show-strip-meaning" => strip_height.unwrap_or(68).clamp(68, 125) as f64, _ => 52. };
            let width = if matches!(action.as_str(), "hide-answer" | "show-strip-meaning") { 312. } else { 364. };
            window.set_resizable(true).map_err(err)?;
            let before = window.outer_position().ok().zip(window.outer_size().ok());
            window.set_size(LogicalSize::new(width, height)).map_err(err)?;
            if let Some((pos,size)) = before {
                if let Ok(scale) = window.scale_factor() {
                    let nx = pos.x.saturating_add(size.width as i32 - (width*scale).round() as i32);
                    let ny = pos.y.saturating_add(size.height as i32 - (height*scale).round() as i32);
                    let pos = PhysicalPosition::new(nx,ny);
                    let size = PhysicalSize::new((width*scale).round() as u32,(height*scale).round() as u32);
                    let target = keep_compact_visible!(window, pos, size, state);
                    let _ = window.set_position(target);
                }
            }
            window.set_resizable(false).map_err(err)?;
        }
        "toggle-pin" => {
            state.pinned = !state.pinned;
            window.set_always_on_top(state.pinned).map_err(err)?;
        }
        "hide" => window.hide().map_err(err)?,
        "drag" => window.start_dragging().map_err(err)?,
        "reveal-answer" | "reveal-sentence" | "reveal-detection" | "show-strip-meaning" | "hide-answer" => {}
        _ => return Err("未知的窗口操作".into()),
    }
    Ok(state.pinned)
}

fn prepare(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let dir = match std::env::var_os("WORDPAGE_COMMUNITY_DATA_DIR") {
        Some(dir) => std::path::PathBuf::from(dir),
        None => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&dir)?;
    let seed = dir.join("demo-v1.sqlite");
    Backend::ensure_demo(&seed).map_err(std::io::Error::other)?;
    let backend = Backend::new(seed, dir.join("desktop-state.db"))
        .map_err(std::io::Error::other)?;
    app.manage(Arc::new(backend));
    app.manage(Mutex::new(WindowMode::default()));
    let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    app.manage(LaunchToken(format!("{}:{ns}",std::process::id())));
    let show = MenuItem::with_id(app,"reveal","显示词页",true,None::<&str>)?;
    let hide = MenuItem::with_id(app,"hide","隐藏窗口",true,None::<&str>)?;
    let quit = MenuItem::with_id(app,"exit","退出",true,None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &quit])?;
    let label = [(Code::KeyJ,"Ctrl+Alt+J"),(Code::KeyK,"Ctrl+Alt+K"),(Code::KeyU,"Ctrl+Alt+U")].into_iter().find_map(|(code,name)| {
        let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
        app.global_shortcut().register(shortcut).ok().map(|_| name)
    }).unwrap_or("");
    app.manage(ShortcutLabel(label.into()));
    let tooltip = if label.is_empty() { "词页 · 点击显示或隐藏".into() } else { format!("词页 · {label}") };
    let mut tray = TrayIconBuilder::with_id("wordpage-tray")
        .menu(&menu).show_menu_on_left_click(false).tooltip(tooltip)
        .on_menu_event(|a,e| match e.id().as_ref() {
            "reveal" => reveal(a),
            "hide" => if let Some(w) = app_window(a) { let _ = w.hide(); },
            "exit" => a.exit(0),
            _ => {},
        })
        .on_tray_icon_event(|t,e| {
            if matches!(e,TrayIconEvent::Click{ button:MouseButton::Left,button_state:MouseButtonState::Up,..}) {
                toggle(t.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
    tray.build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app,_,_| reveal(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app,_,event| {
            if event.state() == ShortcutState::Pressed { toggle(app); }
        }).build())
        .setup(prepare)
        .invoke_handler(tauri::generate_handler![desktop_api, desktop_window, desktop_hotkey, desktop_run_id])
        .on_window_event(|window,event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                if let Some(shared) = window.try_state::<Mutex<WindowMode>>() {
                    if let Ok(mut state) = shared.try_lock() {
                        if state.compact {
                            if let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) {
                                let bounded = keep_compact_visible!(window, pos, size, state);
                                if bounded != pos { let _ = window.set_position(bounded); }
                            }
                        }
                    }
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("词页无法启动");
}

