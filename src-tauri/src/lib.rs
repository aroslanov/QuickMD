pub mod config;
pub mod markdown;

use regex::Regex;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize};

/// Shared application state, owned by Tauri and accessed via `State`.
pub struct AppState {
    pub config: Mutex<config::Config>,
    pub initial_file: Mutex<Option<PathBuf>>,
    /// Document currently rendered, so relative links resolve against its folder.
    pub current_file: Mutex<Option<PathBuf>>,
    pub last_save: Mutex<Option<Instant>>,
}

/// Payload returned to the frontend by `get_rendered_html`. `source` carries
/// the original Markdown (empty on error) for the raw view, "copy as Markdown"
/// and standalone export.
#[derive(serde::Serialize)]
pub struct RenderPayload {
    pub html: String,
    pub title: String,
    pub source: String,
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
            source: String::new(),
            error: None,
        };
    };
    if let Ok(src) = markdown::read_source(&file) {
        *state.current_file.lock().unwrap() = Some(file.clone());
        if src.len() > markdown::MAX_SOURCE_BYTES {
            return RenderPayload {
                html: String::new(),
                title: "QuickMD".into(),
                source: String::new(),
                error: Some(format!(
                    "document exceeds the {} MB rendering limit",
                    markdown::MAX_SOURCE_BYTES / (1024 * 1024)
                )),
            };
        }
        let (front_matter, body) = markdown::split_front_matter(&src);
        let mut cfg = state.config.lock().unwrap();
        // Remember the folder for the next Open dialog.
        if let Some(parent) = file.parent() {
            let dir = parent.to_string_lossy().into_owned();
            if cfg.last_folder != dir {
                cfg.last_folder = dir;
                let _ = config::save(&config::config_path(), &cfg);
            }
        }
        let allow_remote = cfg.allow_remote;
        drop(cfg);
        let title = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "QuickMD".into());
        let mut html = markdown::render(&body);
        html = markdown::sanitize(&markdown::prepare(&html));
        html = markdown::heading_ids(&html);
        html = rewrite_images(&html, file.parent(), allow_remote);
        if let Some(raw) = front_matter {
            html.insert_str(0, &markdown::front_matter_html(&raw));
        }
        return RenderPayload {
            html,
            title,
            source: src,
            error: None,
        };
    }
    let e = markdown::read_source(&file).unwrap_err();
    RenderPayload {
        html: String::new(),
        title: "QuickMD".into(),
        source: String::new(),
        error: Some(e),
    }
}

/// Gray box shown when an image is missing, out of scope, or remote-disabled.
const PLACEHOLDER_IMG: &str = "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='320' height='180'%3E%3Crect width='320' height='180' fill='%23808080' fill-opacity='0.15'/%3E%3C/svg%3E";

/// Resolve an image `src` from the document into a scoped `quickmd-asset://`
/// URL. Only paths inside the document's own directory are served; anything
/// else (traversal, symlinks out of the tree, absolute paths elsewhere,
/// remote URLs when disabled) becomes the placeholder.
fn rewrite_images(html: &str, doc_dir: Option<&std::path::Path>, allow_remote: bool) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"(<img\b[^>]*?\bsrc=")([^"]*)(")"#).unwrap());
    let doc_canon = doc_dir.and_then(|d| std::fs::canonicalize(d).ok());
    re.replace_all(html, |caps: &regex::Captures| {
        let src = &caps[2];
        let new = if src.starts_with("data:") {
            src.to_string()
        } else if src.starts_with("http://") || src.starts_with("https://") {
            if allow_remote {
                src.to_string()
            } else {
                PLACEHOLDER_IMG.to_string()
            }
        } else {
            match resolve_in_scope(src, doc_canon.as_deref()) {
                Some(p) => asset_url(&p),
                None => PLACEHOLDER_IMG.to_string(),
            }
        };
        format!("{}{}{}", &caps[1], new, &caps[3])
    })
    .into_owned()
}

fn resolve_in_scope(src: &str, doc_canon: Option<&std::path::Path>) -> Option<PathBuf> {
    let root = doc_canon?;
    let candidate = PathBuf::from(src);
    let joined = if candidate.is_absolute() {
        candidate
    } else {
        root.join(candidate)
    };
    let canon = std::fs::canonicalize(&joined).ok()?;
    // Component-wise prefix check: ../ escapes and symlinked trees out fail.
    if canon.starts_with(root) {
        Some(canon)
    } else {
        None
    }
}

