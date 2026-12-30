//! The Windows taskbar button: playback progress drawn over the icon, and
//! Previous / Play-Pause / Next under its hover preview. The same as the
//! WebView app's (`src-tauri/src/taskbar.rs`) without the cover preview.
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

/// Follow the player. UI thread.
pub fn update(state: &PlayerState) {
    #[cfg(windows)]
    windows_impl::show(view(state));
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

    use sonarune_core::player::PlayerCommand;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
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
        CreateIcon, DestroyIcon, RegisterWindowMessageW, HICON, SM_CXSMICON, WM_COMMAND,
        WM_NCDESTROY, WM_SETTINGCHANGE,
    };

    use super::{draw, Glyph, Progress, View, SCALE};
    use crate::i18n::t;

    const SUBCLASS_ID: usize = 0x534E_5442;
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
    }

    // Everything here runs on the UI thread. The borrow is never held across a
    // call into the shell: such a call can pump messages back into
    // `procedure`.
    thread_local! {
        static TASKBAR: RefCell<Option<Taskbar>> = const { RefCell::new(None) };
        static BUTTON_CREATED: Cell<u32> = const { Cell::new(0) };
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
    use super::{draw, view, Glyph, Progress, View};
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
