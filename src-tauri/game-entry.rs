#![windows_subsystem = "windows"]

use std::{io, process::Command};

fn launch() -> io::Result<()> {
    let entry = std::env::current_exe()?;
    let directory = entry.parent().ok_or(io::Error::other("Dossier d’installation introuvable."))?;
    let launcher = directory.join("vi-mzz-launcher.exe");
    Command::new(launcher)
        .args(["--launch-game", "--background"])
        .current_dir(directory)
        .spawn()?;
    Ok(())
}

#[cfg(windows)]
fn show_error(message: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, style: u32) -> i32;
    }
    let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "VI Mzz Launcher".encode_utf16().chain(Some(0)).collect();
    // SAFETY: both UTF-16 buffers are null-terminated and live for the duration of the call.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10); }
}

fn main() {
    if let Err(error) = launch() {
        #[cfg(windows)]
        show_error(&format!("Impossible d’ouvrir VI Mzz Launcher. {error}"));
        std::process::exit(1);
    }
}
