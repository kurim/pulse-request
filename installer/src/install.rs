//! Per-user install, update and uninstall (no admin). Windows only.
use std::{
    env, fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};
use winreg::{enums::*, RegKey};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const EXE: &str = "pulse-request.exe";
const UNINSTALLER: &str = "Uninstall.exe";
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PulseRequest";
const APP_ID: &str = "de.kurim.pulserequest";
const NO_WINDOW: u32 = 0x0800_0000;
const DETACHED: u32 = 0x0000_0008;
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

pub type Progress<'a> = &'a dyn Fn(f32, &str);

pub struct Options {
    pub desktop: bool,
    pub launch: bool,
    pub purge: bool,
}

fn key() -> Option<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).ok()
}

pub fn installed_version() -> Option<String> {
    key()?.get_value("DisplayVersion").ok()
}

pub fn install_dir() -> PathBuf {
    let existing: Option<String> = key().and_then(|k| k.get_value("InstallLocation").ok());
    match existing.filter(|s| !s.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Programs")
            .join("PulseRequest"),
    }
}

fn hidden(cmd: &mut Command) -> &mut Command {
    cmd.creation_flags(NO_WINDOW)
}

fn powershell(script: &str, envs: &[(&str, &str)]) {
    let mut c = Command::new("powershell");
    c.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]);
    for (k, v) in envs {
        c.env(k, v);
    }
    let _ = hidden(&mut c).status();
}

/// The old Tauri NSIS install registered a plain `uninstall.exe` without our `/uninstall` argument.
fn nsis_uninstaller() -> Option<PathBuf> {
    let s: String = key()?.get_value("UninstallString").ok()?;
    if s.to_lowercase().contains("/uninstall") {
        return None;
    }
    let p = PathBuf::from(s.trim().trim_matches('"'));
    p.is_file().then_some(p)
}

fn unpack() -> Result<Vec<u8>, String> {
    if PAYLOAD.len() < 16 {
        return Err("Dieses Setup enthält keine App (ohne PULSE_PAYLOAD gebaut).".into());
    }
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(PAYLOAD)
        .read_to_end(&mut out)
        .map_err(|e| format!("Payload defekt: {e}"))?;
    Ok(out)
}

fn webview2_present() -> bool {
    const ID: &str = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [
        (HKEY_LOCAL_MACHINE, format!(r"SOFTWARE\WOW6432Node\{ID}")),
        (HKEY_LOCAL_MACHINE, format!(r"SOFTWARE\{ID}")),
        (HKEY_CURRENT_USER, format!(r"Software\{ID}")),
    ]
    .iter()
    .any(|(h, p)| {
        RegKey::predef(*h)
            .open_subkey(p)
            .and_then(|k| k.get_value::<String, _>("pv"))
            .is_ok_and(|v| !v.is_empty() && v != "0.0.0.0")
    })
}

/// Downloads Microsoft's evergreen bootstrapper (curl.exe ships with Windows 10 1803+) and installs it silently.
fn ensure_webview2() -> Result<(), String> {
    if webview2_present() {
        return Ok(());
    }
    let tmp = env::temp_dir().join("MicrosoftEdgeWebview2Setup.exe");
    let ok = hidden(
        Command::new("curl.exe")
            .args(["-L", "-f", "-s", "-o"])
            .arg(&tmp)
            .arg("https://go.microsoft.com/fwlink/p/?LinkId=2124703"),
    )
    .status()
    .is_ok_and(|s| s.success());
    if !ok {
        return Err("WebView2 konnte nicht heruntergeladen werden. Bitte die „Evergreen Runtime“ von Microsoft installieren.".into());
    }
    let _ = hidden(Command::new(&tmp).args(["/silent", "/install"])).status();
    let _ = fs::remove_file(&tmp);
    if webview2_present() {
        Ok(())
    } else {
        Err("WebView2 konnte nicht installiert werden.".into())
    }
}

