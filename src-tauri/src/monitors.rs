//! Monitors the launcher can place the game on, and the best-effort move of
//! the game window once it exists. Reading the displays is exact; moving a
//! fullscreen window is a request Windows may refuse, so the launch profile
//! keeps the primary display as an explicit fallback.

use serde::Serialize;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW,
    DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, SetWindowPos,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

#[derive(Clone, Debug, Serialize)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    #[serde(skip)]
    pub device: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub refresh: f64,
    pub primary: bool,
    pub dpi: u32,
}

struct Collect {
    monitors: Vec<MonitorInfo>,
}

fn wide_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

unsafe extern "system" fn monitor_callback(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let collect = &mut *(data as *mut Collect);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(monitor, &mut info.monitorInfo as *mut MONITORINFO) == 0 {
        return 1;
    }
    let device = wide_string(&info.szDevice);
    let mut name = String::new();
    let mut identity = String::new();
    let mut display = DISPLAY_DEVICEW::default();
    display.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
    if info.szDevice[0] != 0 && EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut display, 1) != 0
    {
        name = wide_string(&display.DeviceString);
        identity = wide_string(&display.DeviceID);
    }
    if name.trim().is_empty() {
        name = device.clone();
    }
    let mut refresh = 0.0;
    let mut mode = DEVMODEW::default();
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0 {
        refresh = mode.dmDisplayFrequency as f64;
    }
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let dpi_ok = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) == 0;
    let rect = info.monitorInfo.rcMonitor;
    collect.monitors.push(MonitorInfo {
        id: device,
        device: identity,
        name,
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
        refresh,
        primary: info.monitorInfo.dwFlags & 1 != 0,
        dpi: if dpi_ok { dpi_x } else { 96 },
    });
    1
}

/// Every display Windows reports, primary first then left-to-right.
pub fn nvidia_rtx_detected() -> bool {
    unsafe {
        let mut index = 0;
        loop {
            let mut adapter: DISPLAY_DEVICEW = std::mem::zeroed();
            adapter.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(std::ptr::null(), index, &mut adapter, 0) == 0 {
                return false;
            }
            let name = wide_string(&adapter.DeviceString).to_ascii_lowercase();
            if name.contains("nvidia") && name.contains("rtx") {
                return true;
            }
            index += 1;
        }
    }
}

// An active HDMI target may have no EnumDisplayDevices child (TV in standby).
// Match the GDI source to the current output instead of assuming DISPLAYn is stable.
fn identify_outputs(monitors: &mut [MonitorInfo]) {
    use windows_sys::Win32::Devices::Display::*;
    let (mut count, mut modes) = (0, 0);
    // SAFETY: the arrays are sized by Windows and each query receives the size
    // of its complete C-compatible packet. A topology race falls back to GDI.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut count, &mut modes) != 0
            || count == 0
        {
            return;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); count as usize];
        let mut info = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut count,
            paths.as_mut_ptr(),
            &mut modes,
            info.as_mut_ptr(),
            std::ptr::null_mut(),
        ) != 0
        {
            return;
        }
        for path in paths.into_iter().take(count as usize) {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: std::mem::size_of_val(&source) as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            let id = wide_string(&source.viewGdiDeviceName);
            let Some(m) = monitors.iter_mut().find(|m| m.id.eq_ignore_ascii_case(&id)) else {
                continue;
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: std::mem::size_of_val(&target) as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            };
            if DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            let label = wide_string(&target.monitorFriendlyDeviceName);
            if !label.is_empty() {
                m.name = label.clone();
                m.device = format!(
                    "output:{}:{}:{}",
                    path.targetInfo.id, target.outputTechnology, label
                );
            }
        }
    }
}

pub fn list() -> Vec<MonitorInfo> {
    let mut collect = Collect {
        monitors: Vec::new(),
    };
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(monitor_callback),
            &mut collect as *mut _ as LPARAM,
        );
    }
    identify_outputs(&mut collect.monitors);
    collect.monitors.sort_by_key(|m| (!m.primary, m.x, m.y));
    collect.monitors
}

fn target_origin(id: &str) -> (i32, i32) {
    let monitors = list();
    monitors
        .iter()
        .find(|m| m.id == id)
        .or_else(|| monitors.iter().find(|m| m.primary))
        .map(|m| (m.x, m.y))
        .unwrap_or((0, 0))
}

struct MoveContext {
    pid: u32,
    x: i32,
    y: i32,
    moved: bool,
    /// The window is already on the display the profile asks for.
    settled: bool,
}

