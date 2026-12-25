use crate::config::{
    ensure_config_file, get_exe_dir, load_config, load_or_init_config, save_config, MenuEntry,
};
use crate::util::wide;
use crate::{icon, launcher, startup};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForSystem, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    TrackPopupMenuEx, TranslateMessage, GWLP_USERDATA, HICON, HMENU, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG,
    SM_CXICON, SM_CXSMICON, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_DESTROY,
    WM_DPICHANGED, WM_ENDSESSION, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WNDCLASSEXW, WS_OVERLAPPED,
};

const TRAY_HOST_CLASS: &str = "WinSettingsTrayHost";
const WM_TRAY_CALLBACK: u32 = WM_APP + 20;

const CMD_OPEN_CONFIG: usize = 1001;
const CMD_OPEN_FOLDER: usize = 1002;
const CMD_VALIDATE_CONFIG: usize = 1003;
const CMD_TOGGLE_STARTUP: usize = 1004;
const CMD_EXIT: usize = 1005;
const CMD_SHOW_CONFIG_ERROR: usize = 1006;
const CMD_ITEM_BASE: usize = 2000;

struct TrayState {
    hwnd: HWND,
    icon_big: HICON,
    icon_small: HICON,
    icon_dpi: u32,
    light_taskbar: bool,
    exe_dir: PathBuf,
    tray_icon_added: bool,
    msg_taskbar_created: u32,
}

struct MenuAction {
    target: String,
    args: String,
}

/// Returns unused physical memory pages (working set) to Windows.
fn trim_working_set() -> bool {
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) != 0 }
}

unsafe fn current_system_dpi() -> u32 {
    let dpi = GetDpiForSystem();
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

unsafe fn create_themed_icons(dpi: u32, light_taskbar: bool) -> (HICON, HICON) {
    let big_sz = GetSystemMetricsForDpi(SM_CXICON, dpi).max(32);
    let small_sz = GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16);
    let icon_big = icon::create_app_icon(big_sz, light_taskbar);
    let icon_small = icon::create_app_icon(small_sz, light_taskbar);
    (icon_big, icon_small)
}

pub fn run_app() {
    unsafe {
        let cls_w = wide(TRAY_HOST_CLASS);
        if !FindWindowW(cls_w.as_ptr(), null()).is_null() {
            return;
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let exe_dir = match get_exe_dir() {
            Ok(d) => d,
            Err(_) => return,
        };

        let initial_config = load_or_init_config(&exe_dir);
        if initial_config.startup_enabled {
            std::thread::spawn(|| {
                let _ = startup::sync_startup_shortcut_if_needed();
            });
        }
        drop(initial_config);

        let hinstance = GetModuleHandleW(null());
        let icon_dpi = current_system_dpi();
        let light_taskbar = icon::is_system_light_theme();
        let (icon_big, icon_small) = create_themed_icons(icon_dpi, light_taskbar);

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon_big,
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_w.as_ptr(),
            hIconSm: icon_small,
        };
        if RegisterClassExW(&wc) == 0 {
            destroy_icons(icon_big, icon_small);
            return;
        }

        let tray_hwnd = CreateWindowExW(
            0,
            cls_w.as_ptr(),
            wide("WinSettingsTray").as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if tray_hwnd.is_null() {
            destroy_icons(icon_big, icon_small);
            return;
        }

        let msg_taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());

        let mut state = Box::new(TrayState {
            hwnd: tray_hwnd,
            icon_big,
            icon_small,
            icon_dpi,
            light_taskbar,
            exe_dir,
            tray_icon_added: false,
            msg_taskbar_created,
        });
        sync_tray(&mut state);

        let state_ptr = Box::into_raw(state);
        set_window_long_ptr(tray_hwnd, GWLP_USERDATA, state_ptr as isize);

        trim_working_set();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        set_window_long_ptr(tray_hwnd, GWLP_USERDATA, 0);
        let boxed = Box::from_raw(state_ptr);
        destroy_icons(boxed.icon_big, boxed.icon_small);
    }
}

unsafe fn destroy_icons(big: HICON, small: HICON) {
    if !big.is_null() {
        DestroyIcon(big);
    }
    if !small.is_null() {
        DestroyIcon(small);
    }
}

