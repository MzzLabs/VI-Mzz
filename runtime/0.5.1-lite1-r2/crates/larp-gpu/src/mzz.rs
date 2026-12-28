//! Language preferences and Windows display selection for the Mzz overlay.
use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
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
        if unsafe { GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast::<MONITORINFO>()) }
            .as_bool()
        {
            let len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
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
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(each),
            LPARAM(std::ptr::from_mut(&mut list) as isize),
        );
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
        _ => monitors
            .iter()
            .find(|monitor| monitor.device.eq_ignore_ascii_case(asked))
            .cloned(),
    }
}

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
fn pref(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("LARP_DATA_DIR")
        .filter(|p| !p.is_empty())
        .map(|p| std::path::PathBuf::from(p).join(name))
}
fn load(name: &str) -> Option<String> {
    std::fs::read_to_string(pref(name)?)
        .ok()
        .map(|s| s.trim().to_owned())
}
fn save(name: &str, value: &str) {
    if let Some(path) = pref(name) {
        if let Err(e) = std::fs::write(path, value) {
            tracing::warn!("Mzz {name}: {e}");
        }
    }
}
fn lang() -> &'static AtomicBool {
    static FR: OnceLock<AtomicBool> = OnceLock::new();
    FR.get_or_init(|| AtomicBool::new(load("mzz-ui-language.txt").as_deref() != Some("en")))
}
pub fn french() -> bool {
    lang().load(Ordering::Relaxed)
}
pub fn set_french(fr: bool) {
    lang().store(fr, Ordering::Relaxed);
    save("mzz-ui-language.txt", if fr { "fr" } else { "en" });
}
pub fn monitors() -> Vec<String> {
    all().into_iter().map(|m| m.device).collect()
}
pub fn current_monitor() -> String {
    window_display(crate::host::mzz_window())
}
fn window_display(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    let id = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }.0 as usize;
    all()
        .into_iter()
        .find(|m| m.handle == id)
        .map(|m| m.device)
        .unwrap_or_default()
}
static PENDING: Mutex<Option<(String, bool)>> = Mutex::new(None);
pub fn set_monitor(device: &str) {
    request(device, true)
}
pub(crate) fn startup() {
    if let Some(id) = std::env::var("MZZ_MONITOR")
        .ok()
        .or_else(|| load("mzz-monitor.txt"))
    {
        if !id.is_empty() && id != "auto" {
            request(&id, false)
        }
    }
}
fn request(id: &str, persist: bool) {
    if let Some(m) = select(&all(), id) {
        *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some((m.device, persist));
        crate::host::post_mzz_move();
    }
}
pub(crate) fn apply(hwnd: HWND) {
    let req = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some((id, persist)) = req else { return };
    let Some(target) = select(&all(), &id) else {
        return;
    };
    let restore = crate::host::mzz_unfit(hwnd);
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
        if restore {
            crate::host::mzz_refit(hwnd)
        }
        return;
    }
    let a = target.area;
    let w = (r.right - r.left).min(a.right - a.left);
    let h = (r.bottom - r.top).min(a.bottom - a.top);
    if w <= 0 || h <= 0 {
        if restore {
            crate::host::mzz_refit(hwnd)
        }
        return;
    }
    let x = a.left + (a.right - a.left - w) / 2;
    let y = a.top + (a.bottom - a.top - h) / 2;
    // Run exclusively on the owner thread. Preserve the native borderless
    // restore placement by moving the framed window before fitting again.
    let result = unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )
    };
    if restore {
        crate::host::mzz_refit(hwnd)
    }
    if result.is_ok() && window_display(hwnd) == id {
        if persist {
            save("mzz-monitor.txt", &id)
        }
        tracing::info!("Mzz display active {id}");
    } else {
        tracing::warn!("Mzz display switch failed {id}");
    }
}
#[test]
fn display_selection() {
    let screens = all();
    for m in &screens {
        assert_eq!(select(&screens, &m.device).unwrap().handle, m.handle);
    }
    assert!(select(&screens, "unplugged").is_none());
}

#[test]
fn hidden_window_follows_display_selection() {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
    use windows::core::w;
    // Private invisible window. No game, saved preference or foreground switch.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Mzz monitor test"),
            WS_POPUP,
            0,
            0,
            320,
            200,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    let devices = monitors();
    for id in &devices {
        *PENDING.lock().unwrap() = Some((id.clone(), false));
        apply(hwnd);
        assert_eq!(&window_display(hwnd), id);
    }
    unsafe { DestroyWindow(hwnd) }.unwrap();
    println!("Displays tested {devices:?}");
}
