//! Reading and changing the primary display mode through the Win32 API.

use std::collections::HashSet;

use windows_sys::Win32::Graphics::Gdi::{
    CDS_NORESET, CDS_RESET, CDS_UPDATEREGISTRY, ChangeDisplaySettingsW, DEVMODEW,
    DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
};

use crate::resolution::Resolution;

/// The primary display's current width, height and refresh rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayMode {
    pub resolution: Resolution,
    pub refresh_hz: u32,
}

/// Result of a resolution change, with the message shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeOutcome {
    pub ok: bool,
    pub message: String,
}

/// The two `user32` calls this module needs. Tests swap in a fake.
pub trait DisplayDriver {
    /// `EnumDisplaySettingsW(NULL, mode_num, devmode)` for the primary display.
    fn enum_display_settings(&mut self, mode_num: u32, devmode: &mut DEVMODEW) -> bool;
    /// `ChangeDisplaySettingsW(devmode, flags)`; `None` passes `NULL`.
    fn change_display_settings(&mut self, devmode: Option<&DEVMODEW>, flags: u32) -> i32;
}

/// The real Win32 implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct Win32Display;

impl DisplayDriver for Win32Display {
    fn enum_display_settings(&mut self, mode_num: u32, devmode: &mut DEVMODEW) -> bool {
        // SAFETY: `devmode` is a valid, writable DEVMODEW whose dmSize is set
        // by `new_devmode`; a null device name selects the primary display.
        unsafe { EnumDisplaySettingsW(std::ptr::null(), mode_num, devmode) != 0 }
    }

    fn change_display_settings(&mut self, devmode: Option<&DEVMODEW>, flags: u32) -> i32 {
        let ptr = devmode.map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: `ptr` is either null (allowed: applies pending registry
        // settings) or points to a fully initialised DEVMODEW that outlives
        // the call.
        unsafe { ChangeDisplaySettingsW(ptr, flags) }
    }
}

fn new_devmode() -> DEVMODEW {
    DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..DEVMODEW::default()
    }
}

fn change_error(code: i32) -> String {
    format!(
        "Error code {code}. Try running as Administrator, \
         or that resolution isn't registered with your GPU driver."
    )
}

/// Current mode of the primary display, using `driver`.
pub fn current_mode_with(driver: &mut impl DisplayDriver) -> Option<DisplayMode> {
    let mut devmode = new_devmode();
    driver
        .enum_display_settings(ENUM_CURRENT_SETTINGS, &mut devmode)
        .then(|| DisplayMode {
            resolution: Resolution::new(devmode.dmPelsWidth, devmode.dmPelsHeight),
            refresh_hz: devmode.dmDisplayFrequency,
        })
}

/// Current mode of the primary display.
pub fn current_mode() -> Option<DisplayMode> {
    current_mode_with(&mut Win32Display)
}

/// Current resolution of the primary display.
pub fn current_resolution() -> Option<Resolution> {
    current_mode().map(|m| m.resolution)
}

/// Every resolution the GPU driver lists for the primary display.
pub fn supported_resolutions_with(driver: &mut impl DisplayDriver) -> HashSet<Resolution> {
    let mut supported = HashSet::new();
    let mut devmode = new_devmode();
    let mut i = 0;
    while driver.enum_display_settings(i, &mut devmode) {
        supported.insert(Resolution::new(devmode.dmPelsWidth, devmode.dmPelsHeight));
        i += 1;
    }
    supported
}

/// Every resolution the GPU driver lists for the primary display.
pub fn supported_resolutions() -> HashSet<Resolution> {
    supported_resolutions_with(&mut Win32Display)
}

/// Switches the primary display to `width` × `height`, keeping the current
/// refresh rate when the driver accepts it.
///
/// The change is written to the registry first (`CDS_NORESET`) and then
/// applied with `CDS_RESET`. If the driver rejects the mode at the current
/// refresh rate it is retried without one.
pub fn set_resolution_with(driver: &mut impl DisplayDriver, res: Resolution) -> ChangeOutcome {
    let mut devmode = new_devmode();

    let has_refresh_rate = driver.enum_display_settings(ENUM_CURRENT_SETTINGS, &mut devmode)
        && devmode.dmDisplayFrequency > 0;
    let refresh_rate = if has_refresh_rate {
        devmode.dmDisplayFrequency
    } else {
        0
    };

    devmode.dmPelsWidth = res.width;
    devmode.dmPelsHeight = res.height;
    devmode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
    if has_refresh_rate {
        devmode.dmDisplayFrequency = refresh_rate;
        devmode.dmFields |= DM_DISPLAYFREQUENCY;
    }

    let flags = CDS_UPDATEREGISTRY | CDS_NORESET;
    let mut result = driver.change_display_settings(Some(&devmode), flags);

    if result != 0 && has_refresh_rate {
        devmode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
        result = driver.change_display_settings(Some(&devmode), flags);
    }

    if result != 0 {
        return ChangeOutcome {
            ok: false,
            message: change_error(result),
        };
    }

    let result = driver.change_display_settings(None, CDS_RESET);
    if result == 0 {
        ChangeOutcome {
            ok: true,
            message: format!("Now running {} x {}", res.width, res.height),
        }
    } else {
        ChangeOutcome {
            ok: false,
            message: change_error(result),
        }
    }
}

