//! Windows HUD for native LMB and Continued. No hooks or writes to saves.
use super::{card, record_evidence, trophies, Session};
use std::{
    collections::HashMap,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(crate) fn start_lmb(pid: u32, root: PathBuf, data: PathBuf) {
    let event = if data.starts_with(crate::continued::base(&root)) {
        "Vodka Continued save commit"
    } else {
        "LMB save commit"
    };
    let (cards, receiver) = mpsc::sync_channel(55);
    std::thread::spawn(move || unsafe { overlay(pid, receiver) });
    std::thread::spawn(move || {
        use notify::{RecursiveMode, Watcher};
        let (wake, events) = mpsc::sync_channel(1);
        let Ok(mut watcher) =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                if result.is_ok_and(|event| trophies::save_event(&event)) {
                    let _ = wake.try_send(());
                }
            })
        else {
            return;
        };
        if watcher.watch(&data, RecursiveMode::Recursive).is_err() {
            return;
        }
        let mut session = Session::default();
        let base = trophies::view(&data, &root, None, false);
        let mut prior: HashMap<_, _> = base
            .slots
            .iter()
            .filter(|s| s.profile == "7952987A")
            .map(|s| (s.slot.clone(), (s.version, s.sha256.clone())))
            .collect();
        let known = trophies::known_ids(&root, "7952987A");
        session.record(
            "7952987A",
            known.into_iter().chain(
                base.trophies
                    .into_iter()
                    .filter(|t| t.state == "obtained")
                    .map(|t| t.id),
            ),
            base.stats.detailed || super::empty_profile(&data),
        );
        let active = || {
            crate::LAST_GAME_PID.load(std::sync::atomic::Ordering::SeqCst) == pid
                && crate::process_alive(pid)
        };
        while active() {
            if events.recv_timeout(Duration::from_secs(2)).is_err() {
                continue;
            }
            // Wait for quiet, then validate the exact commit a second time during decode.
            while events.recv_timeout(Duration::from_millis(1500)).is_ok() && active() {}
            if !active() {
                break;
            }
            for slot in trophies::save_slots(&data)
                .into_iter()
                .rev()
                .filter(|s| s.profile == "7952987A")
            {
                if slot.version == 0
                    || prior
                        .get(&slot.slot)
                        .is_some_and(|(v, sha)| *v >= slot.version || sha == &slot.sha256)
                {
                    continue;
                }
                let Some(view) =
                    trophies::committed_view(&data, &root, &slot.slot, slot.version.into())
                else {
                    continue;
                };
                if !view.stats.detailed
                    || !view.save.as_ref().is_some_and(|s| s.sha256 == slot.sha256)
                {
                    continue;
                }
                let saved = trophies::known_ids(&root, &slot.profile);
                if !view.current_awards.iter().all(|id| saved.contains(id)) {
                    continue;
                }
                prior.insert(slot.slot.clone(), (slot.version, slot.sha256.clone()));
                let ids = session.record(&slot.profile, view.current_awards.into_iter(), true);
                if ids.is_empty() {
                    continue;
                }
                let _ = record_evidence(
                    &root,
                    serde_json::json!({"event":event,"slot":slot.slot,"version":slot.version,"sha256":slot.sha256,"new_ids":ids}),
                );
                for id in ids {
                    if let Ok(bytes) = card(&id) {
                        let _ = cards.try_send(bytes);
                    }
                }
            }
        }
    });
}

fn pixels(src: &[u8], width: usize) -> Vec<u8> {
    let height = src.len() / (652 * 4);
    let mut out = Vec::with_capacity(width * width * height / 652 * 4);
    for y in 0..(height * width / 652) {
        for x in 0..width {
            let at = ((y * 652 / width) * 652 + x * 652 / width) * 4;
            let a = src[at + 3];
            let mul = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            out.extend_from_slice(&[mul(src[at + 2]), mul(src[at + 1]), mul(src[at]), a]);
        }
    }
    out
}

// All HWND/GDI ownership remains on this thread. Windows retains the submitted bitmap.
unsafe fn draw(hwnd: HWND, game: HWND, src: &[u8]) -> bool {
    let mut rect = RECT::default();
    if GetClientRect(game, &mut rect) == 0 || rect.right < 320 || rect.bottom < 160 {
        return false;
    }
    let mut at = POINT::default();
    if ClientToScreen(game, &mut at) == 0 {
        return false;
    }
    let width = (rect.right / 3).clamp(280, 652);
    let bgra = pixels(src, width as usize);
    let size = SIZE {
        cx: width,
        cy: (bgra.len() / 4) as i32 / width,
    };
    let inset = (rect.right / 60).clamp(8, 50);
    at.x += rect.right - width - inset;
    at.y += inset;
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width;
    bmi.bmiHeader.biHeight = -size.cy;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return false;
    }
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() {
        DeleteDC(dc);
        return false;
    }
    let previous = SelectObject(dc, bmp);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = if bits.is_null() || previous.is_null() {
        false
    } else {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast(), bgra.len());
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &at,
            &size,
            dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    };
    SelectObject(dc, previous);
    DeleteObject(bmp);
    DeleteDC(dc);
    if ok {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    ok
}

unsafe fn overlay(pid: u32, cards: mpsc::Receiver<Vec<u8>>) {
    let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if process.is_null() {
        return;
    }
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class.as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        null_mut(),
        null(),
    );
    if hwnd.is_null() {
        CloseHandle(process);
        return;
    }
    let mut msg = MSG::default();
    let mut until = None;
    let mut held = false;
    while WaitForSingleObject(process, 40) == WAIT_TIMEOUT {
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let game = GetForegroundWindow();
        let mut owner = 0;
        GetWindowThreadProcessId(game, &mut owner);
        if owner != pid || until.is_some_and(|t| Instant::now() >= t) {
            if until.take().is_some() {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
        if owner != pid {
            held = false;
            continue;
        }
        let pressed = GetAsyncKeyState(VK_CONTROL as i32) < 0
            && GetAsyncKeyState(VK_SHIFT as i32) < 0
            && GetAsyncKeyState(VK_F8 as i32) < 0;
        if until.is_none() {
            let next = if pressed && !held {
                Some(include_bytes!("../data/vice-preview.rgba").to_vec())
            } else {
                cards.try_recv().ok()
            };
            if let Some(bytes) = next {
                if draw(hwnd, game, &bytes) {
                    until = Some(Instant::now() + Duration::from_secs(4))
                }
            }
        }
        held = pressed;
    }
    DestroyWindow(hwnd);
    CloseHandle(process);
}

#[cfg(test)]
mod tests {
    #[test]
    fn preview_matches_layered_window_format() {
        let mut src = vec![0u8; 652 * 112 * 4];
        src[..4].copy_from_slice(&[255, 128, 0, 128]);
        let result = super::pixels(&src, 652);
        assert_eq!(&result[..4], &[0, 64, 128, 128]);
        assert_eq!(super::pixels(&src, 326).len(), 326 * 56 * 4);
    }
}
