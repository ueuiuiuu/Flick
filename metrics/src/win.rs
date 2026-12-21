//! Windows sampler. Uses ToolHelp + documented Win32 process APIs.
//!
//! The sampler runs on one background thread at ~1 Hz. It is the only place
//! that talks to Win32; the UI only ever reads the resulting `Snapshot`.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Arc;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS, FILETIME, HANDLE,
};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenElevation, TokenUser, SID_NAME_USE,
    TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RegCloseKey,
    RegEnumValueW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, OpenSCManagerW, OpenServiceW,
    QUERY_SERVICE_CONFIGW, QueryServiceConfigW, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_QUERY_CONFIG, SERVICE_RUNNING, SERVICE_STATE_ALL,
    SERVICE_WIN32, EnumServicesStatusExW,
};
use windows::Win32::System::SystemInformation::{
    MEMORYSTATUSEX, GlobalMemoryStatusEx, GetTickCount64,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessHandleCount, GetProcessTimes, GetSystemTimes, OpenProcess,
    OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};

use crate::perf::PerfCounters;
use crate::{
    ProcessInfo, ProcessStatus, ServiceInfo, Snapshot, StartupEntry,
};

#[derive(Clone, Copy, Default)]
struct CpuTicks {
    kernel: u64,
    user: u64,
}

#[derive(Clone, Copy, Default)]
struct SysTicks {
    idle: u64,
    kernel: u64,
    user: u64,
}

type ProcKey = (u32, u64);

pub struct Sampler {
    prev: HashMap<ProcKey, CpuTicks>,
    prev_sys: Option<SysTicks>,
    users: HashMap<ProcKey, String>,
    services: Arc<Vec<ServiceInfo>>,
    startup: Arc<Vec<StartupEntry>>,
    ticks: u32,
    logical_cores: u32,
    cpu_base_mhz: u32,
    user_name: String,
    elevated: bool,
    perf: PerfCounters,
}