/// Switches the primary display to `res`. See [`set_resolution_with`].
pub fn set_resolution(res: Resolution) -> ChangeOutcome {
    set_resolution_with(&mut Win32Display, res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Mode {
        width: u32,
        height: u32,
        frequency: u32,
        fields: u32,
    }

    /// Ports `test/test_display.py`'s `FakeUser32`.
    struct FakeUser32 {
        refresh_rate: u32,
        enum_result: bool,
        change_results: Vec<i32>,
        enum_calls: Vec<u32>,
        change_calls: Vec<(Option<Mode>, u32)>,
    }

    impl FakeUser32 {
        fn new(refresh_rate: u32, enum_result: bool, change_results: &[i32]) -> Self {
            Self {
                refresh_rate,
                enum_result,
                change_results: change_results.to_vec(),
                enum_calls: Vec::new(),
                change_calls: Vec::new(),
            }
        }
    }

    impl DisplayDriver for FakeUser32 {
        fn enum_display_settings(&mut self, mode_num: u32, devmode: &mut DEVMODEW) -> bool {
            self.enum_calls.push(mode_num);
            if self.enum_result {
                devmode.dmDisplayFrequency = self.refresh_rate;
            }
            self.enum_result
        }

        fn change_display_settings(&mut self, devmode: Option<&DEVMODEW>, flags: u32) -> i32 {
            let mode = devmode.map(|d| Mode {
                width: d.dmPelsWidth,
                height: d.dmPelsHeight,
                frequency: d.dmDisplayFrequency,
                fields: d.dmFields,
            });
            self.change_calls.push((mode, flags));
            self.change_results.remove(0)
        }
    }

    const TARGET: Resolution = Resolution::new(1568, 1080);

    #[test]
    fn preserves_current_refresh_rate() {
        let mut user32 = FakeUser32::new(240, true, &[0, 0]);
        let outcome = set_resolution_with(&mut user32, TARGET);

        assert!(outcome.ok);
        assert_eq!(outcome.message, "Now running 1568 x 1080");
        assert_eq!(user32.enum_calls, vec![ENUM_CURRENT_SETTINGS]);
        let (mode, flags) = user32.change_calls[0];
        let mode = mode.unwrap_or_else(|| panic!("first call must pass a DEVMODE"));
        assert_eq!(mode.width, 1568);
        assert_eq!(mode.height, 1080);
        assert_eq!(mode.frequency, 240);
        assert_eq!(
            mode.fields,
            DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY
        );
        assert_eq!(flags, CDS_UPDATEREGISTRY | CDS_NORESET);
        assert_eq!(user32.change_calls[1], (None, CDS_RESET));
    }

    #[test]
    fn retries_without_refresh_rate_when_driver_rejects_it() {
        let mut user32 = FakeUser32::new(240, true, &[1, 0, 0]);
        let outcome = set_resolution_with(&mut user32, TARGET);

        assert!(outcome.ok);
        let first = user32.change_calls[0].0.map_or(0, |m| m.fields);
        let second = user32.change_calls[1].0.map_or(0, |m| m.fields);
        assert_ne!(first & DM_DISPLAYFREQUENCY, 0);
        assert_eq!(second, DM_PELSWIDTH | DM_PELSHEIGHT);
        assert_eq!(user32.change_calls[2], (None, CDS_RESET));
    }

    #[test]
    fn applies_resolution_without_refresh_rate_when_it_cannot_be_read() {
        let mut user32 = FakeUser32::new(0, false, &[0, 0]);
        let outcome = set_resolution_with(&mut user32, TARGET);

        assert!(outcome.ok);
        let fields = user32.change_calls[0].0.map_or(0, |m| m.fields);
        assert_eq!(fields, DM_PELSWIDTH | DM_PELSHEIGHT);
        assert_eq!(user32.change_calls.len(), 2);
    }

    #[test]
    fn reports_driver_error_without_retry_when_no_refresh_rate() {
        let mut user32 = FakeUser32::new(0, true, &[-2]);
        let outcome = set_resolution_with(&mut user32, TARGET);

        assert!(!outcome.ok);
        assert_eq!(
            outcome.message,
            "Error code -2. Try running as Administrator, or that resolution \
             isn't registered with your GPU driver."
        );
        assert_eq!(user32.change_calls.len(), 1);
    }

    #[test]
    fn reports_error_when_reset_fails() {
        let mut user32 = FakeUser32::new(60, true, &[0, -1]);
        let outcome = set_resolution_with(&mut user32, TARGET);

        assert!(!outcome.ok);
        assert!(outcome.message.starts_with("Error code -1."));
    }

    #[test]
    fn current_mode_reads_size_and_refresh_rate() {
        struct Fixed;
        impl DisplayDriver for Fixed {
            fn enum_display_settings(&mut self, mode_num: u32, d: &mut DEVMODEW) -> bool {
                assert_eq!(mode_num, ENUM_CURRENT_SETTINGS);
                d.dmPelsWidth = 2560;
                d.dmPelsHeight = 1440;
                d.dmDisplayFrequency = 165;
                true
            }
            fn change_display_settings(&mut self, _: Option<&DEVMODEW>, _: u32) -> i32 {
                0
            }
        }
        assert_eq!(
            current_mode_with(&mut Fixed),
            Some(DisplayMode {
                resolution: Resolution::new(2560, 1440),
                refresh_hz: 165
            })
        );
    }

    #[test]
    fn supported_resolutions_enumerates_until_failure() {
        struct List(Vec<(u32, u32)>);
        impl DisplayDriver for List {
            fn enum_display_settings(&mut self, i: u32, d: &mut DEVMODEW) -> bool {
                match self.0.get(i as usize) {
                    Some(&(w, h)) => {
                        d.dmPelsWidth = w;
                        d.dmPelsHeight = h;
                        true
                    }
                    None => false,
                }
            }
            fn change_display_settings(&mut self, _: Option<&DEVMODEW>, _: u32) -> i32 {
                0
            }
        }
        let set =
            supported_resolutions_with(&mut List(vec![(1920, 1080), (1920, 1080), (1280, 960)]));
        assert_eq!(set.len(), 2);
        assert!(set.contains(&Resolution::new(1280, 960)));
    }
}
