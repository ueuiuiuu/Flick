//! Optional hardware performance counters (disk + GPU) via PDH and DXGI.
//!
//! Everything here degrades gracefully: if a machine exposes no GPU
//! performance counters (common in VMs), the sampler reports
//! `gpu_available = false` and the UI shows a short note instead.

use std::collections::HashMap;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PERF_DETAIL_WIZARD, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhEnumObjectItemsW, PdhGetFormattedCounterValue, PdhOpenQueryW, PdhRemoveCounter,
};

#[derive(Default, Clone, Copy)]
pub struct PerfSample {
    pub disk_active_percent: f32,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_total_bytes: u64,
    pub disk_free_bytes: u64,
    pub gpu_available: bool,
    pub gpu_util_percent: f32,
    pub gpu_dedicated_used: u64,
    pub gpu_dedicated_total: u64,
    pub gpu_shared_used: u64,
    pub net_available: bool,
    pub net_recv_bps: f64,
    pub net_send_bps: f64,
    pub net_link_bps: f64,
    pub net_util_percent: f32,
}

struct EngineCounter {
    group: usize,
    counter: PDH_HCOUNTER,
}

struct NetAdapter {
    name: String,
    wireless: bool,
    recv: PDH_HCOUNTER,
    send: PDH_HCOUNTER,
    bandwidth: PDH_HCOUNTER,
}

pub struct PerfCounters {
    query: Option<PDH_HQUERY>,
    disk_idle: Option<PDH_HCOUNTER>,
    disk_read: Option<PDH_HCOUNTER>,
    disk_write: Option<PDH_HCOUNTER>,
    gpu_engines: Vec<EngineCounter>,
    gpu_engine_groups: usize,
    gpu_mem_dedicated: Vec<PDH_HCOUNTER>,
    gpu_mem_shared: Vec<PDH_HCOUNTER>,
    net: Vec<NetAdapter>,
    net_name: String,
    net_wireless: bool,
    gpu_name: String,
    gpu_total: u64,
    ticks: u32,
    disk_total: u64,
    disk_free: u64,
}

