//! Makes Windows' per-app "GPU preference" (Settings > System > Display >
//! Graphics) apply to what the app draws.
//!
//! Windows files that choice under this executable's path, but the drawing is
//! done by WebView2's `msedgewebview2.exe` processes, which it does not cover
//! -- with "GPU 1" chosen they still ran on GPU 0. So the choice is read here
//! and the adapter handed to WebView2 (`--use-adapter-luid`). Without a choice
//! nothing is changed.

#![cfg_attr(not(windows), allow(dead_code))]

/// What the registry value of an app says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    PowerSaving,
    HighPerformance,
    /// "Specific GPU", by PCI vendor, device and subsystem id.
    Specific(u32, u32, u32),
}

/// Parses e.g. `GpuPreference=2;` or
/// `SpecificAdapter=8086&4680&7D251462;GpuPreference=1073741824;`. `None` for
/// "Let Windows decide".
fn parse(value: &str) -> Option<Choice> {
    let field = |name: &str| {
        value
            .split(';')
            .find_map(|part| part.trim().strip_prefix(name)?.strip_prefix('='))
    };
    match field("GpuPreference")? {
        "1" => Some(Choice::PowerSaving),
        "2" => Some(Choice::HighPerformance),
        "1073741824" => {
            let mut ids = field("SpecificAdapter")?
                .split('&')
                .map(|id| u32::from_str_radix(id, 16).ok());
            Some(Choice::Specific(ids.next()??, ids.next()??, ids.next()??))
        }
        _ => None,
    }
}

/// `existing` with the adapter added; `None` to leave it as it is, because it
/// names an adapter already (a user's own setting wins).
fn browser_arguments(existing: &str, high: i32, low: u32) -> Option<String> {
    if existing.contains("--use-adapter-luid") {
        return None;
    }
    let switch = format!("--use-adapter-luid={high},{low}");
    Some(format!("{existing} {switch}").trim_start().to_string())
}

/// Call before the first window exists: WebView2 reads the variable when it
/// starts its browser process.
pub fn apply() {
    #[cfg(windows)]
    {
        const VARIABLE: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        let Some((high, low)) = windows_impl::chosen_adapter() else {
            return;
        };
        let existing = std::env::var(VARIABLE).unwrap_or_default();
        if let Some(arguments) = browser_arguments(&existing, high, low) {
            tracing::info!("using the GPU chosen in Windows' graphics settings");
            std::env::set_var(VARIABLE, arguments);
        }
    }
}

#[cfg(windows)]
mod windows_impl {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory6, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        DXGI_GPU_PREFERENCE_MINIMUM_POWER,
    };

    use super::{parse, Choice};

    /// The LUID, as (high, low), of the adapter chosen for this executable.
    pub fn chosen_adapter() -> Option<(i32, u32)> {
        let exe = std::env::current_exe().ok()?;
        let value = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\DirectX\UserGpuPreferences")
            .ok()?
            .get_string(exe.to_str()?)
            .ok()?;
        let choice = parse(&value)?;
        // SAFETY: DXGI calls without raw pointers of ours; the returned COM
        // objects release themselves.
        let desc = unsafe {
            let factory: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
            let adapter: IDXGIAdapter1 = match choice {
                Choice::PowerSaving => factory
                    .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)
                    .ok()?,
                Choice::HighPerformance => factory
                    .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
                    .ok()?,
                Choice::Specific(vendor, device, subsystem) => (0..)
                    .map_while(|index| factory.EnumAdapters1(index).ok())
                    .find(|adapter| {
                        adapter.GetDesc1().is_ok_and(|d| {
                            (d.VendorId, d.DeviceId, d.SubSysId) == (vendor, device, subsystem)
                        })
                    })?,
            };
            adapter.GetDesc1().ok()?
        };
        Some((desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_kind_of_choice() {
        assert_eq!(parse("GpuPreference=1;"), Some(Choice::PowerSaving));
        assert_eq!(
            parse("SwapEffectUpgradeEnable=1;GpuPreference=2;"),
            Some(Choice::HighPerformance)
        );
        assert_eq!(
            parse("SpecificAdapter=8086&4680&7D251462;GpuPreference=1073741824;"),
            Some(Choice::Specific(0x8086, 0x4680, 0x7D25_1462))
        );
    }

    #[test]
    fn no_choice_changes_nothing() {
        assert_eq!(parse("GpuPreference=0;"), None);
        assert_eq!(parse("SwapEffectUpgradeEnable=1;"), None);
        assert_eq!(
            parse("SpecificAdapter=8086;GpuPreference=1073741824;"),
            None
        );
    }

    #[test]
    fn keeps_other_arguments_and_a_users_own_adapter() {
        assert_eq!(
            browser_arguments("", 0, 92076).as_deref(),
            Some("--use-adapter-luid=0,92076")
        );
        assert_eq!(
            browser_arguments("--foo", 0, 1).as_deref(),
            Some("--foo --use-adapter-luid=0,1")
        );
        assert_eq!(browser_arguments("--use-adapter-luid=0,5", 0, 1), None);
    }
}