impl Sampler {
    pub fn new() -> Self {
        Sampler {
            prev: HashMap::new(),
            prev_sys: None,
            users: HashMap::new(),
            services: Arc::new(Vec::new()),
            startup: Arc::new(Vec::new()),
            ticks: 0,
            logical_cores: std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(1),
            cpu_base_mhz: read_cpu_base_mhz(),
            user_name: std::env::var("USERNAME").unwrap_or_else(|_| "用户".to_string()),
            elevated: is_elevated(),
            perf: PerfCounters::new(),
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        // ---- CPU: system-wide deltas of kernel+user vs idle -------------------
        let mut sys = SysTicks::default();
        let mut si = FILETIME::default();
        let mut sk = FILETIME::default();
        let mut su = FILETIME::default();
        let (mut cpu_percent, mut total_delta) = (0.0f32, 0u64);
        if unsafe { GetSystemTimes(Some(&mut si), Some(&mut sk), Some(&mut su)) }.is_ok() {
            let cur = SysTicks {
                idle: ft_to_u64(si),
                kernel: ft_to_u64(sk),
                user: ft_to_u64(su),
            };
            if let Some(prev) = self.prev_sys {
                let d_idle = cur.idle.saturating_sub(prev.idle);
                let d_kernel = cur.kernel.saturating_sub(prev.kernel);
                let d_user = cur.user.saturating_sub(prev.user);
                let total = d_kernel.saturating_add(d_user);
                total_delta = total;
                if total > 0 {
                    let busy = total.saturating_sub(d_idle);
                    cpu_percent = (busy as f64 / total as f64 * 100.0) as f32;
                }
            }
            self.prev_sys = Some(cur);
            sys = cur;
        }
        let _ = sys;

        // ---- Memory -----------------------------------------------------------
        let mut ms = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let mut memory_total = 0u64;
        let mut memory_available = 0u64;
        let mut commit_limit = 0u64;
        let mut commit_used = 0u64;
        if unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok() {
            memory_total = ms.ullTotalPhys;
            memory_available = ms.ullAvailPhys;
            commit_limit = ms.ullTotalPageFile;
            commit_used = ms.ullTotalPageFile.saturating_sub(ms.ullAvailPageFile);
        }

        // ---- Processes --------------------------------------------------------
        let mut processes: Vec<ProcessInfo> = Vec::with_capacity(256);
        let mut next_prev: HashMap<ProcKey, CpuTicks> = HashMap::with_capacity(256);
        let mut thread_count = 0u32;
        let mut handle_count = 0u32;

        unsafe {
            if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
                let mut entry = PROCESSENTRY32W {
                    dwSize: size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                if Process32FirstW(snap, &mut entry).is_ok() {
                    loop {
                        let pid = entry.th32ProcessID;
                        let name = wide_buf_to_string(&entry.szExeFile);
                        let mut info = ProcessInfo {
                            pid,
                            parent_pid: entry.th32ParentProcessID,
                            name,
                            threads: entry.cntThreads,
                            status: ProcessStatus::Running,
                            ..Default::default()
                        };

                        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                            let key = self.sample_process(
                                h,
                                &mut info,
                                total_delta,
                                &mut next_prev,
                            );
                            let _ = key;
                            let _ = CloseHandle(h);
                        } else {
                            // Protected/system processes we cannot open. Keep the
                            // Toolhelp name and thread count.
                            info.status = ProcessStatus::Protected;
                        }

                        thread_count = thread_count.saturating_add(entry.cntThreads);
                        handle_count = handle_count.saturating_add(info.handles);
                        processes.push(info);

                        if Process32NextW(snap, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(snap);
            }
        }

        self.prev = next_prev;
        // Drop cached user names for processes that no longer exist.
        if self.users.len() > 512 {
            self.users.retain(|k, _| self.prev.contains_key(k));
        }

        // ---- Static-ish lists: refresh every 5 samples ------------------------
        if self.ticks % 5 == 0 || (self.services.is_empty() && self.ticks == 0) {
            self.services = Arc::new(enumerate_services());
            self.startup = Arc::new(read_startup_entries());
        }

        self.ticks = self.ticks.wrapping_add(1);
        let perf = self.perf.sample();

        Snapshot {
            cpu_percent,
            logical_cores: self.logical_cores,
            cpu_base_mhz: self.cpu_base_mhz,
            memory_total,
            memory_available,
            memory_used: memory_total.saturating_sub(memory_available),
            commit_limit,
            commit_used,
            uptime_secs: unsafe { GetTickCount64() } / 1000,
            user_name: self.user_name.clone(),
            elevated: self.elevated,
            process_count: processes.len() as u32,
            thread_count,
            handle_count,
            processes,
            services: Arc::clone(&self.services),
            startup: Arc::clone(&self.startup),
            disk_active_percent: perf.disk_active_percent,
            disk_read_bps: perf.disk_read_bps,
            disk_write_bps: perf.disk_write_bps,
            disk_total_bytes: perf.disk_total_bytes,
            disk_free_bytes: perf.disk_free_bytes,
            gpu_available: perf.gpu_available,
            gpu_name: self.perf.gpu_name().to_string(),
            gpu_util_percent: perf.gpu_util_percent,
            gpu_dedicated_used: perf.gpu_dedicated_used,
            gpu_dedicated_total: perf.gpu_dedicated_total,
            gpu_shared_used: perf.gpu_shared_used,
            net_available: perf.net_available,
            net_wireless: self.perf.net_info().1,
            net_name: self.perf.net_info().0.to_string(),
            net_recv_bps: perf.net_recv_bps,
            net_send_bps: perf.net_send_bps,
            net_link_bps: perf.net_link_bps,
            net_util_percent: perf.net_util_percent,
        }
    }

    /// Fill `info` from an opened process handle and update the CPU deltas.
    fn sample_process(
        &mut self,
        h: HANDLE,
        info: &mut ProcessInfo,
        total_delta: u64,
        next_prev: &mut HashMap<ProcKey, CpuTicks>,
    ) -> ProcKey {
        unsafe {
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user_time = FILETIME::default();
            let mut key: ProcKey = (info.pid, 0);

            if GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user_time).is_ok() {
                let create = ft_to_u64(creation);
                let k = ft_to_u64(kernel);
                let u = ft_to_u64(user_time);
                key = (info.pid, create);
                info.create_time = create;
                info.cpu_time_secs = (k + u) as f64 / 10_000_000.0;

                let ticks = CpuTicks { kernel: k, user: u };
                if let Some(old) = self.prev.get(&key) {
                    if total_delta > 0 {
                        let d_proc = k.saturating_sub(old.kernel)
                            + u.saturating_sub(old.user);
                        info.cpu_percent =
                            (d_proc as f64 / total_delta as f64 * 100.0) as f32;
                    }
                }
                next_prev.insert(key, ticks);
            }

            // Private working set in bytes: this is what Task Manager's memory
            // column shows. Unlike the total working set it excludes shared pages,
            // so summing a group of processes does not count shared DLLs once per
            // process. Fall back to the total working set on older systems.
            let mut pmc = PROCESS_MEMORY_COUNTERS_EX2 {
                cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
                ..Default::default()
            };
            if GetProcessMemoryInfo(
                h,
                &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX2 as *mut PROCESS_MEMORY_COUNTERS,
                pmc.cb,
            )
            .is_ok()
            {
                info.memory = if pmc.PrivateWorkingSetSize > 0 {
                    pmc.PrivateWorkingSetSize as u64
                } else {
                    pmc.WorkingSetSize as u64
                };
            }

            let mut handles = 0u32;
            if GetProcessHandleCount(h, &mut handles).is_ok() {
                info.handles = handles;
            }

            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(file) = path.rsplit('\\').next() {
                    if !file.is_empty() {
                        info.name = file.to_string();
                    }
                }
                info.path = path;
            } else {
                info.path = info.name.clone();
            }

            if let Some(user) = self.users.get(&key) {
                info.user = user.clone();
            } else if let Some(user) = process_user(h) {
                self.users.insert(key, user.clone());
                info.user = user;
            }
            key
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Helpers
// ============================================================================

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn user_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// Look up the account name that owns a process.
fn process_user(process: HANDLE) -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        if len == 0 {
            let _ = CloseHandle(token);
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut c_void),
            len,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let sid = (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid;
        let mut name_len = 256u32;
        let mut domain_len = 256u32;
        let mut name = vec![0u16; 256];
        let mut domain = vec![0u16; 256];
        let mut sid_type = SID_NAME_USE::default();
        LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut sid_type,
        )
        .ok()?;
        let n = (name_len as usize).min(name.len());
        Some(String::from_utf16_lossy(&name[..n]))
    }
}

fn read_cpu_base_mhz() -> u32 {
    unsafe {
        let subkey = user_wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return 0;
        }
        let value = user_wide("~MHz");
        let mut mhz = 0u32;
        let mut size = size_of::<u32>() as u32;
        let mut ty = REG_VALUE_TYPE::default();
        let err = RegQueryValueExW(
            hkey,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut mhz as *mut u32 as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if err == ERROR_SUCCESS { mhz } else { 0 }
    }
}

// ============================================================================
// Services
// ============================================================================

fn enumerate_services() -> Vec<ServiceInfo> {
    unsafe {
        let Ok(scm) = OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_ENUMERATE_SERVICE,
        ) else {
            return Vec::new();
        };

        let mut out = Vec::new();
        let mut resume = 0u32;
        let mut buf = vec![0u8; 256 * 1024];

        loop {
            let mut needed = 0u32;
            let mut returned = 0u32;
            let res = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(buf.as_mut_slice()),
                &mut needed,
                &mut returned,
                Some(&mut resume),
                PCWSTR::null(),
            );

            let count = returned as usize;
            let entries = buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
            for i in 0..count {
                let e = &*entries.add(i);
                let service_name = if e.lpServiceName.0.is_null() {
                    String::new()
                } else {
                    e.lpServiceName.to_string().unwrap_or_default()
                };
                let display = if e.lpDisplayName.0.is_null() {
                    service_name.clone()
                } else {
                    e.lpDisplayName.to_string().unwrap_or_default()
                };
                let st = e.ServiceStatusProcess;
                let pid = if st.dwProcessId != 0 {
                    Some(st.dwProcessId)
                } else {
                    None
                };
                let start_type = service_start_type(scm, &service_name);
                out.push(ServiceInfo {
                    name: display,
                    service_name,
                    pid,
                    running: st.dwCurrentState == SERVICE_RUNNING,
                    start_type,
                });
            }

            match res {
                Ok(()) => break,
                Err(err) if err.code() == ERROR_MORE_DATA.to_hresult() => {
                    if count == 0 || (needed as usize) > buf.len() {
                        if needed == 0 {
                            break;
                        }
                        buf.resize(needed as usize, 0);
                        resume = 0;
                    } else if count == 0 {
                        break;
                    }
                    continue;
                }
                Err(_) => break,
            }
        }

        let _ = CloseServiceHandle(scm);
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
}

unsafe fn service_start_type(scm: SC_HANDLE, service_name: &str) -> String {
    unsafe {
        if service_name.is_empty() {
            return "—".to_string();
        }
        let wide = user_wide(service_name);
        let Ok(svc) = OpenServiceW(scm, PCWSTR(wide.as_ptr()), SERVICE_QUERY_CONFIG) else {
            return "—".to_string();
        };
        let mut needed = 0u32;
        let _ = QueryServiceConfigW(svc, None, 0, &mut needed);
        let mut result = "—".to_string();
        if needed > 0 {
            let mut buf = vec![0u8; needed as usize];
            if QueryServiceConfigW(
                svc,
                Some(buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW),
                needed,
                &mut needed,
            )
            .is_ok()
            {
                let cfg = &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW);
                result = match cfg.dwStartType.0 {
                    0 => "引导",
                    1 => "系统",
                    2 => "自动",
                    3 => "手动",
                    4 => "已禁用",
                    _ => "—",
                }
                .to_string();
            }
        }
        let _ = CloseServiceHandle(svc);
        result
    }
}

