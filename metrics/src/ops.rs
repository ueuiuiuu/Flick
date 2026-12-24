//! Process and power actions. Everything here is invoked from explicit user
//! actions in the UI (menu items / dialogs), never from the sampler.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, ERROR_NOT_ALL_ASSIGNED, HANDLE, HWND,
    LPARAM, LUID,
};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Shutdown::{
    EWX_FORCEIFHUNG, EWX_LOGOFF, EWX_POWEROFF, EWX_SHUTDOWN, EXIT_WINDOWS_FLAGS, ExitWindowsEx,
    SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_APPLICATION, SHUTDOWN_REASON,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetExitCodeProcess, OpenProcess, OpenProcessToken,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, STARTUPINFOW, TerminateProcess,
};
use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, SW_RESTORE,
    SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn err_text(err: &windows::core::Error) -> String {
    format!("{} (0x{:08X})", err.message(), err.code().0 as u32)
}

fn child_pids(parent: u32) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                if entry.th32ParentProcessID == parent && entry.th32ProcessID != parent {
                    out.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn terminate_one(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|e| format!("打开进程失败：{}", err_text(&e)))?;
        let res = TerminateProcess(h, 1).map_err(|e| format!("结束进程失败：{}", err_text(&e)));
        let _ = CloseHandle(h);
        res
    }
}

/// Force-terminates `pid`.
pub fn terminate(pid: u32) -> Result<(), String> {
    terminate_one(pid)
}

/// Force-terminates the children of `pid` (depth-first), then `pid` itself.
/// Returns the number of processes targeted.
pub fn terminate_tree(pid: u32) -> Result<u32, String> {
    fn collect(pid: u32, out: &mut Vec<u32>) {
        for child in child_pids(pid) {
            collect(child, out);
            out.push(child);
        }
    }
    let mut targets = Vec::new();
    collect(pid, &mut targets);
    targets.push(pid);
    let mut first_err: Option<String> = None;
    let mut count = 0u32;
    for target in targets {
        match terminate_one(target) {
            Ok(()) => count += 1,
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    if count == 0 {
        Err(first_err.unwrap_or_else(|| "没有可结束的进程".to_string()))
    } else {
        Ok(count)
    }
}

const STILL_ACTIVE: u32 = 259;

/// Outcome of a batch process termination attempt.
#[derive(Debug, Clone)]
pub struct BatchKillOutcome {
    pub killed: u32,
    pub failed: u32,
    pub first_error: Option<String>,
}

fn process_children_map() -> HashMap<u32, Vec<u32>> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return children;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                let parent = entry.th32ParentProcessID;
                if pid != parent {
                    children.entry(parent).or_default().push(pid);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    children
}

fn collect_group_targets_from_map(
    pids: &[u32],
    children: Option<&HashMap<u32, Vec<u32>>>,
) -> Vec<u32> {
    let mut seen = HashSet::with_capacity(pids.len());
    let mut targets = Vec::with_capacity(pids.len());
    let Some(children) = children else {
        for &pid in pids {
            if seen.insert(pid) {
                targets.push(pid);
            }
        }
        return targets;
    };

    // Iterative post-order DFS so descendants are terminated before parents
    // without risking stack overflow on deep or cyclic parent links.
    let mut stack: Vec<(u32, bool)> = Vec::with_capacity(pids.len());
    for &pid in pids.iter().rev() {
        stack.push((pid, false));
    }
    while let Some((pid, expanded)) = stack.pop() {
        if expanded {
            targets.push(pid);
            continue;
        }
        if !seen.insert(pid) {
            continue;
        }
        stack.push((pid, true));
        if let Some(kids) = children.get(&pid) {
            for &child in kids.iter().rev() {
                if !seen.contains(&child) {
                    stack.push((child, false));
                }
            }
        }
    }
    targets
}

unsafe fn process_has_exited(handle: HANDLE, pid: u32) -> bool {
    let mut exit_code = 0u32;
    if unsafe { GetExitCodeProcess(handle, &mut exit_code) }.is_ok() {
        return exit_code != STILL_ACTIVE;
    }
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(qh) => {
            let exited = unsafe { GetExitCodeProcess(qh, &mut exit_code) }.is_ok()
                && exit_code != STILL_ACTIVE;
            let _ = unsafe { CloseHandle(qh) };
            exited
        }
        Err(e) => e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
    }
}

fn terminate_for_group(pid: u32) -> Result<(), String> {
    unsafe {
        let h = match OpenProcess(PROCESS_TERMINATE, false, pid) {
            Ok(h) => h,
            Err(e) => {
                if e.code() == ERROR_INVALID_PARAMETER.to_hresult() {
                    return Ok(());
                }
                return Err(format!("打开进程失败：{}", err_text(&e)));
            }
        };
        let res = match TerminateProcess(h, 1) {
            Ok(()) => Ok(()),
            Err(e) => {
                if process_has_exited(h, pid) {
                    Ok(())
                } else {
                    Err(format!("结束进程失败：{}", err_text(&e)))
                }
            }
        };
        let _ = CloseHandle(h);
        res
    }
}

/// Force-terminates all `pids` (and their descendants depth-first when `tree`
/// is true). Sibling/child processes that exit concurrently before the loop
/// reaches them are counted as `killed`.
pub fn terminate_group(pids: &[u32], tree: bool) -> Result<BatchKillOutcome, String> {
    let children = tree.then(process_children_map);
    let targets = collect_group_targets_from_map(pids, children.as_ref());
    let mut killed = 0u32;
    let mut failed = 0u32;
    let mut first_error: Option<String> = None;
    for target in targets {
        match terminate_for_group(target) {
            Ok(()) => killed += 1,
            Err(e) => {
                failed += 1;
                if first_error.is_none() {
                    first_error = Some(e);
                }
            }
        }
    }
    if killed == 0 {
        Err(first_error.unwrap_or_else(|| "没有可结束的进程".to_string()))
    } else {
        Ok(BatchKillOutcome {
            killed,
            failed,
            first_error,
        })
    }
}

// ---------------------------------------------------------------------------
// Switch to process
// ---------------------------------------------------------------------------

struct FindWindowCtx {
    pid: u32,
    best: HWND,
    best_len: i32,
}

unsafe extern "system" fn find_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let ctx = &mut *(lparam.0 as *mut FindWindowCtx);
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == ctx.pid {
                let len = GetWindowTextLengthW(hwnd);
                if len > 0 && len > ctx.best_len {
                    ctx.best = hwnd;
                    ctx.best_len = len;
                }
            }
        }
    }
    BOOL(1)
}

