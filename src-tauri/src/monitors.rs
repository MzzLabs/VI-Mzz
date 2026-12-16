//! Monitors the launcher can place the game on, and the best-effort move of
//! the game window once it exists. Reading the displays is exact; moving a
//! fullscreen window is a request Windows may refuse, so the launch profile
//! keeps the primary display as an explicit fallback.

use serde::Serialize;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DISPLAY_DEVICEW,
    DEVMODEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, SetWindowPos, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER,
};

#[derive(Clone, Debug, Serialize)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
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
    let mut display = DISPLAY_DEVICEW::default();
    display.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
    if info.szDevice[0] != 0
        && EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut display, 0) != 0
    {
        name = wide_string(&display.DeviceString);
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

pub fn list() -> Vec<MonitorInfo> {
    let mut collect = Collect { monitors: Vec::new() };
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(monitor_callback),
            &mut collect as *mut _ as LPARAM,
        );
    }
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
            let mut context = MoveContext { pid, x, y, moved: false, settled: false };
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