fn asset_url(p: &std::path::Path) -> String {
    // canonicalize yields `\\?\`-prefixed backslash paths, which WebView2 cannot
    // route; URLs use forward slashes and no device prefix.
    let mut s = p.to_string_lossy().replace('\\', "/");
    for prefix in ["//?/", "//./"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    // Windows: wry routes custom protocols through an http workaround host
    // (http://<scheme>.localhost/...), which WebView2's resource filter matches;
    // other platforms serve the scheme URL directly.
    #[cfg(target_os = "windows")]
    let mut url = String::from("http://quickmd-asset.localhost/");
    #[cfg(not(target_os = "windows"))]
    let mut url = String::from("quickmd-asset://localhost/");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-') {
            url.push(b as char);
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    url
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("apng") => "image/apng",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("mp3") | Some("mp4") | Some("wav") | Some("ogg") | Some("webm") => {
            "audio/mpeg"
        }
        _ => "application/octet-stream",
    }
}

/// Run the native Markdown picker (starting in the last opened folder);
/// `on_pick` receives the chosen path string.
fn md_picker(
    app: tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    on_pick: impl Fn(String) + Send + 'static,
) {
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
        if let Some(p) = file
            .as_ref()
            .and_then(|f| f.as_path())
            .map(|p| p.to_string_lossy().into_owned())
        {
            on_pick(p);
        }
    });
}

/// Open the native file picker and push the chosen path to the frontend as a
/// `quickmd://file-picked` event (same window renders it).
#[tauri::command]
fn pick_md_file(app: tauri::AppHandle, state: tauri::State<'_, AppState>) {
    md_picker(app.clone(), &state, move |p| {
        use tauri::Emitter;
        let _ = app.emit("quickmd://file-picked", p);
    });
}

/// Open the native file picker; the chosen document opens in a separate
/// QuickMD process so this window keeps its place.
#[tauri::command]
fn open_dialog_new_instance(app: tauri::AppHandle, state: tauri::State<'_, AppState>) {
    md_picker(app.clone(), &state, |p| {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("mdview.exe"));
        let _ = std::process::Command::new(exe).arg(p).spawn();
    });
}

/// Read a document-local asset (image etc.) for standalone HTML export.
/// Scoped to the current document's folder — the same boundary the
/// `quickmd-asset` protocol enforces — so a hostile document cannot use the
/// export path to read arbitrary files.
#[tauri::command]
fn read_asset(path: String, state: tauri::State<'_, AppState>) -> Result<AssetData, String> {
    let doc = state.current_file.lock().unwrap().clone();
    let Some(dir) = doc.as_deref().and_then(|d| d.parent()) else {
        return Err("no document open".into());
    };
    let canon = resolve_scoped_asset(&path, dir)?;
    let bytes = std::fs::read(&canon).map_err(|e| e.to_string())?;
    Ok(AssetData {
        mime: mime_for(&canon).to_string(),
        bytes,
    })
}

#[derive(serde::Serialize)]
struct AssetData {
    mime: String,
    bytes: Vec<u8>,
}

/// Canonicalized asset path, refused unless it stays inside the document's
/// folder (same boundary as the `quickmd-asset` protocol).
fn resolve_scoped_asset(path: &str, doc_dir: &std::path::Path) -> Result<PathBuf, String> {
    let canon = std::fs::canonicalize(PathBuf::from(path)).map_err(|e| e.to_string())?;
    let dir_canon = std::fs::canonicalize(doc_dir).map_err(|e| e.to_string())?;
    if !canon.starts_with(&dir_canon) {
        return Err("path outside the document folder".into());
    }
    Ok(canon)
}

/// Open an external link in the system browser (frontend intercepts anchor
/// clicks; http/https/mailto only, never arbitrary protocols).
#[tauri::command]
fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !(url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("mailto:"))
    {
        return Err("only http(s) and mailto links can open externally".into());
    }
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