impl PerfCounters {
    pub fn new() -> Self {
        let mut counters = PerfCounters {
            query: None,
            disk_idle: None,
            disk_read: None,
            disk_write: None,
            gpu_engines: Vec::new(),
            gpu_engine_groups: 0,
            gpu_mem_dedicated: Vec::new(),
            gpu_mem_shared: Vec::new(),
            net: Vec::new(),
            net_name: String::new(),
            net_wireless: false,
            gpu_name: String::new(),
            gpu_total: 0,
            ticks: 0,
            disk_total: 0,
            disk_free: 0,
        };
        let (disk_total, disk_free) = fixed_drive_space();
        counters.disk_total = disk_total;
        counters.disk_free = disk_free;
        let (name, total) = dxgi_adapters();
        counters.gpu_name = name;
        counters.gpu_total = total;

        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } == 0 {
            counters.query = Some(query);
            counters.disk_idle = add_counter(query, "\\PhysicalDisk(_Total)\\% Idle Time");
            counters.disk_read =
                add_counter(query, "\\PhysicalDisk(_Total)\\Disk Read Bytes/sec");
            counters.disk_write =
                add_counter(query, "\\PhysicalDisk(_Total)\\Disk Write Bytes/sec");
            counters.add_gpu_engine();
            counters.add_gpu_memory();
            counters.add_network();
            // Establish a rate-counter baseline before the first sample.
            unsafe {
                PdhCollectQueryData(query);
            }
        }
        counters
    }

    pub fn gpu_name(&self) -> &str {
        &self.gpu_name
    }

    /// Display name of the primary network adapter and whether it is wireless.
    pub fn net_info(&self) -> (&str, bool) {
        (&self.net_name, self.net_wireless)
    }

    fn add_network(&mut self) {
        let Some(query) = self.query else { return };
        for adapter in self.net.drain(..) {
            unsafe {
                let _ = PdhRemoveCounter(adapter.recv);
                let _ = PdhRemoveCounter(adapter.send);
                let _ = PdhRemoveCounter(adapter.bandwidth);
            }
        }
        for instance in enum_instances("Network Interface") {
            let lower = instance.to_lowercase();
            if [
                "isatap",
                "teredo",
                "pseudo",
                "loopback",
                "wan miniport",
                "npcap",
                "wi-fi direct",
                "wifi direct",
            ]
            .iter()
            .any(|skip| lower.contains(skip))
            {
                continue;
            }
            let recv = add_counter(
                query,
                &format!("\\Network Interface({instance})\\Bytes Received/sec"),
            );
            let send = add_counter(
                query,
                &format!("\\Network Interface({instance})\\Bytes Sent/sec"),
            );
            let bandwidth = add_counter(
                query,
                &format!("\\Network Interface({instance})\\Current Bandwidth"),
            );
            let (Some(recv), Some(send), Some(bandwidth)) = (recv, send, bandwidth) else {
                continue;
            };
            let wireless = ["wi-fi", "wifi", "wireless", "wlan", "802.11", "无线"]
                .iter()
                .any(|key| lower.contains(key));
            self.net.push(NetAdapter {
                name: instance,
                wireless,
                recv,
                send,
                bandwidth,
            });
        }
    }

    fn add_gpu_engine(&mut self) {
        let Some(query) = self.query else { return };
        self.gpu_engines.clear();
        self.gpu_engine_groups = 0;
        let mut groups: HashMap<String, usize> = HashMap::new();
        for instance in enum_instances("GPU Engine") {
            let path = format!("\\GPU Engine({instance})\\Utilization Percentage");
            let Some(counter) = add_counter(query, &path) else {
                continue;
            };
            let key = engine_group_key(&instance).to_string();
            let next = groups.len();
            let group = *groups.entry(key).or_insert(next);
            self.gpu_engines.push(EngineCounter { group, counter });
        }
        self.gpu_engine_groups = groups.len();
    }

    fn add_gpu_memory(&mut self) {
        let Some(query) = self.query else { return };
        for counter in self.gpu_mem_dedicated.drain(..) {
            unsafe {
                let _ = PdhRemoveCounter(counter);
            }
        }
        for counter in self.gpu_mem_shared.drain(..) {
            unsafe {
                let _ = PdhRemoveCounter(counter);
            }
        }
        for instance in enum_instances("GPU Adapter Memory") {
            if let Some(counter) = add_counter(
                query,
                &format!("\\GPU Adapter Memory({instance})\\Dedicated Usage"),
            ) {
                self.gpu_mem_dedicated.push(counter);
            }
            if let Some(counter) = add_counter(
                query,
                &format!("\\GPU Adapter Memory({instance})\\Shared Usage"),
            ) {
                self.gpu_mem_shared.push(counter);
            }
        }
    }

    pub fn sample(&mut self) -> PerfSample {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 60 == 0 {
            let (total, free) = fixed_drive_space();
            self.disk_total = total;
            self.disk_free = free;
        }
        if self.ticks % 10 == 0 {
            // Refresh GPU engine instances: they appear and disappear with the
            // processes using the GPU. Removing first keeps old PIDs from
            // lingering in the totals.
            if let Some(query) = self.query {
                for engine in self.gpu_engines.drain(..) {
                    unsafe {
                        let _ = PdhRemoveCounter(engine.counter);
                    }
                }
                let _ = query;
            }
            self.add_gpu_engine();
            if self.ticks % 30 == 0 {
                self.add_gpu_memory();
                self.add_network();
            }
        }

        let mut out = PerfSample {
            disk_total_bytes: self.disk_total,
            disk_free_bytes: self.disk_free,
            gpu_dedicated_total: self.gpu_total,
            ..Default::default()
        };
        let Some(query) = self.query else { return out };
        if unsafe { PdhCollectQueryData(query) } != 0 {
            return out;
        }

        if let Some(value) = self.disk_idle.and_then(counter_value) {
            out.disk_active_percent = (100.0 - value).clamp(0.0, 100.0) as f32;
        }
        if let Some(value) = self.disk_read.and_then(counter_value) {
            out.disk_read_bps = value.max(0.0);
        }
        if let Some(value) = self.disk_write.and_then(counter_value) {
            out.disk_write_bps = value.max(0.0);
        }

        if self.gpu_engine_groups > 0 {
            let mut sums = vec![0.0f32; self.gpu_engine_groups];
            let mut any = false;
            for engine in &self.gpu_engines {
                if let Some(value) = counter_value(engine.counter) {
                    any = true;
                    if let Some(sum) = sums.get_mut(engine.group) {
                        *sum += value.max(0.0) as f32;
                    }
                }
            }
            // Per-engine totals: processes sharing one engine add up, while
            // different engines run in parallel, so the busiest engine is the
            // adapter's utilization (same idea as Task Manager).
            let busiest = sums.iter().copied().fold(0.0f32, f32::max).clamp(0.0, 100.0);
            out.gpu_util_percent = busiest;
            out.gpu_available = any;
        }
        for counter in &self.gpu_mem_dedicated {
            if let Some(value) = counter_value(*counter) {
                out.gpu_dedicated_used = out.gpu_dedicated_used.saturating_add(value.max(0.0) as u64);
            }
        }
        for counter in &self.gpu_mem_shared {
            if let Some(value) = counter_value(*counter) {
                out.gpu_shared_used = out.gpu_shared_used.saturating_add(value.max(0.0) as u64);
            }
        }
        if !self.gpu_mem_dedicated.is_empty() || !self.gpu_mem_shared.is_empty() {
            out.gpu_available = true;
        }

        // Network: pick one primary adapter — a wireless adapter if there is
        // one, otherwise the fastest link. That keeps the Wi-Fi page showing a
        // single coherent link rather than mixing adapters together.
        let mut best: Option<(usize, bool, f64)> = None;
        for (index, adapter) in self.net.iter().enumerate() {
            let bandwidth = counter_value(adapter.bandwidth).unwrap_or(0.0);
            if bandwidth <= 0.0 {
                continue;
            }
            let wireless = adapter.wireless;
            let better = match best {
                None => true,
                Some((_, best_wireless, best_bandwidth)) => {
                    (wireless && !best_wireless)
                        || (wireless == best_wireless && bandwidth > best_bandwidth)
                }
            };
            if better {
                best = Some((index, wireless, bandwidth));
            }
        }
        if let Some((index, wireless, bandwidth)) = best {
            let adapter = &self.net[index];
            let recv = counter_value(adapter.recv).unwrap_or(0.0).max(0.0);
            let send = counter_value(adapter.send).unwrap_or(0.0).max(0.0);
            out.net_available = true;
            out.net_recv_bps = recv;
            out.net_send_bps = send;
            out.net_link_bps = bandwidth;
            out.net_util_percent =
                ((recv + send) * 8.0 / bandwidth * 100.0).clamp(0.0, 100.0) as f32;
            if self.net_name != adapter.name {
                self.net_name = adapter.name.clone();
            }
            self.net_wireless = wireless;
        }
        out
    }
}

