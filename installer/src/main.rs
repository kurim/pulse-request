#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! PulseRequest setup. No switch = window. Switches (case-insensitive):
//! `/S` or `/P` silent (also what the in-app updater passes), `/UPDATE` start the app afterwards,
//! `/uninstall` remove, `/desktop` desktop shortcut, `/purge` also delete settings and data.

#[cfg(windows)]
mod install;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    std::panic::set_hook(Box::new(|i| fail(&format!("Unerwarteter Fehler: {i}"))));
    let a: Vec<String> = std::env::args().skip(1).map(|s| s.to_lowercase()).collect();
    let has = |f: &str| a.iter().any(|x| x == f);
    let opts = install::Options {
        desktop: has("/desktop"),
        launch: has("/update") || has("/launch"),
        purge: has("/purge"),
    };
    if has("/s") || has("/p") || has("/silent") {
        let r = if has("/uninstall") {
            install::uninstall(&opts, &|_, _| {})
        } else {
            install::install(&opts, &|_, _| {})
        };
        if let Err(e) = r {
            let _ = std::fs::write(std::env::temp_dir().join("PulseRequest-setup.log"), e);
            std::process::exit(1);
        }
        return;
    }
    ui::run(has("/uninstall"));
}

/// Windows-subsystem exe: without this a startup failure would be invisible.
#[cfg(windows)]
pub fn fail(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let _ = std::fs::write(std::env::temp_dir().join("PulseRequest-setup.log"), msg);
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            w(msg).as_ptr(),
            w("PulseRequest Setup").as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

#[cfg(not(windows))]
fn main() {
    eprintln!("PulseRequest setup runs on Windows only.");
}