/// Classify an embedded link href. Returns the local path for file links
/// (relative to `base`, the current document's folder) or `None` for fragments
/// and anything with a non-file scheme (javascript:, data:, vbscript:, …).
/// A single letter followed by `:` is a Windows drive, not a scheme.
fn resolve_local(href: &str, base: Option<&std::path::Path>) -> Option<PathBuf> {
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    if let Some(rest) = href.strip_prefix("file://") {
        let mut decoded = percent_encoding::percent_decode_str(rest)
            .decode_utf8_lossy()
            .into_owned();
        // file:///C:/x decodes to "/C:/x": drop the leading slash before a
        // drive letter so the path is drive-absolute.
        let b = decoded.as_bytes();
        if b.len() >= 3 && b[0] == b'/' && b[2] == b':' && b[1].is_ascii_alphabetic() {
            decoded.remove(0);
        }
        return Some(PathBuf::from(decoded));
    }
    let b = href.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return Some(PathBuf::from(href)); // C:\… or C:/…
    }
    if let Some((scheme, _)) = href.split_once(':') {
        let looks_like_scheme = scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.');
        if looks_like_scheme {
            return None;
        }
    }
    let cand = PathBuf::from(href);
    if cand.is_absolute() {
        Some(cand)
    } else {
        Some(base?.join(cand))
    }
}