unsafe extern "system" fn window_callback(hwnd: HWND, data: LPARAM) -> BOOL {
    let context = &mut *(data as *mut MoveContext);
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != context.pid {
        return 1;
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width < 320 || height < 200 {
        return 1;
    }
    if rect.left == context.x && rect.top == context.y {
        context.settled = true;
        return 0;
    }
    let moved = SetWindowPos(
        hwnd,
        std::ptr::null_mut(),
        context.x,
        context.y,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
    if moved != 0 {
        context.moved = true;
        return 0;
    }
    1
}

/// Ask Windows to put the game's window on the chosen display. A fullscreen
/// swapchain can ignore this, and the layer makes its own borderless window
/// seconds after the first one, so the move is re-applied for as long as the
/// window is not where the profile asks.
pub fn place_game_window(pid: u32, monitor_id: &str) {
    if pid == 0 || monitor_id.is_empty() {
        return;
    }
    let (x, y) = target_origin(monitor_id);
    std::thread::spawn(move || {
        // 90 s: the layer's borderless window can appear well after the
        // first one, and it is created on whatever display it likes.
        for _ in 0..180 {
            let mut context = MoveContext {
                pid,
                x,
                y,
                moved: false,
                settled: false,
            };
            unsafe {
                EnumWindows(Some(window_callback), &mut context as *mut _ as LPARAM);
            }
            if context.settled {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

pub fn device_for(id: &str) -> String {
    list()
        .into_iter()
        .find(|m| m.id.eq_ignore_ascii_case(id))
        .map(|m| m.device)
        .unwrap_or_default()
}
pub fn find_device(identity: &str) -> Option<String> {
    list()
        .into_iter()
        .find(|m| !identity.is_empty() && m.device.eq_ignore_ascii_case(identity))
        .map(|m| m.id)
}
pub fn resolve(id: &str, identity: &str, monitors: &[MonitorInfo]) -> String {
    monitors
        .iter()
        .find(|m| {
            if identity.is_empty() {
                m.id.eq_ignore_ascii_case(id)
            } else {
                m.device.eq_ignore_ascii_case(identity)
            }
        })
        .or_else(|| monitors.iter().find(|m| m.primary))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "primary".into())
}

#[derive(Default)]
struct Window {
    pid: u32,
    handle: isize,
    area: i64,
    rect: RECT,
}
unsafe extern "system" fn largest(hwnd: HWND, data: LPARAM) -> BOOL {
    let v = &mut *(data as *mut Window);
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != v.pid
        || IsWindowVisible(hwnd) == 0
        || windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) != 0
    {
        return 1;
    }
    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect) != 0 {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let size = i64::from(w) * i64::from(h);
        if w >= 640 && h >= 360 && size > v.area {
            v.handle = hwnd as isize;
            v.rect = rect;
            v.area = size;
        }
    }
    1
}
fn contains(m: &MonitorInfo, x: i32, y: i32) -> bool {
    x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height
}
// NativeDirect acknowledges the output before creating its actual borderless HWND.
// Observe only during startup. Stop after a stable window, never chase a manual move.
pub fn watch_startup(pid: u32, id: &str, borderless: bool, report: std::path::PathBuf) {
    if pid == 0 || id.is_empty() {
        return;
    }
    let Some(target) = list().into_iter().find(|m| m.id == id) else {
        return;
    };
    std::thread::spawn(move || {
        let mut stable = 0;
        let mut previous = 0;
        let mut moves = 0;
        let mut actual = None;
        for _ in 0..180 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if crate::LAST_GAME_PID.load(std::sync::atomic::Ordering::SeqCst) != pid {
                break;
            }
            let mut view = Window {
                pid,
                ..Default::default()
            };
            unsafe {
                EnumWindows(Some(largest), &mut view as *mut _ as LPARAM);
            }
            if view.handle == 0 {
                stable = 0;
                continue;
            }
            if previous != view.handle {
                stable = 0;
                previous = view.handle;
            }
            let r = view.rect;
            let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            actual = Some((x, y));
            if contains(&target, x, y) {
                stable += 1;
                if stable >= 12 {
                    break;
                }
                continue;
            }
            stable = 0;
            if moves >= 5
                || !list()
                    .iter()
                    .any(|m| m.id == target.id && m.x == target.x && m.y == target.y)
            {
                break;
            }
            let flags = SWP_NOACTIVATE | SWP_NOZORDER | if borderless { 0 } else { SWP_NOSIZE };
            unsafe {
                SetWindowPos(
                    view.handle as HWND,
                    std::ptr::null_mut(),
                    target.x,
                    target.y,
                    target.width,
                    target.height,
                    flags,
                );
            }
            moves += 1;
        }
        let output = actual.and_then(|(x, y)| list().into_iter().find(|m| contains(m, x, y)));
        let v = serde_json::json!({"pid":pid,"requested":target.id,"observed_window":output,"moves":moves,"settled":stable>=12});
        let _ = crate::atomic_write(&report, v.to_string().as_bytes());
    });
}
#[test]
fn monitor_reconnect_and_fallback() {
    let make = |n: &str, dev: &str, x: i32| MonitorInfo {
        id: n.into(),
        device: dev.into(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        refresh: 60.,
        primary: x == 0,
        dpi: 96,
        name: String::new(),
    };
    let displays = [make("1", "pc", 0), make("3", "tv", -1920)];
    assert_eq!(resolve("2", "tv", &displays), "3");
    assert_eq!(resolve("2", "tv", &displays[..1]), "1");
    assert_eq!(resolve("3", "", &displays), "3");
    assert!(contains(&displays[1], -960, 540));
    assert!(!contains(&displays[1], 960, 540));
}