unsafe fn refresh_icons_if_needed(state: &mut TrayState, force: bool) {
    let dpi = current_system_dpi();
    let light = icon::is_system_light_theme();
    if !force && dpi == state.icon_dpi && light == state.light_taskbar {
        return;
    }

    let (new_big, new_small) = create_themed_icons(dpi, light);
    let old_big = state.icon_big;
    let old_small = state.icon_small;
    state.icon_big = new_big;
    state.icon_small = new_small;
    state.icon_dpi = dpi;
    state.light_taskbar = light;

    sync_tray(state);
    destroy_icons(old_big, old_small);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = get_window_long_ptr(hwnd, GWLP_USERDATA) as *mut TrayState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    if state.msg_taskbar_created != 0 && msg == state.msg_taskbar_created {
        state.tray_icon_added = false;
        refresh_icons_if_needed(state, true);
        trim_working_set();
        return 0;
    }

    match msg {
        WM_TRAY_CALLBACK => {
            let ev = (lparam & 0xFFFF) as u32;
            match ev {
                WM_LBUTTONUP => {
                    handle_left_click(state);
                    trim_working_set();
                }
                WM_RBUTTONUP => {
                    show_tray_menu(state);
                    trim_working_set();
                }
                _ => {}
            }
            0
        }
        WM_SETTINGCHANGE | WM_DPICHANGED => {
            refresh_icons_if_needed(state, false);
            trim_working_set();
            0
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                remove_tray_icon(state);
            }
            0
        }
        WM_DESTROY => {
            remove_tray_icon(state);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_left_click(state: &mut TrayState) {
    if let Ok(config) = load_config(&state.exe_dir) {
        if let Some(target) = config.left_click_target.as_deref() {
            let trimmed = target.trim();
            if !trimmed.is_empty() {
                let args = config.left_click_args.as_deref().unwrap_or("");
                if let Err(err) = launcher::open_target(trimmed, args) {
                    show_message_box(state.hwnd, "WinSettingsTray - 起動エラー", &err, true);
                }
                return;
            }
        }
    }
    show_tray_menu(state);
}

unsafe fn sync_tray(state: &mut TrayState) {
    let tip = "WinSettingsTray - Windows 設定ランチャー";

    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = state.hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    nid.hIcon = if !state.icon_small.is_null() {
        state.icon_small
    } else {
        state.icon_big
    };
    let tip_w: Vec<u16> = tip.encode_utf16().collect();
    let copy_len = tip_w.len().min(nid.szTip.len() - 1);
    nid.szTip[..copy_len].copy_from_slice(&tip_w[..copy_len]);

    if state.tray_icon_added {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    } else if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
        state.tray_icon_added = true;
    }
}

unsafe fn remove_tray_icon(state: &mut TrayState) {
    if !state.tray_icon_added {
        return;
    }
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = state.hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
    state.tray_icon_added = false;
}

unsafe fn show_tray_menu(state: &mut TrayState) {
    let cfg_res = load_config(&state.exe_dir);

    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return;
    }

    let mut actions: Vec<MenuAction> = Vec::new();
    let mut has_top_items = false;

    match &cfg_res {
        Ok(config) => {
            if append_entries(hmenu, &config.pinned, &mut actions) > 0 {
                has_top_items = true;
            }

            if !config.categories.is_empty() {
                let mut added_category = false;
                for cat in &config.categories {
                    if cat.name.trim().is_empty() || cat.items.is_empty() {
                        continue;
                    }
                    let sub = CreatePopupMenu();
                    if sub.is_null() {
                        continue;
                    }
                    let count = append_entries(sub, &cat.items, &mut actions);
                    if count == 0 {
                        DestroyMenu(sub);
                        continue;
                    }
                    if has_top_items && !added_category {
                        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
                    }
                    let title = escape_menu_text(&cat.name);
                    AppendMenuW(hmenu, MF_POPUP, sub as usize, wide(&title).as_ptr());
                    added_category = true;
                    has_top_items = true;
                }
            }
        }
        Err(_) => {
            AppendMenuW(
                hmenu,
                MF_STRING,
                CMD_SHOW_CONFIG_ERROR,
                wide("config.json の読み込みエラー（クリックで詳細）").as_ptr(),
            );
            has_top_items = true;
        }
    }

    if has_top_items {
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
    }

    AppendMenuW(
        hmenu,
        MF_STRING,
        CMD_OPEN_CONFIG,
        wide("config.json を開く").as_ptr(),
    );
    AppendMenuW(
        hmenu,
        MF_STRING,
        CMD_OPEN_FOLDER,
        wide("設定フォルダを開く").as_ptr(),
    );
    AppendMenuW(
        hmenu,
        MF_STRING,
        CMD_VALIDATE_CONFIG,
        wide("設定を検証・再読み込み").as_ptr(),
    );

    let startup_on = startup::is_startup_registered();
    let startup_flags = MF_STRING | if startup_on { MF_CHECKED } else { MF_UNCHECKED };
    AppendMenuW(
        hmenu,
        startup_flags,
        CMD_TOGGLE_STARTUP,
        wide("Windows 起動時に常駐").as_ptr(),
    );

    AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
    AppendMenuW(hmenu, MF_STRING, CMD_EXIT, wide("終了").as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(state.hwnd);
    let cmd = TrackPopupMenuEx(
        hmenu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        state.hwnd,
        null(),
    ) as usize;
    PostMessageW(state.hwnd, WM_NULL, 0, 0);
    DestroyMenu(hmenu);

    match cmd {
        CMD_SHOW_CONFIG_ERROR => {
            if let Err(err) = &cfg_res {
                show_message_box(state.hwnd, "WinSettingsTray - config.json エラー", err, true);
            }
        }
        CMD_OPEN_CONFIG => {
            let cfg_path = ensure_config_file(&state.exe_dir);
            if let Err(err) = launcher::open_target(&cfg_path.to_string_lossy(), "") {
                show_message_box(state.hwnd, "WinSettingsTray - 起動エラー", &err, true);
            }
        }
        CMD_OPEN_FOLDER => {
            if let Err(err) = launcher::open_folder(&state.exe_dir) {
                show_message_box(state.hwnd, "WinSettingsTray - 起動エラー", &err, true);
            }
        }
        CMD_VALIDATE_CONFIG => match load_config(&state.exe_dir) {
            Ok(config) => {
                let msg = format!(
                    "config.json の読み込みは正常です。\nピン留め: {} 件 / カテゴリ: {} 件",
                    config.pinned.len(),
                    config.categories.len()
                );
                show_message_box(state.hwnd, "WinSettingsTray - 設定の検証", &msg, false);
            }
            Err(err) => {
                show_message_box(state.hwnd, "WinSettingsTray - config.json エラー", &err, true);
            }
        },
        CMD_TOGGLE_STARTUP => {
            let next = !startup::is_startup_registered();
            if !next {
                match startup::set_startup_enabled(false) {
                    Ok(()) => {
                        if let Ok(mut config) = cfg_res {
                            config.startup_enabled = false;
                            let _ = save_config(&state.exe_dir, &config);
                        }
                    }
                    Err(err) => {
                        show_message_box(state.hwnd, "WinSettingsTray - スタートアップエラー", &err, true);
                    }
                }
            } else {
                if let Ok(mut config) = cfg_res {
                    config.startup_enabled = true;
                    let _ = save_config(&state.exe_dir, &config);
                }
                let exe_dir = state.exe_dir.clone();
                std::thread::spawn(move || {
                    if let Err(err) = startup::set_startup_enabled(true) {
                        if let Ok(mut cfg) = load_config(&exe_dir) {
                            cfg.startup_enabled = false;
                            let _ = save_config(&exe_dir, &cfg);
                        }
                        unsafe {
                            show_message_box(
                                null_mut(),
                                "WinSettingsTray - スタートアップエラー",
                                &err,
                                true,
                            );
                        }
                    }
                });
            }
        }
        CMD_EXIT => {
            remove_tray_icon(state);
            DestroyWindow(state.hwnd);
        }
        id if id >= CMD_ITEM_BASE => {
            let idx = id - CMD_ITEM_BASE;
            if let Some(action) = actions.get(idx) {
                if let Err(err) = launcher::open_target(&action.target, &action.args) {
                    show_message_box(state.hwnd, "WinSettingsTray - 起動エラー", &err, true);
                }
            }
        }
        _ => {}
    }
}

unsafe fn show_message_box(hwnd: HWND, title: &str, text: &str, is_error: bool) {
    let flags = MB_OK | if is_error { MB_ICONERROR } else { MB_ICONINFORMATION };
    MessageBoxW(hwnd, wide(text).as_ptr(), wide(title).as_ptr(), flags);
}

unsafe fn append_entries(hmenu: HMENU, entries: &[MenuEntry], actions: &mut Vec<MenuAction>) -> usize {
    let mut added = 0usize;
    for entry in entries {
        match entry {
            MenuEntry::Separator { separator: true } => {
                if added > 0 {
                    AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
                }
            }
            MenuEntry::Separator { separator: false } => {}
            MenuEntry::Item {
                label,
                target,
                args,
            } => {
                if label.trim().is_empty() || target.trim().is_empty() {
                    continue;
                }
                let id = CMD_ITEM_BASE + actions.len();
                actions.push(MenuAction {
                    target: target.clone(),
                    args: args.clone(),
                });
                let text = escape_menu_text(label);
                AppendMenuW(hmenu, MF_STRING, id, wide(&text).as_ptr());
                added += 1;
            }
        }
    }
    added
}

fn escape_menu_text(s: &str) -> String {
    s.replace('&', "&&")
}

unsafe fn get_window_long_ptr(hwnd: HWND, index: i32) -> isize {
    #[cfg(target_pointer_width = "64")]
    {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, index)
    }
    #[cfg(target_pointer_width = "32")]
    {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, index) as isize
    }
}

unsafe fn set_window_long_ptr(hwnd: HWND, index: i32, val: isize) -> isize {
    #[cfg(target_pointer_width = "64")]
    {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, index, val)
    }
    #[cfg(target_pointer_width = "32")]
    {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, index, val as i32)
            as isize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_ampersands_for_win32_menu() {
        assert_eq!(escape_menu_text("Bluetooth & Devices"), "Bluetooth && Devices");
        assert_eq!(escape_menu_text("A & B & C"), "A && B && C");
        assert_eq!(escape_menu_text("サウンド"), "サウンド");
    }
}
