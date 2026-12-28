//! The monitor the game is shown on (`LARP_MONITOR`, the launcher's
//! *Monitor*): Windows' device name of a display (`\\.\DISPLAY2`), or its
//! number in Windows' order (1, 2, ...); unset or `primary`: the primary
//! monitor. The window is moved before it is expanded to borderless, and
//! the frame cap's `auto` takes its refresh.

use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
};
use windows::core::BOOL;

/// A monitor: its device name and its area on the desktop.
#[derive(Clone, Debug)]
pub(crate) struct Monitor {
    pub(crate) device: String,
    pub(crate) area: RECT,
    pub(crate) primary: bool,
    handle: usize,
}

/// Every monitor, in Windows' order.
fn all() -> Vec<Monitor> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the Vec passed below, alive for the call.
        let list = unsafe { &mut *(list.0 as *mut Vec<Monitor>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: a structure of the size it names.
        if unsafe { GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast::<MONITORINFO>()) }.as_bool() {
            let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            list.push(Monitor {
                device: String::from_utf16_lossy(&info.szDevice[..len]),
                area: info.monitorInfo.rcMonitor,
                primary: info.monitorInfo.dwFlags & 1 != 0,
                handle: monitor.0 as usize,
            });
        }
        BOOL(1)
    }
    let mut list: Vec<Monitor> = Vec::new();
    // SAFETY: the callback writes only into `list`, which outlives the call.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(std::ptr::from_mut(&mut list) as isize));
    }
    list
}

fn select(monitors: &[Monitor], asked: &str) -> Option<Monitor> {
    let asked = asked.trim();
    if asked.eq_ignore_ascii_case("primary") {
        return monitors.iter().find(|monitor| monitor.primary).cloned();
    }
    match asked.parse::<usize>() {
        Ok(n) if n >= 1 => monitors.get(n - 1).cloned(),
        _ => monitors.iter().find(|monitor| monitor.device.eq_ignore_ascii_case(asked)).cloned(),
    }
}

/// The monitor requested for HDR, memoized for that subsystem.
pub(crate) fn chosen() -> Option<&'static Monitor> {
    static CHOSEN: OnceLock<Option<Monitor>> = OnceLock::new();
    CHOSEN
        .get_or_init(|| {
            let asked = std::env::var("LARP_MONITOR").unwrap_or_default();
            let asked = asked.trim();
            if asked.is_empty() || asked.eq_ignore_ascii_case("primary") {
                return None;
            }
            let monitors = all();
            let found = select(&monitors, asked);
            match &found {
                Some(m) => tracing::info!(
                    asked,
                    device = %m.device,
                    area = format_args!("{}x{} at {},{}", m.area.right - m.area.left, m.area.bottom - m.area.top, m.area.left, m.area.top),
                    primary = m.primary,
                    "monitor: the game is shown on this one (LARP_MONITOR)"
                ),
                None => tracing::warn!(
                    asked,
                    there = ?monitors.iter().map(|m| m.device.as_str()).collect::<Vec<_>>(),
                    "monitor: no such monitor (LARP_MONITOR); the primary one is used"
                ),
            }
            found
        })
        .as_ref()
}

/// The GDI device of the monitor the game shows on (`\\.\DISPLAY1`): the one asked for, else the primary.
pub(crate) fn device_for_hdr() -> String {
    if let Some(m) = chosen() {
        return m.device.clone();
    }
    all().into_iter().find(|m| m.primary).map(|m| m.device).unwrap_or_default()
}

/// Position the window from its own thread, before covering the monitor.
pub(crate) fn place_window(hwnd: HWND) -> Option<HMONITOR> {
    let asked = std::env::var("LARP_MONITOR").unwrap_or_default();
    if asked.trim().is_empty() {
        return None;
    }
    // Query bounds on the window thread so the coordinates match SetWindowPos.
    let monitors = all();
    let target = select(&monitors, &asked).or_else(|| {
        tracing::warn!(%asked, "monitor: requested display missing; using primary");
        select(&monitors, "primary")
    });
    let target = target?;
    let target_handle = HMONITOR(target.handle as *mut _);
    unsafe {
        let active = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if active == target_handle {
            return Some(target_handle);
        }
        let mut rect = RECT::default();
        if let Err(error) = GetWindowRect(hwnd, &mut rect) {
            tracing::warn!(%error, "monitor: game window bounds unavailable");
            return Some(target_handle);
        }
        let x = target.area.left + ((target.area.right - target.area.left) - (rect.right - rect.left)).max(0) / 2;
        let y = target.area.top + ((target.area.bottom - target.area.top) - (rect.bottom - rect.top)).max(0) / 2;
        if let Err(error) = SetWindowPos(
            hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
        ) {
            tracing::warn!(%error, device = %target.device, "monitor: failed to place game window");
        }
    }
    Some(target_handle)
}

pub(crate) fn log_window_monitor(hwnd: HWND) {
    let active = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if let Some(monitor) = all().into_iter().find(|monitor| monitor.handle == active.0 as usize) {
        tracing::info!(device = %monitor.device, primary = monitor.primary, "monitor: effective game window display");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_windows_device_and_explicit_primary_independently_of_order() {
        let monitors = [
            Monitor { device: r"\\.\DISPLAY2".into(), area: RECT::default(), primary: false, handle: 2 },
            Monitor { device: r"\\.\DISPLAY1".into(), area: RECT::default(), primary: true, handle: 1 },
        ];
        assert_eq!(select(&monitors, r"\\.\display2").unwrap().handle, 2);
        assert_eq!(select(&monitors, "primary").unwrap().handle, 1);
        assert_eq!(select(&monitors, "1").unwrap().handle, 2);
        assert!(select(&monitors, r"\\.\DISPLAY3").is_none());
    }
}
