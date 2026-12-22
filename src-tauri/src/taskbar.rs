//! The Windows taskbar button: playback progress drawn over the icon, and
//! Previous / Play-Pause / Next under its hover preview. The media overlay
//! (volume flyout, lock screen, media keys) is separate: player/mod.rs, SMTC.
//! Elsewhere this does nothing.

// The model is shared and tested everywhere; only Windows draws it.
#![cfg_attr(not(windows), allow(dead_code))]

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::AppHandle;

use crate::player::{PlaybackStatus, PlayerState};

/// The progress bar's full scale.
const SCALE: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Progress {
    #[default]
    Hidden,
    /// Green.
    Playing(u64),
    /// Yellow.
    Paused(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct View {
    progress: Progress,
    /// The middle button shows Pause.
    playing: bool,
    has_queue: bool,
}

fn view(state: &PlayerState) -> View {
    // A load that arrives paused offers Play, like the window's transport.
    let playing = state.status == PlaybackStatus::Playing
        || (state.status == PlaybackStatus::Loading && !state.pending_pause);
    let progress = if state.status == PlaybackStatus::Idle || state.duration_ms == 0 {
        Progress::Hidden
    } else {
        let done = state.position_ms.min(state.duration_ms) * SCALE / state.duration_ms;
        if playing {
            Progress::Playing(done)
        } else {
            Progress::Paused(done)
        }
    };
    View {
        progress,
        playing,
        has_queue: state.queue_len > 0,
    }
}

/// What the main thread was last asked to show, so a tick that changes nothing
/// posts nothing.
static SENT: Mutex<Option<View>> = Mutex::new(None);

/// Follow the player. Called from the player thread.
pub fn update(app: &AppHandle, state: &PlayerState) {
    let next = view(state);
    let mut sent = SENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if sent.replace(next) == Some(next) {
        return;
    }
    drop(sent);
    #[cfg(windows)]
    {
        let _ = app.run_on_main_thread(move || windows_impl::show(next));
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// The current track's cover in the disk cache, if it is there. Called from
/// the player thread.
pub fn set_cover(app: &AppHandle, cover: Option<PathBuf>) {
    #[cfg(windows)]
    {
        let _ = app.run_on_main_thread(move || windows_impl::set_cover(cover));
    }
    #[cfg(not(windows))]
    let _ = (app, cover);
}

/// Show the album cover as the taskbar preview instead of the window.
#[tauri::command]
pub fn set_taskbar_cover(app: AppHandle, enabled: bool) {
    #[cfg(windows)]
    {
        let _ = app.run_on_main_thread(move || windows_impl::set_cover_preview(enabled));
    }
    #[cfg(not(windows))]
    let _ = (app, enabled);
}

/// `width`×`height` shrunk or grown to fit the box, keeping its shape.
fn fit(width: u32, height: u32, max_width: u32, max_height: u32) -> (u32, u32) {
    let (w, h) = (u64::from(width.max(1)), u64::from(height.max(1)));
    let (mw, mh) = (u64::from(max_width), u64::from(max_height));
    let (fw, fh) = if w * mh > h * mw {
        (mw, h * mw / w)
    } else {
        (w * mh / h, mh)
    };
    (fw.max(1) as u32, fh.max(1) as u32)
}

/// Button tooltips in the UI's language: previous, play, pause, next.
pub fn set_labels(app: &AppHandle, labels: [String; 4]) {
    #[cfg(windows)]
    {
        let _ = app.run_on_main_thread(move || windows_impl::set_labels(labels));
    }
    #[cfg(not(windows))]
    let _ = (app, labels);
}

/// Call once, on the main thread.
#[cfg(windows)]
pub fn setup(window: &tauri::WebviewWindow) {
    windows_impl::install(window);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Previous,
    Play,
    Pause,
    Next,
}

/// The glyph as `size`×`size` BGRA pixels with soft edges.
fn draw(glyph: Glyph, size: usize, dark_ink: bool) -> Vec<u8> {
    /// Sample points per pixel and axis.
    const SAMPLES: usize = 4;
    // A right-pointing triangle with its flat side at `left` and tip at `tip`.
    let triangle = |x: f32, y: f32, left: f32, tip: f32| {
        x >= left && x <= tip && (y - 0.5).abs() <= 0.35 * (tip - x) / (tip - left)
    };
    let bar =
        |x: f32, y: f32, from: f32, to: f32| x >= from && x <= to && (0.15..=0.85).contains(&y);
    let inside = |x: f32, y: f32| match glyph {
        Glyph::Play => triangle(x, y, 0.22, 0.86),
        Glyph::Pause => bar(x, y, 0.22, 0.42) || bar(x, y, 0.58, 0.78),
        Glyph::Next => triangle(x, y, 0.14, 0.68) || bar(x, y, 0.70, 0.86),
        // Next, mirrored.
        Glyph::Previous => triangle(1.0 - x, y, 0.14, 0.68) || bar(1.0 - x, y, 0.70, 0.86),
    };
    let ink = if dark_ink { 0 } else { 255 };
    let mut pixels = Vec::with_capacity(size * size * 4);
    for row in 0..size {
        for column in 0..size {
            let hits = (0..SAMPLES * SAMPLES)
                .filter(|i| {
                    let at = |p: usize, s: usize| {
                        (p as f32 + (s as f32 + 0.5) / SAMPLES as f32) / size as f32
                    };
                    inside(at(column, i % SAMPLES), at(row, i / SAMPLES))
                })
                .count();
            let alpha = (hits * 255 / (SAMPLES * SAMPLES)) as u8;
            pixels.extend_from_slice(&[ink, ink, ink, alpha]);
        }
    }
    pixels
}

#[cfg(windows)]
mod windows_impl {
    use std::cell::RefCell;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use tauri::{AppHandle, Manager, WebviewWindow};
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{E_FAIL, GENERIC_READ, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmInvalidateIconicBitmaps, DwmSetIconicLivePreviewBitmap, DwmSetIconicThumbnail,
        DwmSetWindowAttribute, DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_HAS_ICONIC_BITMAP,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TaskbarList,
        TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED,
        THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, DestroyIcon, GetClientRect, RegisterWindowMessageW, HICON, SM_CXSMICON,
        WM_COMMAND, WM_DWMSENDICONICLIVEPREVIEWBITMAP, WM_DWMSENDICONICTHUMBNAIL, WM_NCDESTROY,
        WM_SETTINGCHANGE,
    };

    use super::{draw, fit, Glyph, Progress, View, SCALE};
    use crate::player::PlayerCommand;
    use crate::AppState;

    /// PW_CLIENTONLY with PW_RENDERFULLCONTENT, without which the WebView is
    /// left out.
    const PRINT_CLIENT_AND_WEBVIEW: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(3);
    const SUBCLASS_ID: usize = 0x534E_5442;
    const PREVIOUS: u32 = 1;
    const PLAY_PAUSE: u32 = 2;
    const NEXT: u32 = 3;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static BUTTON_CREATED: OnceLock<u32> = OnceLock::new();

    pub struct Taskbar {
        hwnd: HWND,
        list: ITaskbarList3,
        /// Previous, play, pause, next.
        icons: [HICON; 4],
        labels: [String; 4],
        view: View,
        /// The buttons exist on the current taskbar button.
        added: bool,
        cover: Option<PathBuf>,
        /// The user wants the cover as the preview.
        cover_preview: bool,
    }

    // Everything here runs on the main thread. The borrow is never held across
    // a call into the shell: such a call can pump messages back into
    // `procedure`.
    // Clippy asks for `const` on the windows-gnu target although it is there.
    #[allow(clippy::missing_const_for_thread_local)]
    mod storage {
        use super::{RefCell, Taskbar};
        thread_local! {
            pub static TASKBAR: RefCell<Option<Taskbar>> = const { RefCell::new(None) };
        }
    }
    use storage::TASKBAR;

    pub fn install(window: &WebviewWindow) {
        let Ok(handle) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(handle.0.cast());
        let _ = APP.set(window.app_handle().clone());
        // SAFETY: COM is initialised on the main thread by the windowing layer,
        // and `hwnd` is this thread's live window.
        unsafe {
            let list: ITaskbarList3 =
                match CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) {
                    Ok(list) => list,
                    Err(e) => {
                        tracing::warn!("no taskbar progress or buttons: {e}");
                        return;
                    }
                };
            if let Err(e) = list.HrInit() {
                tracing::warn!("no taskbar progress or buttons: {e}");
                return;
            }
            // Sent when the taskbar button appears: at start, after the window
            // returns from the tray, and after Explorer restarts.
            let _ = BUTTON_CREATED.set(RegisterWindowMessageW(w!("TaskbarButtonCreated")));
            TASKBAR.set(Some(Taskbar {
                hwnd,
                list,
                icons: icons(hwnd),
                labels: ["⏮".into(), "▶".into(), "⏸".into(), "⏭".into()],
                view: View::default(),
                added: false,
                cover: None,
                cover_preview: false,
            }));
            if !SetWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID, 0).as_bool() {
                tracing::warn!("taskbar buttons will not respond");
            }
        }
        apply();
    }

    pub fn show(view: View) {
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.view = view;
            }
        });
        apply();
    }

    pub fn set_cover(cover: Option<PathBuf>) {
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.cover = cover;
            }
        });
        refresh_preview();
    }

    pub fn set_cover_preview(enabled: bool) {
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.cover_preview = enabled;
            }
        });
        refresh_preview();
    }

    fn preview() -> Option<(HWND, Option<PathBuf>)> {
        TASKBAR.with_borrow(|taskbar| {
            let t = taskbar.as_ref()?;
            Some((t.hwnd, t.cover.clone().filter(|_| t.cover_preview)))
        })
    }

    /// Ask the desktop compositor to take its preview from us, or to go back to
    /// picturing the window.
    fn iconic(hwnd: HWND, on: bool) {
        let value = BOOL::from(on);
        for attribute in [DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_HAS_ICONIC_BITMAP] {
            // SAFETY: a live window, and a value of the size passed.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    attribute,
                    std::ptr::from_ref(&value).cast(),
                    std::mem::size_of_val(&value) as u32,
                )
            };
        }
    }

    fn refresh_preview() {
        let Some((hwnd, cover)) = preview() else {
            return;
        };
        iconic(hwnd, cover.is_some());
        // SAFETY: a live window. Drops the pictures the compositor cached.
        let _ = unsafe { DwmInvalidateIconicBitmaps(hwnd) };
    }

    /// A top-down 32-bit bitmap for `draw` to fill.
    fn bitmap(width: u32, height: u32, draw: impl FnOnce(HBITMAP, &mut [u8])) -> Option<HBITMAP> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: a complete header; `bits` receives the pixel memory.
        let handle = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) };
        let handle = handle.ok()?;
        if bits.is_null() {
            return None;
        }
        // SAFETY: 4 bytes a pixel, owned by the bitmap, which outlives this.
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(bits.cast::<u8>(), (width * height * 4) as usize)
        };
        draw(handle, pixels);
        Some(handle)
    }

    fn cover_bitmap(
        path: &Path,
        max_width: u32,
        max_height: u32,
    ) -> windows::core::Result<HBITMAP> {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: COM is initialised on this thread; `name` is terminated and
        // the buffer matches the size and stride given.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let frame = factory
                .CreateDecoderFromFilename(
                    PCWSTR(name.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
                .GetFrame(0)?;
            let (mut width, mut height) = (0, 0);
            frame.GetSize(&mut width, &mut height)?;
            let (width, height) = fit(width, height, max_width, max_height);
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&frame, width, height, WICBitmapInterpolationModeFant)?;
            let converter = factory.CreateFormatConverter()?;
            converter.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut copied = Ok(());
            let handle = bitmap(width, height, |_, pixels| {
                copied = converter.CopyPixels(std::ptr::null(), width * 4, pixels);
            })
            .ok_or_else(|| windows::core::Error::from(E_FAIL))?;
            if let Err(e) = copied {
                let _ = DeleteObject(handle.into());
                return Err(e);
            }
            Ok(handle)
        }
    }

    fn send_thumbnail(max_width: u32, max_height: u32) {
        let Some((hwnd, Some(cover))) = preview() else {
            return;
        };
        match cover_bitmap(&cover, max_width, max_height) {
            // SAFETY: a live window and bitmap; the compositor copies it.
            Ok(handle) => unsafe {
                if let Err(e) = DwmSetIconicThumbnail(hwnd, handle, 0) {
                    tracing::debug!("taskbar cover: {e}");
                }
                let _ = DeleteObject(handle.into());
            },
            Err(e) => {
                // Better the window's picture than an empty box.
                tracing::debug!("taskbar cover not readable: {e}");
                iconic(hwnd, false);
            }
        }
    }

    /// The full-size picture shown while the pointer rests on the preview:
    /// still the window, which we now have to supply ourselves.
    fn send_live_preview() {
        let Some((hwnd, Some(cover))) = preview() else {
            return;
        };
        let mut client = RECT::default();
        // SAFETY: a live window.
        if unsafe { GetClientRect(hwnd, &mut client) }.is_err() {
            return;
        }
        let (width, height) = (client.right.max(0) as u32, client.bottom.max(0) as u32);
        let handle = if width == 0 || height == 0 {
            // Minimized: there is no window to picture.
            cover_bitmap(&cover, 480, 480).ok()
        } else {
            bitmap(width, height, |handle, pixels| {
                // SAFETY: a memory context holding our bitmap while the window
                // draws into it, released before returning.
                unsafe {
                    let context = CreateCompatibleDC(None);
                    let previous = SelectObject(context, handle.into());
                    let _ = PrintWindow(hwnd, context, PRINT_CLIENT_AND_WEBVIEW);
                    SelectObject(context, previous);
                    let _ = DeleteDC(context);
                }
                let (pixels, _) = pixels.as_chunks_mut::<4>();
                for pixel in pixels {
                    pixel[3] = 255;
                }
            })
        };
        if let Some(handle) = handle {
            // SAFETY: a live window and bitmap; the compositor copies it.
            unsafe {
                let _ = DwmSetIconicLivePreviewBitmap(hwnd, handle, None, 0);
                let _ = DeleteObject(handle.into());
            }
        }
    }

    pub fn set_labels(labels: [String; 4]) {
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.labels = labels;
            }
        });
        apply();
    }

    fn button(id: u32, icon: HICON, label: &str, enabled: bool) -> THUMBBUTTON {
        let mut tip = [0u16; 260];
        // The last unit stays 0.
        for (to, from) in tip.iter_mut().take(259).zip(label.encode_utf16()) {
            *to = from;
        }
        THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: id,
            hIcon: icon,
            szTip: tip,
            dwFlags: if enabled { THBF_ENABLED } else { THBF_DISABLED },
            ..Default::default()
        }
    }

    /// Put the stored view on the taskbar button.
    fn apply() {
        let Some((hwnd, list, view, added, buttons)) = TASKBAR.with_borrow(|taskbar| {
            let t = taskbar.as_ref()?;
            let middle = if t.view.playing { 2 } else { 1 };
            let on = t.view.has_queue;
            let buttons = [
                button(PREVIOUS, t.icons[0], &t.labels[0], on),
                button(PLAY_PAUSE, t.icons[middle], &t.labels[middle], on),
                button(NEXT, t.icons[3], &t.labels[3], on),
            ];
            Some((t.hwnd, t.list.clone(), t.view, t.added, buttons))
        }) else {
            return;
        };
        // SAFETY: a live window of this thread and complete structures. The
        // calls fail while there is no taskbar button (window in the tray).
        let added = unsafe {
            match view.progress {
                Progress::Hidden => {
                    let _ = list.SetProgressState(hwnd, TBPF_NOPROGRESS);
                }
                Progress::Playing(done) => {
                    let _ = list.SetProgressState(hwnd, TBPF_NORMAL);
                    let _ = list.SetProgressValue(hwnd, done, SCALE);
                }
                Progress::Paused(done) => {
                    let _ = list.SetProgressValue(hwnd, done, SCALE);
                    let _ = list.SetProgressState(hwnd, TBPF_PAUSED);
                }
            }
            if added {
                list.ThumbBarUpdateButtons(hwnd, &buttons).is_ok()
            } else {
                // Buttons can be added once per taskbar button; if this one
                // has them already, updating succeeds instead.
                list.ThumbBarAddButtons(hwnd, &buttons).is_ok()
                    || list.ThumbBarUpdateButtons(hwnd, &buttons).is_ok()
            }
        };
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.added = added;
            }
        });
    }

    /// White glyphs on the dark taskbar, black on the light one.
    fn icons(hwnd: HWND) -> [HICON; 4] {
        let light = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_u32("SystemUsesLightTheme"))
            .is_ok_and(|value| value != 0);
        // SAFETY: a live window.
        let size =
            unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd).max(96)).max(16) };
        [Glyph::Previous, Glyph::Play, Glyph::Pause, Glyph::Next].map(|glyph| {
            let pixels = draw(glyph, size as usize, light);
            // The alpha channel decides; the 1-bit mask (rows padded to 16
            // bits) stays clear.
            let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
            // SAFETY: both buffers have the size the arguments describe.
            unsafe { CreateIcon(None, size, size, 1, 32, mask.as_ptr(), pixels.as_ptr()) }
                .unwrap_or_default()
        })
    }

    /// The Windows theme may have changed: draw the glyphs again.
    fn redraw_icons() {
        let Some((hwnd, old)) = TASKBAR.with_borrow(|t| t.as_ref().map(|t| (t.hwnd, t.icons)))
        else {
            return;
        };
        let fresh = icons(hwnd);
        TASKBAR.with_borrow_mut(|taskbar| {
            if let Some(taskbar) = taskbar {
                taskbar.icons = fresh;
            }
        });
        apply();
        for icon in old {
            // SAFETY: created by `icons`; the shell keeps its own copy.
            let _ = unsafe { DestroyIcon(icon) };
        }
    }

    fn click(id: u32) {
        let command = match id {
            PREVIOUS => PlayerCommand::Prev,
            PLAY_PAUSE => PlayerCommand::Toggle,
            NEXT => PlayerCommand::Next,
            _ => return,
        };
        if let Some(state) = APP.get().and_then(|app| app.try_state::<AppState>()) {
            let _ = state.player.send(command);
        }
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if BUTTON_CREATED.get() == Some(&message) {
            TASKBAR.with_borrow_mut(|taskbar| {
                if let Some(taskbar) = taskbar {
                    taskbar.added = false;
                }
            });
            apply();
        } else if message == WM_COMMAND && (wparam.0 >> 16) as u32 == THBN_CLICKED {
            click((wparam.0 & 0xffff) as u32);
            return LRESULT(0);
        } else if message == WM_DWMSENDICONICTHUMBNAIL {
            // The largest size wanted: width high, height low.
            send_thumbnail((lparam.0 >> 16) as u32 & 0xffff, lparam.0 as u32 & 0xffff);
            return LRESULT(0);
        } else if message == WM_DWMSENDICONICLIVEPREVIEWBITMAP
            && preview().is_some_and(|p| p.1.is_some())
        {
            send_live_preview();
            return LRESULT(0);
        } else if message == WM_SETTINGCHANGE {
            redraw_icons();
        } else if message == WM_NCDESTROY {
            // SAFETY: removes exactly what `install` added.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID) };
        }
        // SAFETY: the arguments Windows passed in.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::{draw, fit, view, Glyph, Progress, View};
    use crate::player::{PlaybackStatus, PlayerState};

    fn state(status: PlaybackStatus) -> PlayerState {
        PlayerState {
            status,
            position_ms: 30_000,
            duration_ms: 120_000,
            queue_len: 3,
            ..PlayerState::default()
        }
    }

    #[test]
    fn the_bar_follows_the_track() {
        assert_eq!(
            view(&state(PlaybackStatus::Playing)).progress,
            Progress::Playing(250)
        );
        assert_eq!(
            view(&state(PlaybackStatus::Paused)).progress,
            Progress::Paused(250)
        );
        assert_eq!(
            view(&state(PlaybackStatus::Idle)).progress,
            Progress::Hidden
        );
        let mut unknown = state(PlaybackStatus::Playing);
        unknown.duration_ms = 0;
        assert_eq!(view(&unknown).progress, Progress::Hidden);
        let mut past = state(PlaybackStatus::Playing);
        past.position_ms = 500_000;
        assert_eq!(view(&past).progress, Progress::Playing(1000));
    }

    #[test]
    fn a_load_that_arrives_paused_offers_play() {
        let mut loading = state(PlaybackStatus::Loading);
        assert!(view(&loading).playing);
        loading.pending_pause = true;
        assert!(!view(&loading).playing);
    }

    #[test]
    fn an_empty_queue_has_nothing_to_press() {
        assert_eq!(view(&PlayerState::default()), View::default());
    }

    #[test]
    fn a_cover_keeps_its_shape_in_the_preview_box() {
        assert_eq!(fit(360, 360, 200, 120), (120, 120));
        assert_eq!(fit(400, 200, 200, 120), (200, 100));
        assert_eq!(fit(100, 100, 200, 200), (200, 200));
    }

    #[test]
    fn previous_is_next_mirrored() {
        let size = 16;
        let previous = draw(Glyph::Previous, size, false);
        let next = draw(Glyph::Next, size, false);
        for row in 0..size {
            for column in 0..size {
                let alpha = |p: &[u8], c: usize| p[(row * size + c) * 4 + 3];
                assert!(alpha(&previous, column).abs_diff(alpha(&next, size - 1 - column)) <= 16);
            }
        }
        assert!(next.chunks(4).any(|pixel| pixel[3] == 255));
    }
}
