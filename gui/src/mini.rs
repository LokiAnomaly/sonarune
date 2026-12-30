//! The mini player: a second, small window that stays on top of others.

use slint::{ComponentHandle, PhysicalPosition};

use crate::backend::core;
use crate::ui::{ui, Ui};
use crate::{i18n, Actions, Covers, MiniWindow, Theme};

/// Where it was left, as `x,y` in physical pixels.
const KEY: &str = "slint.mini";

fn parse(position: &str) -> Option<(i32, i32)> {
    let (x, y) = position.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// A monitor that was there last time may be gone.
#[cfg(windows)]
fn on_a_monitor(x: i32, y: i32) -> bool {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONULL};
    let middle = POINT {
        x: x.saturating_add(190),
        y: y.saturating_add(60),
    };
    // SAFETY: takes plain values and returns a handle or null.
    !unsafe { MonitorFromPoint(middle, MONITOR_DEFAULTTONULL) }.is_null()
}

/// Elsewhere the window manager keeps windows reachable.
#[cfg(not(windows))]
fn on_a_monitor(_: i32, _: i32) -> bool {
    true
}

fn build() -> Result<MiniWindow, slint::PlatformError> {
    let mini = MiniWindow::new()?;
    mini.global::<Covers>()
        .on_get(|key, _revision| crate::covers::get(&key));
    mini.on_player(|what| ui().transport(&what));
    mini.on_seek(|position| ui().window().global::<Actions>().invoke_seek(position));
    mini.on_dismiss(|| ui().close_mini());
    let weak = mini.as_weak();
    mini.on_drag(move |dx, dy| {
        if let Some(mini) = weak.upgrade() {
            let window = mini.window();
            let scale = window.scale_factor();
            let at = window.position();
            window.set_position(PhysicalPosition::new(
                at.x + (dx * scale).round() as i32,
                at.y + (dy * scale).round() as i32,
            ));
        }
    });
    mini.on_dropped(|| ui().remember_mini());
    mini.window().on_close_requested(|| {
        ui().remember_mini();
        slint::CloseRequestResponse::HideWindow
    });
    Ok(mini)
}

impl Ui {
    /// Show it, or bring it to the front when it is open already.
    pub fn open_mini(&self) {
        if self.mini.borrow().is_none() {
            match build() {
                Ok(mini) => *self.mini.borrow_mut() = Some(mini),
                Err(e) => return tracing::warn!("cannot open the mini player: {e}"),
            }
        }
        self.style_mini();
        let now = self.window().get_now();
        let saved = core().state.store.get(KEY).and_then(|p| parse(&p));
        let borrowed = self.mini.borrow();
        let Some(mini) = borrowed.as_ref() else {
            return;
        };
        mini.set_now(now);
        let visible = mini.window().is_visible();
        if let Err(e) = mini.show() {
            return tracing::warn!("cannot show the mini player: {e}");
        }
        if !visible {
            if let Some((x, y)) = saved.filter(|p| on_a_monitor(p.0, p.1)) {
                mini.window().set_position(PhysicalPosition::new(x, y));
            }
        }
        mini.window().set_minimized(false);
        mini.invoke_grab_keys();
    }

    /// Language, colors and light or dark, as the main window has them.
    pub fn style_mini(&self) {
        let borrowed = self.mini.borrow();
        let Some(mini) = borrowed.as_ref() else {
            return;
        };
        i18n::label(&mini.global::<crate::Tr>());
        let main = self.window();
        let (from, to) = (main.global::<Theme>(), mini.global::<Theme>());
        // The resolved value: "system" is followed by the main window.
        to.set_appearance(if from.get_light() { 2 } else { 1 });
        to.set_accent(from.get_accent());
        to.set_on_accent(from.get_on_accent());
    }

    pub fn remember_mini(&self) {
        let at = match self.mini.borrow().as_ref() {
            Some(mini) if mini.window().is_visible() => mini.window().position(),
            _ => return,
        };
        let saved = core().state.store.set(KEY, &format!("{},{}", at.x, at.y));
        self.check(saved);
    }

    pub fn close_mini(&self) {
        self.remember_mini();
        if let Some(mini) = self.mini.borrow().as_ref() {
            if let Err(e) = mini.hide() {
                tracing::warn!("cannot close the mini player: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn a_position_is_two_numbers() {
        assert_eq!(parse("-1200,40"), Some((-1200, 40)));
        assert_eq!(parse("12"), None);
        assert_eq!(parse("a,b"), None);
    }
}
