pub mod config;
pub mod markdown;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use tauri::{Manager, PhysicalPosition, PhysicalSize};

/// Shared application state, owned by Tauri and accessed via `State`.
pub struct AppState {
    pub config: Mutex<config::Config>,
    pub initial_file: Mutex<Option<PathBuf>>,
    pub last_save: Mutex<Option<Instant>>,
}

/// Payload returned to the frontend by `get_rendered_html`.
#[derive(serde::Serialize)]
pub struct RenderPayload {
    pub html: String,
    pub title: String,
    pub error: Option<String>,
}

/// Open the requested file (or the one passed on the command line) and render it.
/// File-read failures are reported in `error` so the UI can show them in-window
/// instead of crashing.
#[tauri::command]
fn get_rendered_html(path: Option<String>, state: tauri::State<'_, AppState>) -> RenderPayload {
    let target: Option<PathBuf> = match path {
        Some(p) if !p.trim().is_empty() => Some(PathBuf::from(p)),
        _ => state.initial_file.lock().unwrap().clone(),
    };
    let Some(file) = target else {
        return RenderPayload {
            html: String::new(),
            title: "QuickMD".into(),
            error: None,
        };
    };
    match markdown::read_source(&file) {
        Ok(src) => {
            let title = file
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "QuickMD".into());
            // Remember the folder for the next Open dialog.
            if let Some(parent) = file.parent() {
                let dir = parent.to_string_lossy().into_owned();
                let mut cfg = state.config.lock().unwrap();
                if cfg.last_folder != dir {
                    cfg.last_folder = dir;
                    let _ = config::save(&config::config_path(), &cfg);
                }
            }
            RenderPayload {
                html: markdown::render(&src),
                title,
                error: None,
            }
        }
        Err(e) => RenderPayload {
            html: String::new(),
            title: "QuickMD".into(),
            error: Some(e),
        },
    }
}

/// Open the native file picker (starting in the last opened folder) and push
/// the chosen path to the frontend as a `quickmd://file-picked` event.
#[tauri::command]
fn pick_md_file(app: tauri::AppHandle, state: tauri::State<'_, AppState>) {
    use tauri_plugin_dialog::DialogExt;
    let dir = state.config.lock().unwrap().last_folder.clone();
    let mut builder = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown"])
        .set_title("Open Markdown");
    if !dir.is_empty() {
        builder = builder.set_directory(dir);
    }
    builder.pick_file(move |file| {
        let path = file
            .as_ref()
            .and_then(|f| f.as_path())
            .map(|p| p.to_string_lossy().into_owned());
        if let Some(p) = path {
            use tauri::Emitter;
            let _ = app.emit("quickmd://file-picked", p);
        }
    });
}

/// Return the persisted theme preference ("system" | "dark" | "light").
#[tauri::command]
fn get_theme(state: tauri::State<'_, AppState>) -> String {
    state.config.lock().unwrap().theme.as_str().to_string()
}

/// Update and persist the theme preference.
#[tauri::command]
fn set_theme(theme: String, state: tauri::State<'_, AppState>) {
    let mut cfg = state.config.lock().unwrap();
    cfg.theme = config::Theme::parse(&theme);
    let _ = config::save(&config::config_path(), &cfg);
}

/// Clamp a saved window position so the window stays on some monitor.
/// If the saved spot is off every screen (monitor changed / removed), re-center
/// on the primary monitor.
fn clamp_to_screen(window: &tauri::WebviewWindow, x: i32, y: i32) -> (i32, i32) {
    if let Ok(monitors) = window.available_monitors() {
        let on_screen = monitors.iter().any(|m| {
            let p = m.position();
            let s = m.size();
            x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
        });
        if !on_screen {
            if let Ok(Some(pm)) = window.primary_monitor() {
                let p = pm.position();
                let s = pm.size();
                let cx = p.x + (s.width as i32).saturating_sub(900) / 2;
                let cy = p.y + (s.height as i32).saturating_sub(700) / 2;
                return (cx, cy);
            }
            return (100, 100);
        }
    }
    (x, y)
}

/// Read the window's current geometry and write the whole config back to disk.
fn persist_window_state(handle: &tauri::AppHandle) {
    let Some(window) = handle.get_webview_window("main") else {
        return;
    };
    let Ok(pos) = window.outer_position() else {
        return;
    };
    // set_size() sets the INNER (client) size, so persist inner_size() to keep
    // the window the same size across restarts (outer_size would grow it each run).
    let Ok(size) = window.inner_size() else {
        return;
    };
    let Ok(maximized) = window.is_maximized() else {
        return;
    };
    let state = handle.state::<AppState>();
    let mut cfg = state.config.lock().unwrap();
    cfg.window.x = pos.x;
    cfg.window.y = pos.y;
    cfg.window.width = size.width;
    cfg.window.height = size.height;
    cfg.window.maximized = maximized;
    let _ = config::save(&config::config_path(), &cfg);
}

/// Register `.md` under HKCU\Software\Classes (per-user, no admin needed) so
/// the shell can open Markdown with QuickMD. Used by `mdview.exe --register`.
fn register_association(exe: &std::path::Path) -> Result<(), String> {
    let command = format!("\"{}\" \"%1\"", exe.to_string_lossy());
    let reg = |key: &str, value: &str| -> Result<(), String> {
        let out = std::process::Command::new("reg.exe")
            .args(["add", key, "/ve", "/d", value, "/f"])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "reg add {key}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    };
    reg(r"HKCU\Software\Classes\.md", "QuickMD.md")?;
    reg(r"HKCU\Software\Classes\QuickMD.md", "Markdown Document (QuickMD)")?;
    reg(
        r"HKCU\Software\Classes\QuickMD.md\shell\open\command",
        &command,
    )
}

pub fn run() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.iter().any(|a| a == "--register") {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("mdview.exe"));
        match register_association(&exe) {
            Ok(()) => println!("OK: .md association registered to {}", exe.display()),
            Err(e) => eprintln!("register failed: {e}"),
        }
        return;
    }
    let initial_file = args.get(1).cloned().map(PathBuf::from);
    let config_path = config::config_path();
    let cfg = config::load(&config_path);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            config: Mutex::new(cfg),
            initial_file: Mutex::new(initial_file),
            last_save: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            get_rendered_html,
            get_theme,
            set_theme,
            pick_md_file
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            if let Some(window) = handle.get_webview_window("main") {
                // Restore saved geometry (clamped back on-screen).
                let (x, y, w, h, maximized) = {
                    let st = handle.state::<AppState>();
                    let cfg = st.config.lock().unwrap();
                    (
                        cfg.window.x,
                        cfg.window.y,
                        cfg.window.width,
                        cfg.window.height,
                        cfg.window.maximized,
                    )
                };
                let (x, y) = clamp_to_screen(&window, x, y);
                let _ = window.set_position(PhysicalPosition::new(x, y));
                let _ = window.set_size(PhysicalSize::new(w, h));
                if maximized {
                    let _ = window.maximize();
                }

                // Persist geometry on move/resize (throttled) and on close.
                let h2 = handle.clone();
                window.on_window_event(move |event| {
                    let save = match event {
                        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                            let st = h2.state::<AppState>();
                            let mut last = st.last_save.lock().unwrap();
                            let now = Instant::now();
                            let due = last
                                .map(|t| now.duration_since(t).as_millis() >= 500)
                                .unwrap_or(true);
                            if due {
                                *last = Some(now);
                            }
                            due
                        }
                        tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
                            true
                        }
                        _ => false,
                    };
                    if save {
                        persist_window_state(&h2);
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}