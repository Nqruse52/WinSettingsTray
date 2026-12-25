use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Builds the raw argument string passed to `cmd.exe` so targets containing spaces or cmd
/// metacharacters (`&`, `|`, `^`, `(`, `)`) are safely quoted.
pub(crate) fn build_start_raw_args(target: &str, args: &str) -> Option<String> {
    let target_clean = target.trim().replace('"', "");
    if target_clean.is_empty() {
        return None;
    }

    let args_trimmed = args.trim();
    if args_trimmed.is_empty() {
        Some(format!("/D /C start \"\" \"{target_clean}\""))
    } else {
        Some(format!("/D /C start \"\" \"{target_clean}\" {args_trimmed}"))
    }
}

/// Launches an ms-settings: URI, .cpl, .msc, executable, file, or URL via a detached cmd call
/// so heavy ShellExecute/COM DLLs are not loaded into the resident tray process.
pub fn open_target(target: &str, args: &str) -> Result<(), String> {
    let Some(raw) = build_start_raw_args(target, args) else {
        return Ok(());
    };

    let mut cmd = Command::new("cmd.exe");
    cmd.raw_arg(&raw);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("ターゲットの起動に失敗しました ({target}): {e}"))
}

/// Opens a folder using the user's default file manager via cmd start.
pub fn open_folder(path: &Path) -> Result<(), String> {
    let target = path.to_string_lossy();
    open_target(&target, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_url_with_ampersand_safely() {
        let raw = build_start_raw_args("https://example.com/search?a=1&b=2", "").unwrap();
        assert_eq!(raw, "/D /C start \"\" \"https://example.com/search?a=1&b=2\"");
    }

    #[test]
    fn appends_optional_args() {
        let raw = build_start_raw_args("C:\\Tools\\My App.exe", "--flag value").unwrap();
        assert_eq!(raw, "/D /C start \"\" \"C:\\Tools\\My App.exe\" --flag value");
    }

    #[test]
    fn strips_embedded_quotes_and_ignores_blank() {
        assert_eq!(build_start_raw_args("   ", ""), None);
        let raw = build_start_raw_args("\"ms-settings:display\"", "").unwrap();
        assert_eq!(raw, "/D /C start \"\" \"ms-settings:display\"");
    }
}
