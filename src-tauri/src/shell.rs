//! Windows 11 integration of the frameless main window: the Mica background,
//! system-rounded corners, the snap layout flyout on the page-drawn maximize
//! button, and the accent color. Everywhere else these report "not here" and
//! the page draws its own (black, CSS-rounded) window.

use tauri::WebviewWindow;

/// The first Windows 11 build.
#[cfg(windows)]
const WINDOWS_11: u32 = 22000;

#[cfg(windows)]
fn is_windows_11() -> bool {
    // The registry, not GetVersionEx, which answers by the app's manifest.
    windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"))
        .ok()
        .and_then(|build| build.parse::<u32>().ok())
        .is_some_and(|build| build >= WINDOWS_11)
}

/// Turn Mica on or off behind `window`. `false` where Mica does not exist, so
/// the page keeps its opaque background.
///
/// `appearance` is "light", "dark" or "system". It becomes the window's theme,
/// which colors Mica and sets the WebView's `prefers-color-scheme`. "system"
/// leaves the theme unset, so the window follows Windows. Black is always dark.
#[tauri::command]
pub fn set_window_material(window: WebviewWindow, mica: bool, appearance: String) -> bool {
    #[cfg(windows)]
    {
        use tauri::window::{Effect, EffectsBuilder};
        use tauri::Theme;
        if !is_windows_11() {
            return false;
        }
        let theme = match appearance.as_str() {
            _ if !mica => Some(Theme::Dark),
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        };
        if let Err(e) = window.set_theme(theme) {
            tracing::warn!("could not set the window theme: {e}");
        }
        // Plain Mica takes its light or dark from the window theme.
        let effects = mica.then(|| EffectsBuilder::new().effect(Effect::Mica).build());
        match window.set_effects(effects) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("could not set the window material: {e}");
                false
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, mica, appearance);
        false
    }
}