// ============================================================================
// Startup entries (read-only for now)
// ============================================================================

fn read_startup_entries() -> Vec<StartupEntry> {
    let mut out = Vec::new();
    let keys: [(HKEY, &str, &str); 3] = [
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "注册表 · 当前用户",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "注册表 · 所有用户",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            "注册表 · 所有用户 (32 位)",
        ),
    ];
    for (root, path, location) in keys {
        unsafe { enumerate_run_key(root, path, location, &mut out) };
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        read_startup_dir(
            &std::path::Path::new(&appdata)
                .join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            "启动文件夹 · 当前用户",
            &mut out,
        );
    }
    if let Ok(programdata) = std::env::var("ProgramData") {
        read_startup_dir(
            &std::path::Path::new(&programdata)
                .join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            "启动文件夹 · 所有用户",
            &mut out,
        );
    }
    out
}

unsafe fn enumerate_run_key(
    root: HKEY,
    path: &str,
    location: &str,
    out: &mut Vec<StartupEntry>,
) {
    unsafe {
        let subkey = user_wide(path);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(subkey.as_ptr()), Some(0), KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return;
        }
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut name_len = name.len() as u32;
            let mut data = [0u8; 4096];
            let mut data_len = data.len() as u32;
            let mut ty = REG_VALUE_TYPE::default();
            let err = RegEnumValueW(
                hkey,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut ty.0),
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            );
            if err != ERROR_SUCCESS {
                break;
            }
            index += 1;

            // REG_SZ / REG_EXPAND_SZ hold UTF-16LE text. Skip other types.
            if data_len >= 2 {
                let units: Vec<u16> = data[..data_len as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let name_s = String::from_utf16_lossy(&name[..name_len as usize]);
                let command = String::from_utf16_lossy(&units)
                    .trim_end_matches('\0')
                    .to_string();
                if !name_s.is_empty() && !command.is_empty() {
                    out.push(StartupEntry {
                        name: name_s,
                        command,
                        location: location.to_string(),
                        enabled: true,
                    });
                }
            }
        }
        let _ = RegCloseKey(hkey);
    }
}

fn read_startup_dir(dir: &std::path::Path, location: &str, out: &mut Vec<StartupEntry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("desktop") {
            continue;
        }
        out.push(StartupEntry {
            name: name.to_string(),
            command: path.display().to_string(),
            location: location.to_string(),
            enabled: true,
        });
    }
}
