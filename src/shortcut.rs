use crate::model::{AppResult, ElectronApp};
use std::path::Path;
use uuid::Uuid;

pub fn create_for_app(shortcut: &Path, app: &ElectronApp) -> AppResult<()> {
    create_windows_shortcut(shortcut, app.id)
}

#[cfg(windows)]
fn create_windows_shortcut(shortcut: &Path, app_id: Uuid) -> AppResult<()> {
    use std::{os::windows::process::CommandExt, process::Command, process::Stdio};

    let target_path = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = powershell_literal(&target_path.to_string_lossy());
    let shortcut = powershell_literal(&shortcut.to_string_lossy());
    let working_dir = powershell_literal(
        target_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_string_lossy()
            .as_ref(),
    );
    let script = format!(
        "$shell = New-Object -ComObject WScript.Shell\n\
         $link = $shell.CreateShortcut({shortcut})\n\
         $link.TargetPath = {target}\n\
         $link.Arguments = '--launch {app_id}'\n\
         $link.WorkingDirectory = {working_dir}\n\
         $link.Save()"
    );
    let encoded = encode_powershell(&script);
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(encoded)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Could not create the desktop shortcut: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "PowerShell could not create the shortcut: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn create_windows_shortcut(_shortcut: &Path, _app_id: Uuid) -> AppResult<()> {
    Err("Desktop shortcuts are currently supported on Windows only.".to_owned())
}

#[cfg(windows)]
fn powershell_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(windows)]
fn encode_powershell(script: &str) -> String {
    const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = *chunk.get(1).unwrap_or(&0);
        let c = *chunk.get(2).unwrap_or(&0);
        encoded.push(BASE64[(a >> 2) as usize] as char);
        encoded.push(BASE64[(((a & 0x03) << 4) | (b >> 4)) as usize] as char);
        encoded.push(if chunk.len() > 1 {
            BASE64[(((b & 0x0f) << 2) | (c >> 6)) as usize] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            BASE64[(c & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    encoded
}
