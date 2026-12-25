use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Startup};

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn startup_dir() -> Option<PathBuf> {
    if let Some(p) = unsafe { known_folder_path(&FOLDERID_Startup) } {
        return Some(p);
    }
    std::env::var_os("APPDATA")
        .map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

pub fn startup_lnk_path() -> Option<PathBuf> {
    startup_dir().map(|d| d.join("WinSettingsTray.lnk"))
}

pub fn is_startup_registered() -> bool {
    startup_lnk_path().map(|p| p.is_file()).unwrap_or(false)
}

pub fn set_startup_enabled(enable: bool) -> Result<(), String> {
    let Some(lnk_path) = startup_lnk_path() else {
        return Err("スタートアップフォルダを取得できませんでした".to_string());
    };
    if !enable {
        if lnk_path.is_file() {
            fs::remove_file(&lnk_path)
                .map_err(|e| format!("スタートアップ登録の解除に失敗しました: {e}"))?;
        }
        return Ok(());
    }

    create_or_update_shortcut(&lnk_path, false)
}

/// Ensures the Startup `.lnk` exists and points to the current executable path.
/// Only writes the shortcut when missing or when the portable folder has moved.
pub fn sync_startup_shortcut_if_needed() -> Result<(), String> {
    let Some(lnk_path) = startup_lnk_path() else {
        return Err("スタートアップフォルダを取得できませんでした".to_string());
    };
    create_or_update_shortcut(&lnk_path, true)
}

fn create_or_update_shortcut(lnk_path: &Path, skip_if_matching: bool) -> Result<(), String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("実行ファイルのパスを取得できませんでした: {e}"))?;
    let work_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let ps_esc = |s: &str| s.replace('\'', "''");
    let lnk_str = ps_esc(&lnk_path.to_string_lossy());
    let exe_str = ps_esc(&exe_path.to_string_lossy());
    let dir_str = ps_esc(&work_dir.to_string_lossy());

    let script = if skip_if_matching {
        format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk_str}'); \
             if ($s.TargetPath -ne '{exe_str}' -or $s.WorkingDirectory -ne '{dir_str}') {{ \
               $s.TargetPath = '{exe_str}'; \
               $s.WorkingDirectory = '{dir_str}'; \
               $s.Description = 'WinSettingsTray'; \
               $s.Save() \
             }}"
        )
    } else {
        format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk_str}'); \
             $s.TargetPath = '{exe_str}'; \
             $s.WorkingDirectory = '{dir_str}'; \
             $s.Description = 'WinSettingsTray'; \
             $s.Save()"
        )
    };

    let encoded = encode_powershell_utf16(&script);
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-EncodedCommand",
            &encoded,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("PowerShellの起動に失敗しました: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return if stderr.is_empty() {
            Err("スタートアップ登録に失敗しました".to_string())
        } else {
            Err(format!("スタートアップ登録に失敗しました: {stderr}"))
        };
    }
    Ok(())
}

pub(crate) fn encode_powershell_utf16(script: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }

    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };

        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[b2 & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

unsafe fn known_folder_path(rfid: *const windows_sys::core::GUID) -> Option<PathBuf> {
    let mut ptr: *mut u16 = null_mut();
    let hr = SHGetKnownFolderPath(rfid, 0, null_mut(), &mut ptr);
    if hr >= 0 && !ptr.is_null() {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let path = PathBuf::from(String::from_utf16_lossy(slice));
        CoTaskMemFree(ptr as *const c_void);
        Some(path)
    } else {
        if !ptr.is_null() {
            CoTaskMemFree(ptr as *const c_void);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_utf16le_base64_for_powershell() {
        // "hi" -> UTF-16LE bytes [0x68, 0x00, 0x69, 0x00] -> Base64 "aABpAA=="
        assert_eq!(encode_powershell_utf16("hi"), "aABpAA==");
        assert_eq!(encode_powershell_utf16(""), "");
    }
}
