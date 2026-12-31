//! The Windows taskbar button: playback progress drawn over the icon,
//! Previous / Play-Pause / Next under its hover preview, and the current
//! track's cover as that preview. As the WebView app's
//! (`src-tauri/src/taskbar.rs`), which has the cover behind a setting.
//! Elsewhere this does nothing.

// The model is shared and tested everywhere; only Windows draws it.
#![cfg_attr(not(windows), allow(dead_code))]

use sonarune_core::player::{PlaybackStatus, PlayerState};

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

/// A cover as decoded pixels: RGBA, top row first.
struct Art {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// The cover to picture: the current track's, until playback ends.
fn cover_key(state: &PlayerState) -> Option<String> {
    let track = state.current.as_ref()?;
    if state.status == PlaybackStatus::Idle {
        return None;
    }
    let key = crate::convert::cover(track.image_item_id.as_deref(), track.image_tag.as_deref());
    (!key.is_empty()).then(|| key.to_string())
}

/// `width`x`height` shrunk or grown to fit the box, keeping its shape.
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

/// The art fitted into the box, as the premultiplied BGRA Windows draws.
fn bgra(art: &Art, max_width: u32, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    let source = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
        art.width,
        art.height,
        art.rgba.as_slice(),
    )?;
    let (width, height) = fit(art.width, art.height, max_width, max_height);
    let scaled = image::imageops::resize(
        &source,
        width,
        height,
        image::imageops::FilterType::Triangle,
    );
    let mut pixels = scaled.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        pixel.swap(0, 2);
        for channel in &mut pixel[..3] {
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
    }
    Some((width, height, pixels))
}

/// Follow the player. UI thread.
pub fn update(state: &PlayerState) {
    #[cfg(windows)]
    {
        windows_impl::show(view(state));
        windows_impl::follow(cover_key(state));
    }
    #[cfg(not(windows))]
    let _ = state;
}

/// The tooltips again, after a change of language. UI thread.
pub fn relabel() {
    #[cfg(windows)]
    windows_impl::apply();
}