/// The accent color set in Windows, as `#rrggbb`.
#[tauri::command]
pub fn get_system_accent() -> Option<String> {
    #[cfg(windows)]
    {
        windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\DWM")
            .and_then(|key| key.get_u32("AccentColor"))
            .ok()
            .map(abgr_to_hex)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// DWM stores the accent as `0xAABBGGRR`.
#[cfg_attr(not(windows), allow(dead_code))]
fn abgr_to_hex(value: u32) -> String {
    let [r, g, b, _] = value.to_le_bytes();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Round the main window's corners the system's way and add the snap layout
/// flyout. Call once, on the main thread. A failure only loses the feature.
#[cfg(windows)]
pub fn setup(window: &WebviewWindow) {
    if !is_windows_11() {
        return;
    }
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    round_corners(hwnd.0.cast());
    snap::install(window, hwnd.0.cast());
}

#[cfg(windows)]
fn round_corners(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    let preference = DWMWCP_ROUND;
    // SAFETY: a live window handle, and a value of the size passed.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            std::ptr::from_ref(&preference).cast(),
            std::mem::size_of_val(&preference) as u32,
        );
    }
}

/// Keep the snap overlay over the maximize button; call on resize and scale
/// changes of the main window.
#[cfg(windows)]
pub fn reposition(window: &tauri::Window) {
    if let Ok(hwnd) = window.hwnd() {
        let fullscreen = window.is_fullscreen().unwrap_or(false);
        snap::place(hwnd.0.cast(), fullscreen);
    }
}

/// Windows offers snap layouts only when a window answers the hit test over a
/// point with "maximize button". The WebView covers the client area and never
/// does, so an invisible native child window sits over the page's button and
/// answers for it. It takes the mouse there, so it tells the page about hover
/// and performs the click itself. The sizes match TitleBar.svelte.
#[cfg(windows)]
mod snap {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::OnceLock;

    use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ValidateRect;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GetClientRect, RegisterClassExW, SetWindowPos,
        HTMAXBUTTON, HWND_TOP, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_ERASEBKGND,
        WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE,
        WM_NCMOUSEMOVE, WM_PAINT, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
        WS_EX_NOREDIRECTIONBITMAP, WS_VISIBLE,
    };

    const BUTTON_WIDTH: i32 = 46;
    const BUTTON_HEIGHT: i32 = 32;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static OVERLAY: AtomicIsize = AtomicIsize::new(0);
    static HOVERING: AtomicBool = AtomicBool::new(false);
    /// The button went down on the overlay: only then does releasing count.
    static PRESSED: AtomicBool = AtomicBool::new(false);

    pub fn install(window: &WebviewWindow, parent: HWND) {
        if APP.set(window.app_handle().clone()).is_err() {
            return;
        }
        let class: Vec<u16> = "SonaruneSnapButton\0".encode_utf16().collect();
        // SAFETY: the class name outlives both calls, the window procedure has
        // the required signature, and `parent` is this thread's live window.
        let overlay = unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let mut definition: WNDCLASSEXW = std::mem::zeroed();
            definition.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            definition.lpfnWndProc = Some(procedure);
            definition.hInstance = instance;
            definition.lpszClassName = class.as_ptr();
            RegisterClassExW(&definition);
            // No redirection bitmap: it has nothing to draw with, so the
            // page's own button stays visible underneath.
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                class.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                parent,
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        if overlay.is_null() {
            tracing::warn!("no snap layouts: the overlay window could not be created");
            return;
        }
        OVERLAY.store(overlay as isize, Ordering::Release);
        place(parent, false);
    }

    pub fn place(parent: HWND, fullscreen: bool) {
        let overlay = OVERLAY.load(Ordering::Acquire) as HWND;
        if overlay.is_null() {
            return;
        }
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: both handles are live windows of this thread.
        unsafe {
            if GetClientRect(parent, &mut client) == 0 {
                return;
            }
            let dpi = GetDpiForWindow(parent).max(96) as i32;
            let width = BUTTON_WIDTH * dpi / 96;
            let height = BUTTON_HEIGHT * dpi / 96;
            // Second button from the right. On top, above the WebView.
            let visibility = if fullscreen {
                SWP_HIDEWINDOW
            } else {
                SWP_SHOWWINDOW
            };
            SetWindowPos(
                overlay,
                HWND_TOP,
                client.right - 2 * width,
                0,
                width,
                height,
                SWP_NOACTIVATE | visibility,
            );
        }
    }

    fn hover(hovering: bool) {
        if HOVERING.swap(hovering, Ordering::AcqRel) == hovering {
            return;
        }
        if let Some(app) = APP.get() {
            let _ = app.emit_to("main", "snap:hover", hovering);
        }
    }

    fn toggle_maximize() {
        let Some(window) = APP.get().and_then(|app| app.get_webview_window("main")) else {
            return;
        };
        let result = if window.is_maximized().unwrap_or(false) {
            window.unmaximize()
        } else {
            window.maximize()
        };
        if let Err(e) = result {
            tracing::warn!("maximize button: {e}");
        }
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_NCHITTEST => HTMAXBUTTON as LRESULT,
            WM_NCMOUSEMOVE => {
                hover(true);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: a complete structure for this window.
                unsafe { TrackMouseEvent(&mut track) };
                // Passed on: the flyout follows from it.
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
            WM_NCMOUSELEAVE => {
                hover(false);
                PRESSED.store(false, Ordering::Release);
                0
            }
            // Handled here, or Windows would draw its own old-style button.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                PRESSED.store(true, Ordering::Release);
                0
            }
            WM_NCLBUTTONUP => {
                if PRESSED.swap(false, Ordering::AcqRel) {
                    toggle_maximize();
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                // SAFETY: this window; marks it drawn without drawing.
                unsafe { ValidateRect(hwnd, std::ptr::null()) };
                0
            }
            // SAFETY: the arguments Windows passed in.
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::abgr_to_hex;

    #[test]
    fn the_accent_is_read_blue_green_red() {
        assert_eq!(abgr_to_hex(0xffd4_7800), "#0078d4");
    }
}