/// Brings the main visible top-level window of `pid` to the foreground.
pub fn switch_to(pid: u32) -> Result<(), String> {
    let mut ctx = FindWindowCtx {
        pid,
        best: HWND::default(),
        best_len: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(find_window_cb), LPARAM(&mut ctx as *mut _ as isize));
        if ctx.best.0.is_null() {
            return Err("该进程没有可见的顶层窗口".to_string());
        }
        let _ = ShowWindow(ctx.best, SW_RESTORE);
        let _ = SetForegroundWindow(ctx.best);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Open file location
// ---------------------------------------------------------------------------

/// Pure string check for whether `path` looks like an openable filesystem path.
/// Safe to call per frame: zero allocation and zero syscalls.
pub fn has_file_location(path: &str) -> bool {
    let trimmed = path.trim();
    !trimmed.is_empty()
        && !trimmed.contains('"')
        && (trimmed.contains('\\') || trimmed.contains('/'))
}

fn normalize_win_path(path: &str) -> Option<String> {
    let trimmed = path.trim();
    if !has_file_location(trimmed) {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        if bytes.len() >= 4 && bytes[..4].eq_ignore_ascii_case(br"UNC\") {
            let unc_rest = &rest[4..];
            if !unc_rest.is_empty() {
                return Some(format!(r"\\{unc_rest}"));
            }
        } else if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/')
        {
            return Some(rest.to_string());
        }
    }
    Some(trimmed.to_string())
}

/// Opens Windows Explorer with `path` selected. Uses `CreateProcessW` directly
/// to avoid loading Shell/Explorer COM DLLs into this process.
pub fn open_file_location(path: &str) -> Result<(), String> {
    let clean = normalize_win_path(path)
        .ok_or_else(|| "该进程没有可定位的文件路径".to_string())?;
    if !std::path::Path::new(&clean).exists() {
        return Err(format!("找不到文件：{clean}"));
    }
    let explorer = std::env::var("SystemRoot")
        .map(|root| format!(r"{root}\explorer.exe"))
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
        .unwrap_or_else(|| r"C:\Windows\explorer.exe".to_string());
    let app_wide = wide(&explorer);
    let mut cmd_wide = wide(&format!("\"{explorer}\" /select,\"{clean}\""));
    let si = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(app_wide.as_ptr()),
            Some(PWSTR(cmd_wide.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            None,
            &si,
            &mut pi,
        )
        .map_err(|e| format!("无法打开文件位置：{}", err_text(&e)))?;
        if !pi.hThread.0.is_null() {
            let _ = CloseHandle(pi.hThread);
        }
        if !pi.hProcess.0.is_null() {
            let _ = CloseHandle(pi.hProcess);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// New task
// ---------------------------------------------------------------------------

fn split_command(raw: &str) -> (String, String) {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (
                rest[..end].to_string(),
                rest[end + 1..].trim().to_string(),
            );
        }
    }
    match s.find(char::is_whitespace) {
        Some(i) => (s[..i].to_string(), s[i..].trim().to_string()),
        None => (s.to_string(), String::new()),
    }
}

/// Starts a program through the shell. `elevated` shows the UAC prompt.
pub fn run_task(raw: &str, elevated: bool) -> Result<(), String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("请输入要运行的程序".to_string());
    }
    let (program, args) = split_command(raw);
    let verb = wide(if elevated { "runas" } else { "open" });
    let file = wide(&program);
    let params = wide(&args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: 0x0000_0040 | 0x0000_0400, // SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if args.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(params.as_ptr())
        },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let res = unsafe { ShellExecuteExW(&mut info) }
        .map_err(|e| format!("无法启动任务：{}", err_text(&e)));
    if res.is_ok() && !info.hProcess.0.is_null() {
        unsafe {
            let _ = CloseHandle(info.hProcess);
        }
    }
    res
}