/// Call once, on the UI thread, with the main window's handle.
pub fn setup(window: Option<isize>) {
    #[cfg(windows)]
    if let Some(window) = window {
        windows_impl::install(window);
    }
    #[cfg(not(windows))]
    let _ = window;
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
    use std::cell::{Cell, RefCell};
    use std::sync::Arc;

    use sonarune_core::player::PlayerCommand;
    use windows::core::w;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmInvalidateIconicBitmaps, DwmSetIconicLivePreviewBitmap, DwmSetIconicThumbnail,
        DwmSetWindowAttribute, DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_HAS_ICONIC_BITMAP,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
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

    use super::{bgra, draw, Art, Glyph, Progress, View, SCALE};
    use crate::i18n::t;

    const SUBCLASS_ID: usize = 0x534E_5442;
    /// How long a cover that would not load is left alone.
    const RETRY: std::time::Duration = std::time::Duration::from_secs(10);
    /// PW_CLIENTONLY with PW_RENDERFULLCONTENT, without which what the GPU
    /// drew is left out.
    const PRINT_CLIENT_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(3);
    const PREVIOUS: u32 = 1;
    const PLAY_PAUSE: u32 = 2;
    const NEXT: u32 = 3;

    #[derive(Clone)]
    struct Taskbar {
        hwnd: HWND,
        list: ITaskbarList3,
        /// Previous, play, pause, next.
        icons: [HICON; 4],
        view: View,
        /// The buttons exist on the current taskbar button.
        added: bool,
        /// The cover shown as the preview; the window's picture without one.
        art: Option<Arc<Art>>,
    }

    // Everything here runs on the UI thread. The borrow is never held across a
    // call into the shell: such a call can pump messages back into
    // `procedure`.
    thread_local! {
        static TASKBAR: RefCell<Option<Taskbar>> = const { RefCell::new(None) };
        static BUTTON_CREATED: Cell<u32> = const { Cell::new(0) };
        /// The cover last asked for, so a late answer for another is dropped.
        static WANTED: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn install(window: isize) {
        let hwnd = HWND(window as *mut _);
        // SAFETY: `hwnd` is this thread's live window. COM is usually set up by
        // the windowing layer already, which the call then only reports.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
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
            // Sent when the taskbar button appears: after the window returns
            // from the tray, and after Explorer restarts.
            BUTTON_CREATED.set(RegisterWindowMessageW(w!("TaskbarButtonCreated")));
            TASKBAR.set(Some(Taskbar {
                hwnd,
                list,
                icons: icons(hwnd),
                view: View::default(),
                added: false,
                art: None,
            }));
            if !SetWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID, 0).as_bool() {
                tracing::warn!("taskbar buttons will not respond");
            }
        }
        apply();
    }

    /// A tick that changes nothing does nothing.
    pub fn show(view: View) {
        let changed = TASKBAR.with_borrow_mut(|taskbar| {
            taskbar.as_mut().is_some_and(|t| {
                let changed = t.view != view;
                t.view = view;
                changed
            })
        });
        if changed {
            apply();
        }
    }

    /// Load the cover of a new track.
    pub fn follow(key: Option<String>) {
        let same = WANTED.with_borrow(|wanted| *wanted == key);
        if same || TASKBAR.with_borrow(Option::is_none) {
            return;
        }
        WANTED.set(key.clone());
        let Some(key) = key else {
            return set_art(None);
        };
        // The previous cover stays up until this one is there.
        crate::covers::rgba(key.clone(), move |loaded| {
            if !WANTED.with_borrow(|wanted| wanted.as_ref() == Some(&key)) {
                return;
            }
            if loaded.is_none() {
                // Ask again, but not at every tick while the server is away.
                slint::Timer::single_shot(RETRY, move || {
                    if WANTED.with_borrow(|wanted| wanted.as_ref() == Some(&key)) {
                        WANTED.set(None);
                    }
                });
            }
            set_art(loaded.map(|(width, height, rgba)| {
                Arc::new(Art {
                    width,
                    height,
                    rgba,
                })
            }));
        });
    }

    fn set_art(art: Option<Arc<Art>>) {
        let on = art.is_some();
        let Some(hwnd) = TASKBAR.with_borrow_mut(|taskbar| {
            taskbar.as_mut().map(|t| {
                t.art = art;
                t.hwnd
            })
        }) else {
            return;
        };
        iconic(hwnd, on);
        // SAFETY: a live window. Drops the pictures the compositor cached.
        let _ = unsafe { DwmInvalidateIconicBitmaps(hwnd) };
    }

    fn preview() -> Option<(HWND, Arc<Art>)> {
        TASKBAR.with_borrow(|taskbar| {
            let t = taskbar.as_ref()?;
            Some((t.hwnd, t.art.clone()?))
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

    fn cover_bitmap(art: &Art, max_width: u32, max_height: u32) -> Option<HBITMAP> {
        let (width, height, source) = bgra(art, max_width, max_height)?;
        bitmap(width, height, |_, pixels| pixels.copy_from_slice(&source))
    }

    fn send_thumbnail(max_width: u32, max_height: u32) {
        let Some((hwnd, art)) = preview() else {
            return;
        };
        let Some(handle) = cover_bitmap(&art, max_width, max_height) else {
            // Better the window's picture than an empty box.
            return iconic(hwnd, false);
        };
        // SAFETY: a live window and bitmap; the compositor copies it.
        unsafe {
            if let Err(e) = DwmSetIconicThumbnail(hwnd, handle, 0) {
                tracing::debug!("taskbar cover: {e}");
            }
            let _ = DeleteObject(handle.into());
        }
    }

    /// The full-size picture shown while the pointer rests on the preview:
    /// still the window, which we now have to supply ourselves.
    fn send_live_preview() {
        let Some((hwnd, art)) = preview() else {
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
            cover_bitmap(&art, 480, 480)
        } else {
            bitmap(width, height, |handle, pixels| {
                // SAFETY: a memory context holding our bitmap while the window
                // draws into it, released before returning.
                unsafe {
                    let context = CreateCompatibleDC(None);
                    let previous = SelectObject(context, handle.into());
                    let _ = PrintWindow(hwnd, context, PRINT_CLIENT_CONTENT);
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
    pub fn apply() {
        let Some(Taskbar {
            hwnd,
            list,
            icons,
            view,
            added,
            ..
        }) = TASKBAR.with_borrow(Clone::clone)
        else {
            return;
        };
        let middle = if view.playing { 2 } else { 1 };
        let labels = [
            t("player_previous"),
            t("player_play"),
            t("player_pause"),
            t("player_next"),
        ];
        let buttons = [
            button(PREVIOUS, icons[0], &labels[0], view.has_queue),
            button(PLAY_PAUSE, icons[middle], &labels[middle], view.has_queue),
            button(NEXT, icons[3], &labels[3], view.has_queue),
        ];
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
        if let Some(core) = crate::backend::try_core() {
            let _ = core.state.player.send(command);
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
        if message != 0 && BUTTON_CREATED.get() == message {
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
        } else if message == WM_DWMSENDICONICLIVEPREVIEWBITMAP && preview().is_some() {
            send_live_preview();
            return LRESULT(0);
        } else if message == WM_SETTINGCHANGE {
            redraw_icons();
            crate::desktop::refresh_menu_theme();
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
    use super::{bgra, cover_key, draw, fit, view, Art, Glyph, Progress, View};
    use sonarune_core::player::{PlaybackStatus, PlayerState};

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
    fn nothing_loaded_has_no_cover() {
        assert_eq!(cover_key(&state(PlaybackStatus::Playing)), None);
    }

    #[test]
    fn a_cover_keeps_its_shape_in_the_preview_box() {
        assert_eq!(fit(300, 300, 200, 120), (120, 120));
        assert_eq!(fit(300, 150, 200, 120), (200, 100));
    }

    #[test]
    fn the_preview_is_premultiplied_bgra() {
        let art = Art {
            width: 1,
            height: 1,
            rgba: vec![200, 100, 50, 127],
        };
        assert_eq!(bgra(&art, 1, 1), Some((1, 1, vec![24, 49, 99, 127])));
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