impl Drop for PerfCounters {
    fn drop(&mut self) {
        if let Some(query) = self.query.take() {
            unsafe {
                let _ = PdhCloseQuery(query);
            }
        }
    }
}

/// The engine part of an instance name, without the per-process prefix and
/// the `_engtype_...` suffix: processes sharing an engine get one group.
fn engine_group_key(instance: &str) -> &str {
    let rest = match instance.strip_prefix("pid_") {
        Some(rest) => match rest.find('_') {
            Some(pos) => &rest[pos + 1..],
            None => rest,
        },
        None => instance,
    };
    match rest.find("_engtype_") {
        Some(pos) => &rest[..pos],
        None => rest,
    }
}

fn counter_value(counter: PDH_HCOUNTER) -> Option<f64> {
    let mut value = PDH_FMT_COUNTERVALUE::default();
    let status =
        unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value) };
    if status != 0 {
        return None;
    }
    Some(unsafe { value.Anonymous.doubleValue })
}

fn add_counter(query: PDH_HQUERY, path: &str) -> Option<PDH_HCOUNTER> {
    let wide = wide(path);
    let mut counter = PDH_HCOUNTER::default();
    let status = unsafe {
        PdhAddEnglishCounterW(query, PCWSTR(wide.as_ptr()), 0, &mut counter)
    };
    if status == 0 {
        Some(counter)
    } else {
        None
    }
}

