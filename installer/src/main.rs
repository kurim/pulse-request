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

#[cfg(not(windows))]
fn main() {
    eprintln!("PulseRequest setup runs on Windows only.");
}
