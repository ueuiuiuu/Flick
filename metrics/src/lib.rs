//! Low-allocation system sampling for the task manager.
//!
//! Windows is the real backend; other platforms get an empty stub so the
//! workspace still type-checks there.

use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ProcessStatus {
    #[default]
    Running,
    Suspended,
    Protected,
}

impl ProcessStatus {
    pub fn label(self) -> &'static str {
        match self {
            ProcessStatus::Running => "运行中",
            ProcessStatus::Suspended => "已挂起",
            ProcessStatus::Protected => "受保护",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    /// Full image path when the process can be opened; otherwise the short name.
    pub path: String,
    pub cpu_percent: f32,
    /// Kernel + user time in seconds since the process started.
    pub cpu_time_secs: f64,
    /// Private working set in bytes (Task Manager's 内存 column).
    pub memory: u64,
    pub threads: u32,
    pub handles: u32,
    pub user: String,
    pub status: ProcessStatus,
    /// Creation time as a Windows FILETIME value (100 ns ticks). Used as a
    /// process identity together with `pid` so PID reuse cannot mix samples.
    pub create_time: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ServiceInfo {
    pub name: String,
    pub service_name: String,
    pub pid: Option<u32>,
    pub running: bool,
    pub start_type: String,
}

#[derive(Clone, Debug, Default)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu_percent: f32,
    pub logical_cores: u32,
    pub cpu_base_mhz: u32,
    pub memory_total: u64,
    pub memory_available: u64,
    pub memory_used: u64,
    pub commit_limit: u64,
    pub commit_used: u64,
    pub uptime_secs: u64,
    pub user_name: String,
    pub elevated: bool,
    pub process_count: u32,
    pub thread_count: u32,
    pub handle_count: u32,
    pub processes: Vec<ProcessInfo>,
    pub services: Arc<Vec<ServiceInfo>>,
    pub startup: Arc<Vec<StartupEntry>>,

    /// All physical disks: 100 - idle time (0..100).
    pub disk_active_percent: f32,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    /// Capacity of fixed drives (summed).
    pub disk_total_bytes: u64,
    pub disk_free_bytes: u64,

    /// GPU usage via Windows performance counters; `gpu_available` is false
    /// when the system exposes no GPU counters.
    pub gpu_available: bool,
    pub gpu_name: String,
    pub gpu_util_percent: f32,
    pub gpu_dedicated_used: u64,
    pub gpu_dedicated_total: u64,
    pub gpu_shared_used: u64,

    /// Primary network adapter (Wi-Fi preferred, otherwise the fastest link).
    pub net_available: bool,
    pub net_wireless: bool,
    pub net_name: String,
    pub net_recv_bps: f64,
    pub net_send_bps: f64,
    pub net_link_bps: f64,
    pub net_util_percent: f32,
}

#[cfg(target_os = "windows")]
mod icons;
#[cfg(target_os = "windows")]
pub use icons::icon_rgba;

#[cfg(target_os = "windows")]
mod perf;
#[cfg(target_os = "windows")]
mod win;
#[cfg(target_os = "windows")]
pub use win::Sampler;

#[cfg(target_os = "windows")]
pub mod ops;

#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(not(target_os = "windows"))]
pub use stub::Sampler;
