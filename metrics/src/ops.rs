//! Process and power actions. Everything here is invoked from explicit user
//! actions in the UI (menu items / dialogs), never from the sampler.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE, HWND, LPARAM, LUID,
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
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_TERMINATE, TerminateProcess,
};
use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, SW_RESTORE,
    SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
};
use windows::core::{BOOL, PCWSTR};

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