/// Opens an http(s) URL with the user's default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("无法打开链接：地址为空".to_string());
    }
    let verb = wide("open");
    let file = wide(url);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: 0x0000_0400, // SEE_MASK_FLAG_NO_UI
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
        .map_err(|e| format!("无法打开链接：{}", err_text(&e)))?;
    if !info.hProcess.0.is_null() {
        unsafe {
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Power actions
// ---------------------------------------------------------------------------

fn enable_privilege(name: &str) -> Result<(), String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| format!("打开令牌失败：{}", err_text(&e)))?;

        let name_w = wide(name);
        let mut luid = LUID::default();
        let res = (|| -> Result<(), String> {
            LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(name_w.as_ptr()), &mut luid)
                .map_err(|e| format!("查询特权失败：{}", err_text(&e)))?;
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None)
                .map_err(|e| format!("调整特权失败：{}", err_text(&e)))?;
            if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
                return Err("当前权限不足，无法调整关机特权".to_string());
            }
            Ok(())
        })();
        let _ = CloseHandle(token);
        res
    }
}

/// Shuts down the machine. Requires the interactive user to have the
/// SeShutdownPrivilege (standard for local sessions).
pub fn shutdown() -> Result<(), String> {
    enable_privilege("SeShutdownPrivilege")?;
    let flags = EWX_POWEROFF | EWX_SHUTDOWN | EWX_FORCEIFHUNG;
    let reason = SHUTDOWN_REASON(
        SHTDN_REASON_MAJOR_APPLICATION.0 | SHTDN_REASON_FLAG_PLANNED.0,
    );
    unsafe { ExitWindowsEx(flags, reason) }
        .map_err(|e| format!("关机失败：{}", err_text(&e)))
}

/// Logs off the current user.
pub fn logoff() -> Result<(), String> {
    // EWX_LOGOFF is 0, so keep the flags typed via a helper expression.
    let flags: EXIT_WINDOWS_FLAGS = EWX_LOGOFF | EWX_FORCEIFHUNG;
    let reason: SHUTDOWN_REASON = SHTDN_REASON_FLAG_PLANNED;
    unsafe { ExitWindowsEx(flags, reason) }
        .map_err(|e| format!("注销失败：{}", err_text(&e)))
}

// Keep imports that are only used on some Windows SDK versions alive.
#[allow(dead_code)]
fn _unused(_: *mut c_void) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_targets_deduplicates_flat() {
        assert_eq!(
            collect_group_targets_from_map(&[10, 20, 10, 30, 20], None),
            vec![10, 20, 30]
        );
    }

    #[test]
    fn collect_targets_tree_orders_children_before_parents() {
        let mut children = HashMap::new();
        children.insert(1, vec![2, 3]);
        children.insert(2, vec![4]);
        children.insert(3, vec![4]);
        assert_eq!(
            collect_group_targets_from_map(&[1, 2, 1], Some(&children)),
            vec![4, 2, 3, 1]
        );
        assert_eq!(
            collect_group_targets_from_map(&[4, 1], Some(&children)),
            vec![4, 2, 3, 1]
        );
    }

    #[test]
    fn collect_targets_tree_handles_cycles() {
        let mut children = HashMap::new();
        children.insert(1, vec![2]);
        children.insert(2, vec![1]);
        assert_eq!(
            collect_group_targets_from_map(&[1], Some(&children)),
            vec![2, 1]
        );
    }

    #[test]
    fn has_file_location_filters_non_paths() {
        assert!(!has_file_location(""));
        assert!(!has_file_location("   "));
        assert!(!has_file_location("System"));
        assert!(!has_file_location("svchost.exe"));
        assert!(!has_file_location(r#"C:\bad"path\app.exe"#));
        assert!(has_file_location(r"C:\Windows\System32\svchost.exe"));
        assert!(has_file_location(r"\\server\share\app.exe"));
        assert!(has_file_location(r"\\?\C:\Windows\notepad.exe"));
        assert!(has_file_location("C:/Windows/notepad.exe"));
    }

    #[test]
    fn normalize_win_path_strips_extended_prefixes() {
        assert_eq!(normalize_win_path("System"), None);
        assert_eq!(
            normalize_win_path(r"  C:\Windows\notepad.exe  "),
            Some(r"C:\Windows\notepad.exe".to_string())
        );
        assert_eq!(
            normalize_win_path(r"\\?\C:\Windows\notepad.exe"),
            Some(r"C:\Windows\notepad.exe".to_string())
        );
        assert_eq!(
            normalize_win_path(r"\\?\UNC\server\share\app.exe"),
            Some(r"\\server\share\app.exe".to_string())
        );
        assert_eq!(
            normalize_win_path(r"\\?\unc\server\share\app.exe"),
            Some(r"\\server\share\app.exe".to_string())
        );
        assert_eq!(
            normalize_win_path(r"\\server\share\app.exe"),
            Some(r"\\server\share\app.exe".to_string())
        );
    }
}