/// Instance names of a PDH object, expanded with `PdhEnumObjectItemsW`.
fn enum_instances(object: &str) -> Vec<String> {
    let object_wide = wide(object);
    let (mut counter_len, mut instance_len) = (0u32, 0u32);
    let status = unsafe {
        PdhEnumObjectItemsW(
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR(object_wide.as_ptr()),
            None,
            &mut counter_len,
            None,
            &mut instance_len,
            PERF_DETAIL_WIZARD,
            0,
        )
    };
    if (status != PDH_MORE_DATA && status != 0) || instance_len == 0 {
        return Vec::new();
    }
    let mut counters = vec![0u16; counter_len as usize + 1];
    let mut instances = vec![0u16; instance_len as usize + 1];
    let (mut got_counters, mut got_instances) =
        (counters.len() as u32, instances.len() as u32);
    let status = unsafe {
        PdhEnumObjectItemsW(
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR(object_wide.as_ptr()),
            Some(windows::core::PWSTR(counters.as_mut_ptr())),
            &mut got_counters,
            Some(windows::core::PWSTR(instances.as_mut_ptr())),
            &mut got_instances,
            PERF_DETAIL_WIZARD,
            0,
        )
    };
    if status != 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let end = (got_instances as usize).min(instances.len());
    let mut i = 0;
    while i < end && instances[i] != 0 {
        let mut j = i;
        while j < end && instances[j] != 0 {
            j += 1;
        }
        if j > i {
            out.push(String::from_utf16_lossy(&instances[i..j]));
        }
        i = j + 1;
    }
    out
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Capacity and free bytes of all fixed drives.
fn fixed_drive_space() -> (u64, u64) {
    let (mut total, mut free) = (0u64, 0u64);
    for letter in b'A'..=b'Z' {
        let root: Vec<u16> = format!("{}:\\", letter as char)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            // DRIVE_FIXED == 3
            if GetDriveTypeW(PCWSTR(root.as_ptr())) != 3 {
                continue;
            }
            let (mut available, mut drive_total, mut drive_free) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(
                PCWSTR(root.as_ptr()),
                Some(&mut available),
                Some(&mut drive_total),
                Some(&mut drive_free),
            )
            .is_ok()
            {
                total = total.saturating_add(drive_total);
                free = free.saturating_add(drive_free);
            }
        }
    }
    (total, free)
}

/// Adapter name(s) and dedicated video memory from DXGI (no software adapters).
fn dxgi_adapters() -> (String, u64) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return (String::new(), 0);
        };
        let mut names: Vec<String> = Vec::new();
        let mut total = 0u64;
        let mut index = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(index) {
            index += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc
                .Description
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]);
            if name.is_empty() {
                continue;
            }
            total = total.saturating_add(desc.DedicatedVideoMemory as u64);
            if !names.iter().any(|existing| existing == &name) {
                names.push(name);
            }
        }
        (names.join(" / "), total)
    }
}
