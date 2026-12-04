//! Turn the OS-wide HTTP/HTTPS proxy on/off (macOS via `networksetup`).

use anyhow::{Result, bail};

#[cfg(target_os = "macos")]
fn services() -> Result<Vec<String>> {
    let out = std::process::Command::new("networksetup").arg("-listallnetworkservices").output()?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1) // "An asterisk (*) denotes that a network service is disabled."
        .filter(|l| !l.trim().is_empty() && !l.starts_with('*'))
        .map(|l| l.trim().to_string())
        .collect())
}

#[cfg(target_os = "macos")]
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(target_os = "macos")]
pub fn set(enabled: bool, port: u16) -> Result<()> {
    let mut cmds = Vec::new();
    for s in services()? {
        let q = sh_quote(&s);
        if enabled {
            cmds.push(format!("networksetup -setwebproxy {q} 127.0.0.1 {port}"));
            cmds.push(format!("networksetup -setsecurewebproxy {q} 127.0.0.1 {port}"));
        } else {
            cmds.push(format!("networksetup -setwebproxystate {q} off"));
            cmds.push(format!("networksetup -setsecurewebproxystate {q} off"));
        }
    }
    if cmds.is_empty() {
        bail!(crate::tr!("No network service found", "Không tìm thấy network service nào"));
    }
    let script = cmds.join(" && ");
    let ok = std::process::Command::new("sh").args(["-c", &script]).output().map(|o| o.status.success()).unwrap_or(false);
    if ok && status(port) == enabled {
        return Ok(());
    }
    // Fallback: ask for admin rights once via the standard macOS prompt.
    let apple = format!(
        "do shell script \"{}\" with administrator privileges",
        script.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let out = std::process::Command::new("osascript").args(["-e", &apple]).output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!(crate::tr!("Could not change the system proxy: {err}", "Không đổi được proxy hệ thống: {err}"));
    }
    Ok(())
}

/// True when the system HTTP proxy currently points at 127.0.0.1:`port`.
#[cfg(target_os = "macos")]
pub fn status(port: u16) -> bool {
    let Ok(out) = std::process::Command::new("scutil").arg("--proxy").output() else { return false };
    let text = String::from_utf8_lossy(&out.stdout);
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key).map(|r| r.trim().trim_start_matches(':').trim().to_string()))
    };
    get("HTTPEnable").as_deref() == Some("1")
        && get("HTTPPort").as_deref() == Some(&port.to_string())
        && matches!(get("HTTPProxy").as_deref(), Some("127.0.0.1") | Some("localhost"))
}

#[cfg(not(target_os = "macos"))]
pub fn set(_enabled: bool, _port: u16) -> Result<()> {
    bail!(crate::tr!("Automatic system proxy is macOS-only for now", "Tự bật proxy hệ thống hiện chỉ hỗ trợ macOS"))
}

#[cfg(not(target_os = "macos"))]
pub fn status(_port: u16) -> bool {
    false
}