pub fn install(o: &Options, progress: Progress) -> Result<(), String> {
    let dir = install_dir();
    let exe = dir.join(EXE);

    progress(0.05, "Alte Installation prüfen …");
    let migrated = match nsis_uninstaller() {
        Some(u) => {
            let mut c = Command::new(&u);
            // `_?=` keeps the uninstaller in place and makes it synchronous.
            c.arg("/S").arg(format!(
                "_?={}",
                u.parent().unwrap_or(Path::new("")).display()
            ));
            let _ = hidden(&mut c).status();
            let _ = fs::remove_file(&u);
            let _ = fs::remove_dir(u.parent().unwrap_or(Path::new("")));
            true
        }
        None => false,
    };

    progress(0.15, "Dateien entpacken …");
    let bytes = unpack()?;
    retry(|| fs::create_dir_all(&dir)).map_err(|e| format!("Ordner {}: {e}", dir.display()))?;

    progress(0.4, "PulseRequest kopieren …");
    // A running exe can be renamed but not overwritten (the app is still closing during an update).
    let old = dir.join(format!("{EXE}.old"));
    let _ = fs::remove_file(&old);
    if exe.exists() {
        retry(|| fs::rename(&exe, &old))
            .map_err(|e| format!("Alte {EXE} lässt sich nicht ersetzen: {e}"))?;
    }
    // the NSIS uninstaller or the closing app may still hold the folder for a moment
    retry(|| fs::write(&exe, &bytes)).map_err(|e| format!("{}: {e}", exe.display()))?;
    let _ = fs::remove_file(&old);

    progress(0.6, "Deinstallationsprogramm anlegen …");
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let un = dir.join(UNINSTALLER);
    if me != un {
        let _ = fs::remove_file(&un);
        fs::copy(&me, &un).map_err(|e| format!("{}: {e}", un.display()))?;
    }

    progress(0.7, "WebView2 prüfen …");
    let wv = ensure_webview2();

    progress(0.85, "Verknüpfungen anlegen …");
    let lnk = PathBuf::from(env::var_os("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Windows\Start Menu\Programs\PulseRequest.lnk");
    let script = r"$w = New-Object -ComObject WScript.Shell
$l = @($env:PR_LNK)
if ($env:PR_DESKTOP -eq '1') { $l += Join-Path ([Environment]::GetFolderPath('Desktop')) 'PulseRequest.lnk' }
foreach ($p in $l) { $s = $w.CreateShortcut($p); $s.TargetPath = $env:PR_EXE; $s.WorkingDirectory = $env:PR_DIR; $s.Save() }";
    powershell(
        script,
        &[
            ("PR_LNK", &lnk.to_string_lossy()),
            ("PR_EXE", &exe.to_string_lossy()),
            ("PR_DIR", &dir.to_string_lossy()),
            ("PR_DESKTOP", if o.desktop || migrated { "1" } else { "0" }),
        ],
    );

    progress(0.95, "In Windows eintragen …");
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(KEY)
        .map_err(|e| e.to_string())?;
    let un_s = un.to_string_lossy();
    let set = |n: &str, v: &str| k.set_value(n, &v).map_err(|e| e.to_string());
    set("DisplayName", "PulseRequest")?;
    set("DisplayVersion", VERSION)?;
    set("Publisher", "PulseRequest")?;
    set("DisplayIcon", &exe.to_string_lossy())?;
    set("InstallLocation", &dir.to_string_lossy())?;
    set("UninstallString", &format!("\"{un_s}\" /uninstall"))?;
    set("QuietUninstallString", &format!("\"{un_s}\" /uninstall /S"))?;
    set("URLInfoAbout", "https://github.com/kurim/pulse-request")?;
    k.set_value("NoModify", &1u32).map_err(|e| e.to_string())?;
    k.set_value("NoRepair", &1u32).map_err(|e| e.to_string())?;
    k.set_value(
        "EstimatedSize",
        &((fs::metadata(&exe).map_or(0, |m| m.len()) / 1024) as u32),
    )
    .map_err(|e| e.to_string())?;

    if o.launch {
        let _ = Command::new(&exe)
            .current_dir(&dir)
            .creation_flags(DETACHED)
            .spawn();
    }
    progress(1.0, "Fertig");
    wv
}

pub fn uninstall(o: &Options, progress: Progress) -> Result<(), String> {
    let dir = install_dir();
    progress(0.1, "PulseRequest beenden …");
    let _ = hidden(Command::new("taskkill").args(["/F", "/IM", EXE])).status();
    thread::sleep(Duration::from_millis(500));

    progress(0.4, "Dateien entfernen …");
    let exe = dir.join(EXE);
    if exe.exists() {
        retry(|| fs::remove_file(&exe)).map_err(|e| format!("{}: {e}", exe.display()))?;
    }
    let _ = fs::remove_file(dir.join(format!("{EXE}.old")));

    progress(0.6, "Verknüpfungen entfernen …");
    powershell(
        r"Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\PulseRequest.lnk'), (Join-Path ([Environment]::GetFolderPath('Desktop')) 'PulseRequest.lnk')",
        &[],
    );
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY);

    if o.purge {
        progress(0.8, "Einstellungen und Daten löschen …");
        for v in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(b) = env::var_os(v) {
                let _ = fs::remove_dir_all(PathBuf::from(b).join(APP_ID));
            }
        }
    }

    // The running uninstaller cannot delete itself: let cmd do it after we exit.
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let cmd = format!(
        "ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"",
        me.display(),
        dir.display()
    );
    let _ = Command::new("cmd")
        .args(["/C", &cmd])
        .creation_flags(NO_WINDOW | DETACHED)
        .spawn();
    progress(1.0, "Fertig");
    Ok(())
}

fn retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut last = f();
    for _ in 0..40 {
        if last.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
        last = f();
    }
    last
}