/// Open an embedded link with the OS default handler (user-initiated click
/// only): http(s)/mailto go to the browser, local paths to whatever the shell
/// associates with them. The webview itself never navigates.
#[tauri::command]
fn open_link(app: tauri::AppHandle, state: tauri::State<'_, AppState>, href: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:") {
        return app
            .opener()
            .open_url(href, None::<String>)
            .map_err(|e| e.to_string());
    }
    let base = state.current_file.lock().unwrap().clone();
    let path = resolve_local(&href, base.as_deref()).ok_or_else(|| "unsupported link".to_string())?;
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<String>)
        .map_err(|e| e.to_string())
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
        .plugin(tauri_plugin_opener::init())
        // Serve document-local images from a scoped custom protocol. URLs are
        // only ever produced by `rewrite_images` after the scope check; the
        // sanitizer strips foreign `quickmd-asset:` srcs from hostile markup.
        .register_asynchronous_uri_scheme_protocol(
            "quickmd-asset",
            |_ctx, request, responder| {
                let rest = request.uri().path().trim_start_matches('/');
                let decoded = percent_encoding::percent_decode_str(rest)
                    .decode_utf8_lossy()
                    .into_owned();
                let path = PathBuf::from(decoded);
                let response = match std::fs::read(&path) {
                    Ok(bytes) => tauri::http::Response::builder()
                        .status(200)
                        .header("Content-Type", mime_for(&path))
                        .body(bytes)
                        .unwrap(),
                    Err(_) => tauri::http::Response::builder()
                        .status(404)
                        .body(Vec::new())
                        .unwrap(),
                };
                responder.respond(response);
            },
        )
        .manage(AppState {
            config: Mutex::new(cfg),
            initial_file: Mutex::new(initial_file),
            current_file: Mutex::new(None),
            last_save: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            get_rendered_html,
            get_theme,
            set_theme,
            pick_md_file,
            open_dialog_new_instance,
            open_external,
            open_link,
            read_asset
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

                // Live reload: poll the open document's mtime (cheap, no
                // watcher dependency); on change notify the frontend, which
                // re-renders and restores the scroll position.
                let hw = handle.clone();
                std::thread::spawn(move || {
                    let mut last: Option<(PathBuf, std::time::SystemTime)> = None;
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(800));
                        let cur = hw
                            .state::<AppState>()
                            .current_file
                            .lock()
                            .unwrap()
                            .clone();
                        let Some(file) = cur else { continue };
                        let Ok(mtime) =
                            std::fs::metadata(&file).and_then(|m| m.modified())
                        else {
                            continue;
                        };
                        match &last {
                            // Different file: the frontend opened it itself and
                            // already rendered — just re-arm the watcher.
                            Some((prev, _)) if *prev != file => {
                                last = Some((file, mtime));
                            }
                            // Same file, first sighting: nothing changed yet.
                            None => last = Some((file, mtime)),
                            Some((_, prev_mtime)) if *prev_mtime == mtime => {}
                            Some(_) => {
                                let _ = hw.emit_to("main", "md-changed", ());
                                last = Some((file, mtime));
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_images_scopes_and_gates() {
        let dir = std::env::temp_dir().join("quickmd_img_scope");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("pic.png"), b"x").unwrap();
        let outside = std::env::temp_dir().join("quickmd_img_outside");
        let _ = std::fs::create_dir_all(&outside);
        std::fs::write(outside.join("secret.png"), b"x").unwrap();

        let html = "<img src=\"pic.png\"><img src=\"../quickmd_img_outside/secret.png\">\
                    <img src=\"https://x/y.png\"><img src=\"data:image/png;base64,AA\">";
        let local = rewrite_images(html, Some(&dir), false);
        // Windows serves scoped assets via wry's http workaround host.
        assert!(local.contains("quickmd-asset"), "scoped image not rewritten");
        assert!(!local.contains("quickmd_img_outside"), "traversal escaped scope");
        assert!(local.contains(PLACEHOLDER_IMG), "remote not gated");
        assert!(local.contains("data:image/png;base64,AA"), "data uri dropped");
        let remote = rewrite_images(html, Some(&dir), true);
        assert!(remote.contains("https://x/y.png"), "remote not passed when enabled");
    }

    #[test]
    fn resolve_local_classifies_links() {
        let base = Some(PathBuf::from("C:\\docs\\notes"));
        // relative joins against the document folder
        assert_eq!(
            resolve_local("other.md", base.as_deref()),
            Some(PathBuf::from("C:\\docs\\notes\\other.md"))
        );
        assert_eq!(
            resolve_local("img/pic.png", base.as_deref()),
            Some(PathBuf::from("C:\\docs\\notes\\img\\pic.png"))
        );
        // windows drive-absolute paths are paths, not schemes
        assert_eq!(
            resolve_local("D:\\other.md", base.as_deref()),
            Some(PathBuf::from("D:\\other.md"))
        );
        // file:// decodes
        assert_eq!(
            resolve_local("file:///C:/a%20b.md", base.as_deref()),
            Some(PathBuf::from("C:/a b.md"))
        );
        // fragments and non-file schemes never open
        assert_eq!(resolve_local("#fn-1", base.as_deref()), None);
        assert_eq!(resolve_local("javascript:alert(1)", base.as_deref()), None);
        assert_eq!(resolve_local("data:text/html,x", base.as_deref()), None);
        // relative without a base is unresolvable
        assert_eq!(resolve_local("other.md", None), None);
    }

    #[test]
    fn read_asset_is_scoped_to_the_document_folder() {
        let dir = std::env::temp_dir().join("quickmd_asset_scope");
        let _ = std::fs::create_dir_all(dir.join("sub"));
        std::fs::write(dir.join("sub").join("ok.png"), b"x").unwrap();
        let target = dir.join("sub").join("ok.png");
        let inside = resolve_scoped_asset(&target.to_string_lossy(), &dir);
        assert!(inside.is_ok(), "{inside:?} target={:?}", target);
        let outside = std::env::temp_dir().join("quickmd_asset_outside");
        let _ = std::fs::create_dir_all(&outside);
        std::fs::write(outside.join("secret.png"), b"x").unwrap();
        let err = resolve_scoped_asset(
            &outside.join("secret.png").to_string_lossy(),
            &dir,
        )
        .unwrap_err();
        assert!(err.contains("outside"), "{err}");
        // traversal out of the tree is refused too
        let trav = resolve_scoped_asset(
            &dir.join("..").join("quickmd_asset_outside").join("secret.png").to_string_lossy(),
            &dir,
        );
        assert!(trav.is_err(), "{trav:?}");
    }

    #[test]
    fn asset_url_round_trips_unicode_and_spaces() {
        let p = PathBuf::from("C:\\Users\\user\\my notes 中文 é.png");
        let url = asset_url(&p);
        let rest = url
            .trim_start_matches("http://quickmd-asset.localhost/")
            .trim_start_matches("quickmd-asset://localhost/");
        let decoded = percent_encoding::percent_decode_str(rest)
            .decode_utf8_lossy()
            .into_owned();
        assert_eq!(decoded, "C:/Users/user/my notes 中文 é.png");
    }
}