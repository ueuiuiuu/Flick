//! Task manager state, sampling bridge and CPUI interface.
//!
//! Threading model:
//! - UI thread owns `TaskManagerApp`; `App::ui` only reads the latest snapshot.
//! - One sampler thread samples at ~1 Hz into `Shared`, then calls `Waker::wake`.
//! - `App::update` (runs on wake) folds the new snapshot into derived state
//!   (charts, app history, user groups) before the window draws.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::i18n::{Language, tr, tr_fmt, tr_user_column};
use crate::shortcuts::{ActionId, ShortcutBindings, shortcut_allowed};
use cpui::{
    Align, App, AppControl, Appearance, Bitmap, Color, IconName, Key, Shortcut, Side, Sort,
    TableColumn, Ui, Waker, Window,
};
use tm_cpui::Page;
use tm_cpui::widgets::{gb, mb, stat_card, stat_pair};
use tm_metrics::{self as sys, ProcessInfo, Snapshot};

const CPU_CHART: u32 = 0x2f6fed;
const MEM_CHART: u32 = 0x7c5cff;
const DISK_CHART: u32 = 0x2eaa6b;
const GPU_CHART: u32 = 0xe0862f;
const NET_CHART: u32 = 0x0891b2;
const ICON_CACHE_LIMIT: usize = 512;
const HISTORY_ICON_KEEP: usize = 128;

const REPO_URL: &str = "https://github.com/ueuiuiuu/Flick";
const LICENSE_URL: &str = "https://github.com/ueuiuiuu/Flick/blob/main/LICENSE";
const WEBSITE_URL: &str = "https://ueuiuiuu.github.io/Flick/";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum IconStyle {
    #[default]
    Black,
    White,
}

impl IconStyle {
    fn key(self) -> &'static str {
        match self {
            IconStyle::Black => "black",
            IconStyle::White => "white",
        }
    }

    fn label(self) -> &'static str {
        match self {
            IconStyle::Black => "黑色",
            IconStyle::White => "白色",
        }
    }

    fn from_key(value: &str) -> Self {
        if value.eq_ignore_ascii_case("white") {
            IconStyle::White
        } else {
            IconStyle::Black
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    Appearance,
    Shortcuts,
    About,
}

impl SettingsTab {
    const ALL: [SettingsTab; 4] = [
        SettingsTab::General,
        SettingsTab::Appearance,
        SettingsTab::Shortcuts,
        SettingsTab::About,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "常规",
            SettingsTab::Appearance => "外观",
            SettingsTab::Shortcuts => "快捷键",
            SettingsTab::About => "关于",
        }
    }
}

#[derive(Clone, Copy)]
enum PerfCard {
    Cpu,
    Memory,
    Disk,
    Gpu,
    Net,
}

impl PerfCard {
    fn title(self, data: &Snapshot) -> &'static str {
        match self {
            PerfCard::Cpu => "CPU",
            PerfCard::Memory => "内存",
            PerfCard::Disk => "磁盘",
            PerfCard::Gpu => "GPU",
            PerfCard::Net => {
                if data.net_wireless {
                    "Wi-Fi"
                } else {
                    "网络"
                }
            }
        }
    }

    fn icon(self) -> IconName {
        match self {
            PerfCard::Cpu => IconName::Cpu,
            PerfCard::Memory => IconName::Database,
            PerfCard::Disk => IconName::HardDrive,
            PerfCard::Gpu => IconName::Monitor,
            PerfCard::Net => IconName::Wifi,
        }
    }

    fn color(self) -> u32 {
        match self {
            PerfCard::Cpu => CPU_CHART,
            PerfCard::Memory => MEM_CHART,
            PerfCard::Disk => DISK_CHART,
            PerfCard::Gpu => GPU_CHART,
            PerfCard::Net => NET_CHART,
        }
    }
}

// ---------------------------------------------------------------------------
// Sampling bridge
// ---------------------------------------------------------------------------

struct Shared {
    snapshot: Mutex<Snapshot>,
    generation: AtomicU64,
}

enum SamplerCommand {
    Refresh,
    SetInterval(u64),
    SetPaused(bool),
}

fn apply_command(
    command: SamplerCommand,
    interval_ms: &mut u64,
    paused: &mut bool,
    force: &mut bool,
) {
    match command {
        SamplerCommand::SetInterval(ms) => *interval_ms = ms.clamp(250, 60_000),
        SamplerCommand::SetPaused(value) => *paused = value,
        SamplerCommand::Refresh => *force = true,
    }
}

fn sampler_loop(
    shared: Arc<Shared>,
    rx: Receiver<SamplerCommand>,
    waker: Waker,
    initial_interval_ms: u64,
) {
    let mut sampler = sys::Sampler::new();
    let mut interval_ms = initial_interval_ms.clamp(250, 60_000);
    let mut paused = false;
    let mut force = false;
    loop {
        if !paused || force {
            force = false;
            let snapshot = sampler.sample();
            if let Ok(mut current) = shared.snapshot.lock() {
                *current = snapshot;
                shared.generation.fetch_add(1, AtomicOrdering::Release);
            }
            waker.wake();
        }

        if paused {
            match rx.recv() {
                Ok(command) => {
                    apply_command(command, &mut interval_ms, &mut paused, &mut force);
                    while let Ok(command) = rx.try_recv() {
                        apply_command(command, &mut interval_ms, &mut paused, &mut force);
                    }
                }
                Err(_) => break,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(interval_ms)) {
                Ok(command) => {
                    apply_command(command, &mut interval_ms, &mut paused, &mut force);
                    while let Ok(command) = rx.try_recv() {
                        apply_command(command, &mut interval_ms, &mut paused, &mut force);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Derived state
// ---------------------------------------------------------------------------

struct AppHistory {
    name: String,
    icon_key: String,
    cpu_secs: f64,
    mem_sum: f64,
    samples: u32,
    peak: u64,
    procs: u32,
}

struct UserRow {
    name: String,
    cpu: f32,
    memory: u64,
    count: u32,
}

#[derive(Clone)]
enum ConfirmAction {
    Kill { pid: u32, tree: bool },
    KillGroup { key: String, tree: bool },
    Quit,
    Shutdown,
    Logoff,
}

/// Identity of the selected row, independent of its current sorted position.
#[derive(Clone, PartialEq, Eq)]
enum RowIdentity {
    Proc { pid: u32, create_time: u64 },
    Group(String),
}

/// One aggregated group of processes that share an image name.
struct GroupView {
    /// Lowercased image name, used as the grouping key and expansion key.
    key: String,
    name: String,
    count: usize,
    cpu: f32,
    memory: u64,
    threads: u32,
    user: String,
    status: sys::ProcessStatus,
    first_pid: u32,
    /// Process index (into the snapshot) used for the group's icon/description.
    first: usize,
    /// Process indexes in current sorted order.
    members: Vec<usize>,
    expanded: bool,
}

/// A flattened display row for the grouped processes view.
#[derive(Clone, Copy)]
enum ProcRow {
    Group { group: usize, collapsed: bool },
    Child { group: usize, proc_index: usize },
    Single { proc_index: usize },
}

/// Everything the table cells need for one display row.
struct RowDisplay<'a> {
    icon_bitmap: Option<&'a Bitmap>,
    icon_fallback: IconName,
    name: &'a str,
    count: Option<usize>,
    group_index: Option<usize>,
    expanded: bool,
    indent: bool,
    status: &'static str,
    pid: Option<u32>,
    cpu: f32,
    mem: u64,
    threads: u32,
    user: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableMode {
    ProcessesDetailed,
    ProcessesCompact,
    Details,
}

#[derive(Clone, Copy)]
enum SortKey {
    Name,
    Status,
    Pid,
    Cpu,
    Mem,
    Threads,
    User,
    Description,
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

pub struct TaskManagerApp {
    page: Page,
    sidebar_collapsed: bool,
    detailed: bool,
    always_on_top: bool,
    filter: String,
    task_input: String,
    task_elevated: bool,
    refresh_ms: u64,
    paused: bool,
    appearance: Appearance,
    appearance_applied: bool,
    language: Language,
    icon_style: IconStyle,
    icon_black: Option<Bitmap>,
    icon_white: Option<Bitmap>,
    settings_tab: SettingsTab,
    shortcuts: ShortcutBindings,
    recording_shortcut: Option<ActionId>,
    focus_search: bool,
    // 性能页显示哪些硬件资源（持久化到设置文件）
    show_cpu: bool,
    show_memory: bool,
    show_disk: bool,
    show_gpu: bool,
    show_net: bool,
    confirm_exit: bool,

    shared: Arc<Shared>,
    commands: Option<Sender<SamplerCommand>>,
    started: bool,
    last_gen: u64,

    proc_sort: Option<Sort>,
    proc_sort_seen: Option<Sort>,
    proc_groups: Vec<GroupView>,
    proc_rows: Vec<ProcRow>,
    expanded_groups: HashSet<String>,
    needs_proc_order: bool,
    detail_sort: Option<Sort>,
    detail_sort_seen: Option<Sort>,
    detail_order: Vec<usize>,
    needs_detail_order: bool,
    // Search applies to every list page; the matching index lists are rebuilt
    // only when the query or the data changes (no per-frame filtering).
    needs_aux_filter: bool,
    services_view: Vec<usize>,
    startup_view: Vec<usize>,
    users_view: Vec<usize>,
    history_view: Vec<usize>,
    sel_identity: Option<RowIdentity>,
    proc_selected_row: Option<usize>,
    detail_selected_row: Option<usize>,
    selected_pid: Option<u32>,
    icons: HashMap<String, Option<Bitmap>>,

    cpu_hist: [f32; 60],
    mem_hist: [f32; 60],
    disk_hist: [f32; 60],
    gpu_hist: [f32; 60],
    net_hist: [f32; 60],
    history: Vec<AppHistory>,
    prev_cpu_times: HashMap<(u32, u64), f64>,
    user_rows: Vec<UserRow>,

    pending_confirm: Option<ConfirmAction>,
    request_quit_confirm: bool,
    quit_confirmed: bool,
    notice: Option<(String, bool)>,
}

impl TaskManagerApp {
    pub fn new() -> Self {
        // Dev helper for screenshots/tests: start on another page with TM_PAGE=perf etc.
        let page = match std::env::var("TM_PAGE").as_deref() {
            Ok("perf") | Ok("performance") => Page::Performance,
            Ok("history") => Page::History,
            Ok("startup") => Page::Startup,
            Ok("users") => Page::Users,
            Ok("details") => Page::Details,
            Ok("services") => Page::Services,
            Ok("settings") => Page::Settings,
            _ => Page::Processes,
        };
        let settings_tab = match std::env::var("TM_SETTINGS_TAB").as_deref() {
            Ok("appearance") => SettingsTab::Appearance,
            Ok("shortcuts") => SettingsTab::Shortcuts,
            Ok("about") => SettingsTab::About,
            _ => SettingsTab::General,
        };
        let prefs = load_settings();
        crate::i18n::set_language(prefs.language);
        TaskManagerApp {
            page,
            sidebar_collapsed: false,
            detailed: true,
            always_on_top: false,
            filter: String::new(),
            task_input: String::new(),
            task_elevated: false,
            refresh_ms: prefs.refresh_ms,
            paused: false,
            appearance: prefs.appearance,
            appearance_applied: false,
            language: prefs.language,
            icon_style: prefs.icon_style,
            icon_black: None,
            icon_white: None,
            settings_tab,
            shortcuts: prefs.shortcuts,
            recording_shortcut: None,
            focus_search: false,
            show_cpu: prefs.show_cpu,
            show_memory: prefs.show_memory,
            show_disk: prefs.show_disk,
            show_gpu: prefs.show_gpu,
            show_net: prefs.show_net,
            confirm_exit: prefs.confirm_exit,
            shared: Arc::new(Shared {
                snapshot: Mutex::new(Snapshot::default()),
                generation: AtomicU64::new(0),
            }),
            commands: None,
            started: false,
            last_gen: 0,
            // Default sort: CPU descending. Column indexes match the tables
            // declared in `process_table` / `details_page`.
            proc_sort: Some(Sort::descending(3)),
            proc_sort_seen: None,
            proc_groups: Vec::new(),
            proc_rows: Vec::new(),
            expanded_groups: HashSet::new(),
            needs_proc_order: true,
            detail_sort: Some(Sort::descending(4)),
            detail_sort_seen: None,
            detail_order: Vec::new(),
            needs_detail_order: true,
            needs_aux_filter: true,
            services_view: Vec::new(),
            startup_view: Vec::new(),
            users_view: Vec::new(),
            history_view: Vec::new(),
            sel_identity: None,
            proc_selected_row: None,
            detail_selected_row: None,
            selected_pid: None,
            icons: HashMap::new(),
            cpu_hist: [0.0; 60],
            mem_hist: [0.0; 60],
            disk_hist: [0.0; 60],
            gpu_hist: [0.0; 60],
            net_hist: [0.0; 60],
            history: Vec::new(),
            prev_cpu_times: HashMap::new(),
            user_rows: Vec::new(),
            pending_confirm: None,
            request_quit_confirm: false,
            quit_confirmed: false,
            notice: None,
        }
    }

    fn ensure_started(&mut self, app: &mut AppControl<'_>) {
        if self.started {
            return;
        }
        self.started = true;
        let (tx, rx) = mpsc::channel();
        self.commands = Some(tx);
        let shared = Arc::clone(&self.shared);
        let waker = app.waker();
        let interval_ms = self.refresh_ms;
        let _ = std::thread::Builder::new()
            .name("tm-sampler".into())
            .stack_size(256 * 1024)
            .spawn(move || sampler_loop(shared, rx, waker, interval_ms));
    }

    fn request_refresh(&self) {
        if let Some(tx) = &self.commands {
            let _ = tx.send(SamplerCommand::Refresh);
        }
    }

    /// Decoded Flick app icon for the selected black/white style. `Bitmap` is
    /// reference counted, so cloning the handle is cheap and avoids holding a
    /// borrow of `self` while drawing.
    fn app_icon(&mut self) -> Option<Bitmap> {
        match self.icon_style {
            IconStyle::Black => {
                if self.icon_black.is_none() {
                    self.icon_black = icon_bitmap(IconStyle::Black);
                }
                self.icon_black.clone()
            }
            IconStyle::White => {
                if self.icon_white.is_none() {
                    self.icon_white = icon_bitmap(IconStyle::White);
                }
                self.icon_white.clone()
            }
        }
    }

    fn shortcut_text(&self, action: ActionId) -> String {
        self.shortcuts
            .get(action)
            .map(|shortcut| shortcut.to_string())
            .unwrap_or_else(|| tr("未设置").into_owned())
    }

    fn navigate_to(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.filter.clear();
        self.needs_proc_order = true;
        self.needs_detail_order = true;
        self.needs_aux_filter = true;
        self.recording_shortcut = None;
    }

    fn toggle_pause(&mut self, ui: &mut Ui<'_>) {
        self.paused = !self.paused;
        if let Some(tx) = &self.commands {
            let _ = tx.send(SamplerCommand::SetPaused(self.paused));
        }
        self.notice = Some((
            if self.paused {
                "已暂停自动采样".to_string()
            } else {
                "已继续自动采样".to_string()
            },
            true,
        ));
        ui.request_repaint();
    }

    fn perform_action(&mut self, action: ActionId, ui: &mut Ui<'_>) {
        match action {
            ActionId::PageProcesses => self.navigate_to(Page::Processes),
            ActionId::PagePerformance => self.navigate_to(Page::Performance),
            ActionId::PageHistory => self.navigate_to(Page::History),
            ActionId::PageStartup => self.navigate_to(Page::Startup),
            ActionId::PageUsers => self.navigate_to(Page::Users),
            ActionId::PageDetails => self.navigate_to(Page::Details),
            ActionId::PageServices => self.navigate_to(Page::Services),
            ActionId::PageSettings => self.navigate_to(Page::Settings),
            ActionId::FocusSearch => {
                if matches!(self.page, Page::Performance | Page::Settings) {
                    self.navigate_to(Page::Processes);
                }
                self.focus_search = true;
            }
            ActionId::Refresh => {
                self.request_refresh();
                self.notice = Some(("正在刷新…".to_string(), true));
            }
            ActionId::NewTask => {
                self.task_input.clear();
                self.task_elevated = false;
                ui.open_dialog("new-task");
            }
            ActionId::TogglePause => self.toggle_pause(ui),
            ActionId::ToggleAlwaysOnTop => {
                self.always_on_top = !self.always_on_top;
                ui.set_always_on_top(self.always_on_top);
                self.notice = Some((
                    if self.always_on_top {
                        "窗口已置顶".to_string()
                    } else {
                        "已取消窗口置顶".to_string()
                    },
                    true,
                ));
            }
            ActionId::ToggleDense => {
                let detailed = !self.detailed;
                self.set_view(detailed);
                self.notice = Some((
                    if detailed {
                        "已切换到详细列表".to_string()
                    } else {
                        "已切换到小图标视图".to_string()
                    },
                    true,
                ));
            }
            ActionId::ToggleSidebar => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
                ui.request_repaint();
            }
            ActionId::About => ui.open_dialog("about"),
            ActionId::Quit => {
                if self.confirm_exit {
                    self.pending_confirm = Some(ConfirmAction::Quit);
                    ui.open_dialog("confirm");
                } else {
                    ui.quit();
                }
            }
        }
        ui.request_repaint();
    }

    fn capture_shortcut(&mut self, ui: &mut Ui<'_>) {
        let Some(action) = self.recording_shortcut else {
            return;
        };
        let pressed = ui.input().shortcuts.clone();
        if pressed.is_empty() {
            return;
        }
        if pressed
            .iter()
            .any(|shortcut| *shortcut == Shortcut::new(Key::Escape))
        {
            self.recording_shortcut = None;
            self.notice = Some(("已取消快捷键录制".to_string(), true));
            ui.request_repaint();
            return;
        }
        if pressed.iter().any(|shortcut| {
            *shortcut == Shortcut::new(Key::Delete) || *shortcut == Shortcut::new(Key::Backspace)
        }) {
            self.shortcuts.set(action, None);
            self.recording_shortcut = None;
            save_settings(self.prefs());
            self.notice = Some((format!("已清除“{}”的快捷键", action.label()), true));
            ui.request_repaint();
            return;
        }

        let Some(shortcut) = pressed.first().copied() else {
            return;
        };
        if let Err(reason) = shortcut_allowed(shortcut) {
            self.notice = Some((reason.to_string(), false));
            ui.request_repaint();
            return;
        }
        if let Some(other) = self.shortcuts.conflict(action, shortcut) {
            self.notice = Some((
                format!("快捷键 {} 已被“{}”占用", shortcut, other.label()),
                false,
            ));
            ui.request_repaint();
            return;
        }
        self.shortcuts.set(action, Some(shortcut));
        self.recording_shortcut = None;
        save_settings(self.prefs());
        self.notice = Some((format!("已将“{}”设置为 {}", action.label(), shortcut), true));
        ui.request_repaint();
    }

    /// Folds a new snapshot into derived state that lives on the app side.
    fn on_snapshot(&mut self, first: bool) {
        let shared = Arc::clone(&self.shared);
        let Ok(data) = shared.snapshot.lock() else {
            return;
        };

        let cpu = data.cpu_percent.clamp(0.0, 100.0);
        let mem_pct = mem_percent(&data);
        let disk = data.disk_active_percent.clamp(0.0, 100.0);
        let gpu = if data.gpu_available {
            data.gpu_util_percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let net = if data.net_available {
            data.net_util_percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        if first {
            self.cpu_hist = [cpu; 60];
            self.mem_hist = [mem_pct; 60];
            self.disk_hist = [disk; 60];
            self.gpu_hist = [gpu; 60];
            self.net_hist = [net; 60];
        } else {
            self.cpu_hist.copy_within(1.., 0);
            self.cpu_hist[59] = cpu;
            self.mem_hist.copy_within(1.., 0);
            self.mem_hist[59] = mem_pct;
            self.disk_hist.copy_within(1.., 0);
            self.disk_hist[59] = disk;
            self.gpu_hist.copy_within(1.., 0);
            self.gpu_hist[59] = gpu;
            self.net_hist.copy_within(1.., 0);
            self.net_hist[59] = net;
        }

        // Application history since this run started.
        for h in &mut self.history {
            h.procs = 0;
        }
        for p in &data.processes {
            let key = (p.pid, p.create_time);
            let prev = self.prev_cpu_times.insert(key, p.cpu_time_secs);
            let index = match self.history.iter().position(|h| h.name == p.name) {
                Some(i) => {
                    let h = &mut self.history[i];
                    if (h.icon_key.is_empty() || h.icon_key == h.name) && !p.path.is_empty() {
                        h.icon_key = p.path.clone();
                    }
                    i
                }
                None => {
                    self.history.push(AppHistory {
                        name: p.name.clone(),
                        icon_key: icon_key(p).to_string(),
                        cpu_secs: 0.0,
                        mem_sum: 0.0,
                        samples: 0,
                        peak: 0,
                        procs: 0,
                    });
                    self.history.len() - 1
                }
            };
            let h = &mut self.history[index];
            h.procs += 1;
            h.mem_sum += p.memory as f64;
            h.samples += 1;
            h.peak = h.peak.max(p.memory);
            if let Some(prev) = prev {
                let delta = p.cpu_time_secs - prev;
                if delta > 0.0 {
                    h.cpu_secs += delta;
                }
            }
        }
        if self.prev_cpu_times.len() > 2048 {
            let present: std::collections::HashSet<(u32, u64)> = data
                .processes
                .iter()
                .map(|p| (p.pid, p.create_time))
                .collect();
            self.prev_cpu_times.retain(|k, _| present.contains(k));
        }
        self.history
            .sort_by(|a, b| b.cpu_secs.total_cmp(&a.cpu_secs));

        // Users grouped from their processes.
        self.user_rows.clear();
        for p in &data.processes {
            let name = if p.user.is_empty() {
                "—"
            } else {
                p.user.as_str()
            };
            match self.user_rows.iter_mut().find(|u| u.name == name) {
                Some(row) => {
                    row.cpu += p.cpu_percent;
                    row.memory = row.memory.saturating_add(p.memory);
                    row.count += 1;
                }
                None => self.user_rows.push(UserRow {
                    name: name.to_string(),
                    cpu: p.cpu_percent,
                    memory: p.memory,
                    count: 1,
                }),
            }
        }
        self.user_rows.sort_by(|a, b| b.memory.cmp(&a.memory));

        self.ensure_icons(&data);
        self.needs_proc_order = true;
        self.needs_detail_order = true;
        self.needs_aux_filter = true;
    }

    /// Filtered index lists for the list pages outside 进程/详细信息.
    /// Rebuilt when the query changes (or new data arrives).
    fn rebuild_aux_views(&mut self, data: &Snapshot) {
        let q = self.filter.trim();
        let empty = q.is_empty();

        self.services_view.clear();
        for (i, s) in data.services.iter().enumerate() {
            let status = if s.running {
                "正在运行"
            } else {
                "已停止"
            };
            if empty
                || contains_ci(&s.name, q)
                || contains_ci(&s.service_name, q)
                || contains_ci(&s.start_type, q)
                || contains_ci(status, q)
            {
                self.services_view.push(i);
            }
        }

        self.startup_view.clear();
        for (i, s) in data.startup.iter().enumerate() {
            if empty
                || contains_ci(&s.name, q)
                || contains_ci(&s.command, q)
                || contains_ci(&s.location, q)
            {
                self.startup_view.push(i);
            }
        }

        self.users_view.clear();
        for (i, u) in self.user_rows.iter().enumerate() {
            if empty || contains_ci(&u.name, q) {
                self.users_view.push(i);
            }
        }

        self.history_view.clear();
        for (i, h) in self.history.iter().enumerate() {
            if empty || contains_ci(&h.name, q) {
                self.history_view.push(i);
            }
        }
    }

    fn ensure_views(&mut self, data: &Snapshot) {
        let proc_dirty = self.needs_proc_order || self.proc_sort != self.proc_sort_seen;
        if proc_dirty {
            self.rebuild_proc_view(data);
            self.proc_sort_seen = self.proc_sort;
            self.needs_proc_order = false;
        }
        let detail_dirty = self.needs_detail_order || self.detail_sort != self.detail_sort_seen;
        if detail_dirty {
            self.rebuild_detail_view(data);
            self.detail_sort_seen = self.detail_sort;
            self.needs_detail_order = false;
        }
        if self.needs_aux_filter {
            self.rebuild_aux_views(data);
            self.needs_aux_filter = false;
        }
    }

    fn clear_selection(&mut self) {
        self.sel_identity = None;
        self.selected_pid = None;
        self.proc_selected_row = None;
        self.detail_selected_row = None;
    }

    /// Summary of the processes matching the current search, or `None` when
    /// no query is active (the callers then show system-wide values).
    fn filtered_summary(&self, data: &Snapshot) -> Option<ProcSummary> {
        let query = self.filter.trim();
        if query.is_empty() {
            return None;
        }
        let pid_query: Option<u32> = query.parse().ok();
        let mut summary = ProcSummary {
            count: 0,
            cpu: 0.0,
            memory: 0,
        };
        for p in &data.processes {
            let name_match = contains_ci(&p.name, query);
            let user_match = !p.user.is_empty() && contains_ci(&p.user, query);
            let pid_match = pid_query == Some(p.pid);
            if name_match || user_match || pid_match {
                summary.count += 1;
                summary.cpu += p.cpu_percent;
                summary.memory = summary.memory.saturating_add(p.memory);
            }
        }
        Some(summary)
    }

    fn has_kill_target(&self) -> bool {
        self.selected_pid.is_some() || matches!(self.sel_identity, Some(RowIdentity::Group(_)))
    }

    fn selected_file_path<'a>(&self, data: &'a Snapshot) -> Option<&'a str> {
        match self.sel_identity {
            Some(RowIdentity::Proc { pid, create_time }) => {
                if let Some(ri) = self.proc_selected_row {
                    if let Some(
                        ProcRow::Child { proc_index, .. } | ProcRow::Single { proc_index },
                    ) = self.proc_rows.get(ri)
                    {
                        if let Some(p) = data.processes.get(*proc_index) {
                            if p.pid == pid && p.create_time == create_time {
                                return sys::ops::has_file_location(&p.path)
                                    .then_some(p.path.as_str());
                            }
                        }
                    }
                }
                if let Some(ri) = self.detail_selected_row {
                    if let Some(&pi) = self.detail_order.get(ri) {
                        if let Some(p) = data.processes.get(pi) {
                            if p.pid == pid && p.create_time == create_time {
                                return sys::ops::has_file_location(&p.path)
                                    .then_some(p.path.as_str());
                            }
                        }
                    }
                }
                let proc_info = data
                    .processes
                    .iter()
                    .find(|p| p.pid == pid && p.create_time == create_time)
                    .or_else(|| data.processes.iter().find(|p| p.pid == pid))?;
                sys::ops::has_file_location(&proc_info.path).then_some(proc_info.path.as_str())
            }
            Some(RowIdentity::Group(ref key)) => {
                if let Some(ri) = self.proc_selected_row {
                    if let Some(ProcRow::Group { group, .. }) = self.proc_rows.get(ri) {
                        if let Some(g) = self.proc_groups.get(*group) {
                            if g.key == *key {
                                for &pi in &g.members {
                                    if let Some(p) = data.processes.get(pi) {
                                        if sys::ops::has_file_location(&p.path) {
                                            return Some(p.path.as_str());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                data.processes
                    .iter()
                    .find(|p| same_group_key(&p.name, key) && sys::ops::has_file_location(&p.path))
                    .map(|p| p.path.as_str())
            }
            None => None,
        }
    }

    fn kill_action(&self, tree: bool) -> Option<ConfirmAction> {
        if let Some(pid) = self.selected_pid {
            Some(ConfirmAction::Kill { pid, tree })
        } else if let Some(RowIdentity::Group(ref key)) = self.sel_identity {
            Some(ConfirmAction::KillGroup {
                key: key.clone(),
                tree,
            })
        } else {
            None
        }
    }

    fn ensure_icons(&mut self, data: &Snapshot) {
        for p in &data.processes {
            let key = icon_key(p);
            if !self.icons.contains_key(key) {
                let bitmap =
                    sys::icon_rgba(key).and_then(|(w, h, rgba)| Bitmap::from_rgba(w, h, rgba));
                self.icons.insert(key.to_string(), bitmap);
            }
        }
        if self.icons.len() > ICON_CACHE_LIMIT {
            let mut keep: HashSet<&str> = HashSet::with_capacity(
                data.processes.len() + self.history.len().min(HISTORY_ICON_KEEP),
            );
            for p in &data.processes {
                keep.insert(icon_key(p));
            }
            for h in self.history.iter().take(HISTORY_ICON_KEEP) {
                if !h.icon_key.is_empty() {
                    keep.insert(h.icon_key.as_str());
                }
            }
            self.icons.retain(|k, _| keep.contains(k.as_str()));
        }
    }

    /// Rebuilds the grouped rows for the 进程 page. If a row is selected, its
    /// whole group block (or single row) is put back at the same row index so
    /// CPUI's table does not auto-scroll to it on every refresh.
    fn rebuild_proc_view(&mut self, data: &Snapshot) {
        let mode = if self.detailed {
            TableMode::ProcessesDetailed
        } else {
            TableMode::ProcessesCompact
        };
        let query = self.filter.trim();
        let pid_query: Option<u32> = query.parse().ok();

        let mut groups: Vec<GroupView> = Vec::new();
        let mut group_index: HashMap<String, usize> = HashMap::new();
        for (pi, p) in data.processes.iter().enumerate() {
            if !query.is_empty() {
                let name_match = contains_ci(&p.name, query);
                let user_match = !p.user.is_empty() && contains_ci(&p.user, query);
                let pid_match = pid_query == Some(p.pid);
                if !(name_match || user_match || pid_match) {
                    continue;
                }
            }
            let key = p.name.to_lowercase();
            let gi = match group_index.get(&key) {
                Some(&gi) => gi,
                None => {
                    let gi = groups.len();
                    group_index.insert(key.clone(), gi);
                    groups.push(GroupView {
                        key,
                        name: p.name.clone(),
                        count: 0,
                        cpu: 0.0,
                        memory: 0,
                        threads: 0,
                        user: p.user.clone(),
                        status: p.status,
                        first_pid: p.pid,
                        first: pi,
                        members: Vec::new(),
                        expanded: false,
                    });
                    gi
                }
            };
            let g = &mut groups[gi];
            if g.count == 0 {
                g.user = p.user.clone();
            } else if g.user != p.user {
                g.user = "多用户".to_string();
            }
            g.count += 1;
            g.cpu += p.cpu_percent;
            g.memory = g.memory.saturating_add(p.memory);
            g.threads = g.threads.saturating_add(p.threads);
            g.members.push(pi);
        }
        for g in &mut groups {
            g.expanded = self.expanded_groups.contains(&g.key);
        }
        if let Some(sort) = self.proc_sort {
            let key = sort_key(mode, sort.column);
            groups.sort_by(|a, b| sort.order(cmp_group(key, a, b)));
            for g in &mut groups {
                g.members.sort_by(|&ia, &ib| {
                    sort.order(cmp_key(key, &data.processes[ia], &data.processes[ib]))
                });
            }
        }

        let mut rows: Vec<ProcRow> = Vec::with_capacity(groups.len());
        for (gi, g) in groups.iter().enumerate() {
            if g.count == 1 {
                rows.push(ProcRow::Single {
                    proc_index: g.members[0],
                });
            } else {
                rows.push(ProcRow::Group {
                    group: gi,
                    collapsed: !g.expanded,
                });
                if g.expanded {
                    for &pi in &g.members {
                        rows.push(ProcRow::Child {
                            group: gi,
                            proc_index: pi,
                        });
                    }
                }
            }
        }

        let mut pinned: Option<usize> = None;
        if let Some(identity) = self.sel_identity.clone() {
            let found = rows
                .iter()
                .position(|row| row_matches_identity(row, &identity, &groups, data));
            match found {
                Some(pos) => {
                    if let Some(old) = self.proc_selected_row {
                        match rows[pos] {
                            ProcRow::Group { group, .. } | ProcRow::Child { group, .. } => {
                                // Move the whole group block so parent and children stay
                                // together, but the selected row lands at its old index.
                                let mut start = pos;
                                while start > 0 && row_group(&rows[start - 1]) == Some(group) {
                                    start -= 1;
                                }
                                let mut end = pos + 1;
                                while end < rows.len() && row_group(&rows[end]) == Some(group) {
                                    end += 1;
                                }
                                let offset = pos - start;
                                let block: Vec<ProcRow> = rows.drain(start..end).collect();
                                let insert_at = old.saturating_sub(offset).min(rows.len());
                                rows.splice(insert_at..insert_at, block);
                                pinned = Some(insert_at + offset);
                            }
                            ProcRow::Single { .. } => {
                                let row = rows.remove(pos);
                                let insert_at = old.min(rows.len());
                                rows.insert(insert_at, row);
                                pinned = Some(insert_at);
                            }
                        }
                    } else {
                        pinned = Some(pos);
                    }
                }
                None => self.clear_selection(),
            }
        }

        self.proc_groups = groups;
        self.proc_rows = rows;
        self.proc_selected_row = pinned;
    }

    /// Rebuilds the flat sorted list for the 详细信息 page. A selected process
    /// is pinned at its previous row index for the same reason as above.
    fn rebuild_detail_view(&mut self, data: &Snapshot) {
        rebuild_order(
            data,
            &self.filter,
            TableMode::Details,
            self.detail_sort,
            &mut self.detail_order,
        );
        let mut pinned = None;
        if let Some(RowIdentity::Proc { pid, create_time }) = self.sel_identity.clone() {
            let found = self.detail_order.iter().position(|&pi| {
                let p = &data.processes[pi];
                p.pid == pid && p.create_time == create_time
            });
            match found {
                Some(pos) => {
                    let mut final_pos = pos;
                    if let Some(old) = self.detail_selected_row {
                        if old < self.detail_order.len() && old != pos {
                            let row = self.detail_order.remove(pos);
                            self.detail_order.insert(old, row);
                            final_pos = old;
                        }
                    }
                    pinned = Some(final_pos);
                }
                None => self.clear_selection(),
            }
        }
        self.detail_selected_row = pinned;
    }

    fn set_view(&mut self, detailed: bool) {
        if self.detailed == detailed {
            return;
        }
        self.detailed = detailed;
        // The CPU column differs between the two layouts (3 vs 2).
        self.proc_sort = Some(Sort::descending(if detailed { 3 } else { 2 }));
        self.needs_proc_order = true;
    }

    // -----------------------------------------------------------------------
    // UI
    // -----------------------------------------------------------------------

    fn ui_frame(&mut self, ui: &mut Ui<'_>) {
        if !self.appearance_applied {
            // Apply the persisted appearance before the first frame is painted.
            ui.set_appearance(self.appearance);
            ui.set_locale(self.language.locale());
            ui.set_title("Flick");
            self.appearance_applied = true;
        }
        let modal_open = ui.is_dialog_open("new-task")
            || ui.is_dialog_open("confirm")
            || ui.is_dialog_open("about");
        let capturing = self.recording_shortcut.is_some();
        if !modal_open && capturing {
            self.capture_shortcut(ui);
        } else if !modal_open {
            let pressed = ui.input().shortcuts.clone();
            if let Some(action) = ActionId::ALL.into_iter().find(|action| {
                self.shortcuts
                    .get(*action)
                    .is_some_and(|shortcut| pressed.contains(&shortcut))
            }) {
                self.perform_action(action, ui);
            }
        }
        // Esc clears the selection so live sorting can resume.
        if !modal_open && !capturing && self.sel_identity.is_some() && ui.key_pressed(Key::Escape) {
            self.clear_selection();
            self.needs_proc_order = true;
            self.needs_detail_order = true;
        }

        let shared = Arc::clone(&self.shared);
        let guard = shared
            .snapshot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let data: &Snapshot = &guard;

        self.ensure_views(data);

        // Explicit widths here: CPUI's fill only distributes space the parent
        // already has, so the shell columns are pinned to the window size.
        // The window has no system title bar (see main.rs); the single bar at
        // the top carries the title, page heading, search, actions and window
        // buttons, so there is no second bar under the title.
        let (win_w, win_h) = ui.window_size();
        let title_h = 46.0;
        let status_h = 30.0;
        let main_h = (win_h - title_h - status_h).max(0.0);
        let side_w = 196.0;
        ui.column().w(win_w).h(win_h).gap(0.0).children(|ui| {
            self.title_bar(ui, data);
            ui.row().w(win_w).h(main_h).gap(0.0).children(|ui| {
                let page_before = self.page;
                if !self.sidebar_collapsed {
                    tm_cpui::nav::sidebar(ui, &mut self.page, tr);
                }
                if self.page != page_before {
                    // A query typed on one page should not silently hide rows
                    // on the next one; start each page with a clean search box.
                    self.filter.clear();
                    self.needs_proc_order = true;
                    self.needs_detail_order = true;
                    self.needs_aux_filter = true;
                    ui.request_repaint();
                }
                let main_w = if self.sidebar_collapsed {
                    win_w
                } else {
                    (win_w - side_w).max(0.0)
                };
                ui.column().w(main_w).h(main_h).gap(0.0).children(|ui| {
                    // Search input (title bar) and the page switch above may have
                    // changed the query; fold those in before the page is built.
                    self.ensure_views(data);
                    let page = self.page;
                    ui.column()
                        .w_fill()
                        .h(main_h)
                        .gap(10.0)
                        .p(12.0)
                        .children(|ui| match page {
                            Page::Processes => self.processes_page(ui, data),
                            Page::Performance => self.performance_page(ui, data),
                            Page::History => self.history_page(ui, data),
                            Page::Startup => self.startup_page(ui, data),
                            Page::Users => self.users_page(ui, data),
                            Page::Details => self.details_page(ui, data),
                            Page::Services => self.services_page(ui, data),
                            Page::Settings => self.settings_page(ui),
                        });
                });
            });
            self.status_bar(ui, data);
        });

        self.dialogs(ui, data);

        if let Some((message, ok)) = self.notice.take() {
            if ok {
                ui.toast(tr_fmt(message)).success();
            } else {
                ui.toast(tr_fmt(message)).danger();
            }
        }
    }

    /// The single top bar: a draggable title bar that also holds the page
    /// heading, search box, page actions and the window buttons. The window
    /// itself has no system decorations (see `main.rs`).
    fn title_bar(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        let surface = ui.theme().surface;
        let app_icon = self.app_icon();
        let (win_w, _) = ui.window_size();
        ui.row()
            .w_fill()
            .h(46.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .bg(surface)
            .bordered()
            .drag_window()
            .children(|ui| {
                let toggle_icon = if self.sidebar_collapsed {
                    IconName::Sidebar
                } else {
                    IconName::SidebarCollapsed
                };
                let tip = if self.sidebar_collapsed {
                    tr("展开侧栏")
                } else {
                    tr("收起侧栏")
                };
                if ui
                    .button(tr("侧栏"))
                    .icon(toggle_icon)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(format_args!(
                        "{} ({})",
                        tip,
                        self.shortcut_text(ActionId::ToggleSidebar)
                    ))
                    .clicked()
                {
                    self.sidebar_collapsed = !self.sidebar_collapsed;
                }

                if let Some(icon) = app_icon.as_ref() {
                    ui.image(icon).size(18.0, 18.0);
                }
                ui.text("Flick").font_bold();
                ui.text("|").text_sm().muted();
                ui.text(tr(self.page.title())).font_bold();
                // At the minimum width the subtitle would crowd the actions.
                if win_w >= 1100.0 {
                    self.page_subtitle(ui, data);
                }
                ui.spacer();

                // 除性能与设置外，每个列表页都有自己的搜索框。
                let placeholder = match self.page {
                    Page::Processes | Page::Details => Some(tr("搜索名称、PID 或用户")),
                    Page::History => Some(tr("搜索应用名称")),
                    Page::Startup => Some(tr("搜索启动项、位置或命令")),
                    Page::Users => Some(tr("搜索用户")),
                    Page::Services => Some(tr("搜索服务名称、服务名或状态")),
                    Page::Performance | Page::Settings => None,
                };
                if let Some(placeholder) = placeholder {
                    let response = ui
                        .text_input(&mut self.filter)
                        .placeholder(placeholder)
                        .icon(IconName::Search)
                        .w(220.0)
                        .response();
                    if self.focus_search {
                        ui.focus(&response);
                        self.focus_search = false;
                        ui.request_repaint();
                    }
                    let changed = response.changed();
                    if changed {
                        self.needs_proc_order = true;
                        self.needs_detail_order = true;
                        self.needs_aux_filter = true;
                        // The heading was already drawn above with the previous
                        // query; ask for one more frame so it and the list update
                        // together, without waiting for the next sampler tick.
                        ui.request_repaint();
                    }
                }

                // 进程页右上角：运行新任务
                if self.page == Page::Processes
                    && ui
                        .button(tr("运行新任务"))
                        .icon(IconName::Plus)
                        .small()
                        .tooltip(format_args!(
                            "{} ({})",
                            tr("运行新任务"),
                            self.shortcut_text(ActionId::NewTask)
                        ))
                        .clicked()
                {
                    self.task_input.clear();
                    self.task_elevated = false;
                    ui.open_dialog("new-task");
                }

                let pause_label = if self.paused {
                    tr("继续")
                } else {
                    tr("暂停")
                };
                if ui
                    .button(pause_label.clone())
                    .icon(if self.paused {
                        IconName::Play
                    } else {
                        IconName::Pause
                    })
                    .ghost()
                    .small()
                    .tooltip(format_args!(
                        "{} ({})",
                        pause_label,
                        self.shortcut_text(ActionId::TogglePause)
                    ))
                    .clicked()
                {
                    self.perform_action(ActionId::TogglePause, ui);
                }

                if ui
                    .button(tr("刷新"))
                    .icon(IconName::Refresh)
                    .ghost()
                    .small()
                    .tooltip(format_args!(
                        "{} ({})",
                        tr("立即刷新"),
                        self.shortcut_text(ActionId::Refresh)
                    ))
                    .clicked()
                {
                    self.request_refresh();
                    self.notice = Some(("正在刷新…".to_string(), true));
                }

                // 自绘标题栏的窗口按钮
                ui.text("").w(4.0);
                if ui
                    .button(tr("最小化"))
                    .icon(IconName::Minus)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(tr("最小化"))
                    .tab_stop(false)
                    .clicked()
                {
                    ui.minimize_window();
                }
                let maximized = ui.window_maximized();
                let max_button = ui
                    .button(tr("最大化"))
                    .icon(if maximized {
                        IconName::WindowRestore
                    } else {
                        IconName::WindowMaximize
                    })
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(if maximized {
                        tr("还原")
                    } else {
                        tr("最大化")
                    });
                if max_button.tab_stop(false).maximize_button().clicked() {
                    ui.set_window_maximized(!maximized);
                }
                if ui
                    .button(tr("关闭"))
                    .icon(IconName::Close)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(tr("关闭"))
                    .tab_stop(false)
                    .clicked()
                {
                    ui.request_close();
                }
            });
    }

    fn page_subtitle(&self, ui: &mut Ui<'_>, data: &Snapshot) {
        match self.page {
            Page::Processes => {
                ui.text(if self.paused {
                    tr_fmt(format_args!("{} 个进程 · 已暂停", data.process_count))
                } else {
                    tr_fmt(format_args!(
                        "{} 个进程 · 每 {}刷新",
                        data.process_count,
                        refresh_text(self.refresh_ms)
                    ))
                })
                .text_sm()
                .muted();
            }
            Page::Performance => {
                ui.text(if self.paused {
                    tr_fmt("实时系统性能 · 已暂停")
                } else {
                    tr_fmt(format_args!(
                        "实时系统性能 · 每 {}刷新",
                        refresh_text(self.refresh_ms)
                    ))
                })
                .text_sm()
                .muted();
            }
            Page::History => {
                if self.filter.trim().is_empty() {
                    ui.text(tr("本次运行期间的应用占用")).text_sm().muted();
                } else {
                    ui.text(tr_fmt(format_args!(
                        "筛选出 {} 项",
                        self.history_view.len()
                    )))
                    .text_sm()
                    .muted();
                }
            }
            Page::Startup => {
                if self.filter.trim().is_empty() {
                    ui.text(tr_fmt(format_args!(
                        "已启用 {} 项，共 {} 项 · 只读展示",
                        data.startup.iter().filter(|s| s.enabled).count(),
                        data.startup.len()
                    )))
                    .text_sm()
                    .muted();
                } else {
                    ui.text(tr_fmt(format_args!(
                        "筛选出 {} 项 · 只读展示",
                        self.startup_view.len()
                    )))
                    .text_sm()
                    .muted();
                }
            }
            Page::Users => {
                if self.filter.trim().is_empty() {
                    ui.text(tr("当前登录用户与进程分组")).text_sm().muted();
                } else {
                    ui.text(tr_fmt(format_args!("筛选出 {} 项", self.users_view.len())))
                        .text_sm()
                        .muted();
                }
            }
            Page::Details => {
                ui.text(tr_fmt(format_args!(
                    "{} 个进程 · 详细信息",
                    data.process_count
                )))
                .text_sm()
                .muted();
            }
            Page::Services => {
                if self.filter.trim().is_empty() {
                    ui.text(tr_fmt(format_args!(
                        "{} 个服务正在运行，共 {} 个",
                        data.services.iter().filter(|s| s.running).count(),
                        data.services.len()
                    )))
                    .text_sm()
                    .muted();
                } else {
                    ui.text(tr_fmt(format_args!(
                        "筛选出 {} 项",
                        self.services_view.len()
                    )))
                    .text_sm()
                    .muted();
                }
            }
            Page::Settings => {
                ui.text(tr("常规、外观、快捷键与关于")).text_sm().muted();
            }
        }
    }

    fn status_bar(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        let surface = ui.theme().surface;
        // A search on the process pages narrows the status line to the matches.
        let subset = if matches!(self.page, Page::Processes | Page::Details) {
            self.filtered_summary(data)
        } else {
            None
        };
        ui.row()
            .w_fill()
            .h(30.0)
            .px(10.0)
            .gap(10.0)
            .items_center()
            .bg(surface)
            .bordered()
            .children(|ui| {
                if let Some(s) = subset {
                    ui.text(tr_fmt(format_args!(
                        "进程 {}/{} · CPU {:.0}% · 内存 {:.0}%",
                        s.count,
                        data.process_count,
                        s.cpu.min(100.0),
                        pct_of(s.memory, data.memory_total)
                    )))
                    .text_sm()
                    .muted();
                } else {
                    ui.text(tr_fmt(format_args!(
                        "进程 {} · CPU {:.0}% · 内存 {:.0}%",
                        data.process_count,
                        data.cpu_percent,
                        mem_percent(data)
                    )))
                    .text_sm()
                    .muted();
                }
                ui.spacer();
                self.classic_menus(ui, data);
                ui.spacer();
                ui.text(if self.paused {
                    tr_fmt(format_args!(
                        "用户 {}{} · 已暂停",
                        data.user_name,
                        if data.elevated { " · 管理员" } else { "" }
                    ))
                } else {
                    tr_fmt(format_args!(
                        "用户 {}{} · 每 {}刷新",
                        data.user_name,
                        if data.elevated { " · 管理员" } else { "" },
                        refresh_text(self.refresh_ms)
                    ))
                })
                .text_sm()
                .muted();
            });
    }

    /// The homework-required legacy menu set, folded into one unobtrusive
    /// status-bar dropdown.
    fn classic_menus(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        let trigger = ui
            .button(tr("经典菜单"))
            .icon(IconName::More)
            .ghost()
            .small()
            .tooltip(tr("文件 / 选项 / 查看 / 关机 / 帮助 / 进程"))
            .response();

        ui.dropdown_menu(&trigger)
            .side(Side::Top)
            .align(Align::Center)
            .children(|ui| {
                ui.submenu(tr("文件")).children(|ui| {
                    let item = ui.menu_item(tr("新建任务…"));
                    let item = match self.shortcuts.get(ActionId::NewTask) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::NewTask, ui);
                    }
                    ui.menu_separator();
                    let item = ui.menu_item(tr("退出 Flick"));
                    let item = match self.shortcuts.get(ActionId::Quit) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::Quit, ui);
                    }
                });
                ui.submenu(tr("选项")).children(|ui| {
                    let item = ui.menu_item(tr("总在最前")).checked(self.always_on_top);
                    let item = match self.shortcuts.get(ActionId::ToggleAlwaysOnTop) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::ToggleAlwaysOnTop, ui);
                    }
                });
                ui.submenu(tr("查看")).children(|ui| {
                    let item = ui.menu_item(tr("立即刷新"));
                    let item = match self.shortcuts.get(ActionId::Refresh) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::Refresh, ui);
                    }
                    ui.menu_separator();
                    let item = ui.menu_item(tr("小图标")).checked(!self.detailed);
                    let item = match self.shortcuts.get(ActionId::ToggleDense) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.set_view(false);
                        self.notice = Some(("已切换到小图标视图".to_string(), true));
                    }
                    let item = ui.menu_item(tr("详细列表")).checked(self.detailed);
                    if item.clicked() {
                        self.set_view(true);
                        self.notice = Some(("已切换到详细列表".to_string(), true));
                    }
                });
                ui.submenu(tr("关机")).children(|ui| {
                    if ui.menu_item(tr("关机…")).clicked() {
                        self.pending_confirm = Some(ConfirmAction::Shutdown);
                        ui.open_dialog("confirm");
                    }
                    if ui.menu_item(tr("注销…")).clicked() {
                        self.pending_confirm = Some(ConfirmAction::Logoff);
                        ui.open_dialog("confirm");
                    }
                });
                ui.submenu(tr("帮助")).children(|ui| {
                    let item = ui.menu_item(tr("关于 Flick"));
                    let item = match self.shortcuts.get(ActionId::About) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::About, ui);
                    }
                });
                ui.submenu(tr("进程")).children(|ui| {
                    let item = ui.menu_item(tr("新建任务…"));
                    let item = match self.shortcuts.get(ActionId::NewTask) {
                        Some(shortcut) => item.shortcut(shortcut),
                        None => item,
                    };
                    if item.clicked() {
                        self.perform_action(ActionId::NewTask, ui);
                    }
                    ui.menu_separator();
                    let has_proc = self.selected_pid.is_some();
                    let has_file_path = self.selected_file_path(data).is_some();
                    let has_kill_target = self.has_kill_target();
                    if ui
                        .menu_item(tr("切换到此进程"))
                        .disabled(!has_proc)
                        .clicked()
                    {
                        if let Some(pid) = self.selected_pid {
                            match sys::ops::switch_to(pid) {
                                Ok(()) => self.notice = Some((format!("已切换到 PID {pid}"), true)),
                                Err(e) => self.notice = Some((e, false)),
                            }
                        }
                    }
                    if ui
                        .menu_item(tr("打开文件位置"))
                        .disabled(!has_file_path)
                        .clicked()
                    {
                        if let Some(path) = self.selected_file_path(data) {
                            if let Err(e) = sys::ops::open_file_location(path) {
                                self.notice = Some((e, false));
                            }
                        }
                    }
                    ui.menu_separator();
                    if ui
                        .menu_item(tr("结束任务"))
                        .disabled(!has_kill_target)
                        .clicked()
                    {
                        if let Some(action) = self.kill_action(false) {
                            self.pending_confirm = Some(action);
                            ui.open_dialog("confirm");
                        }
                    }
                    if ui
                        .menu_item(tr("结束进程树"))
                        .disabled(!has_kill_target)
                        .clicked()
                    {
                        if let Some(action) = self.kill_action(true) {
                            self.pending_confirm = Some(action);
                            ui.open_dialog("confirm");
                        }
                    }
                });
            });
    }

    // -----------------------------------------------------------------------
    // Pages
    // -----------------------------------------------------------------------

    fn processes_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        let mem_pct = mem_percent(data);
        let used_gb = gb(data.memory_used);
        let total_gb = gb(data.memory_total);
        // With a search active, the summary cards describe the matches only:
        // their share of the system CPU and physical memory, not whole-machine
        // totals.
        let subset = self.filtered_summary(data);
        let filtered = subset.is_some();
        let count = subset
            .as_ref()
            .map_or(data.process_count as usize, |s| s.count);
        let cpu_shown = subset
            .as_ref()
            .map_or(data.cpu_percent, |s| s.cpu.min(100.0));
        let mem_shown = subset.as_ref().map_or(data.memory_used, |s| s.memory);
        let mem_pct_shown = subset
            .as_ref()
            .map_or(mem_pct, |s| pct_of(s.memory, data.memory_total));

        ui.row().w_fill().gap(8.0).children(|ui| {
            stat_card(
                ui,
                IconName::Layers,
                &tr("进程"),
                |ui| {
                    ui.text(format_args!("{count}")).font_bold();
                },
                |ui| {
                    if filtered {
                        ui.text(tr_fmt(format_args!("筛选自 {} 个进程", data.process_count)))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(tr("所有进程")).text_sm().muted();
                    }
                },
            );
            stat_card(
                ui,
                IconName::Heart,
                &tr("CPU 使用率"),
                |ui| {
                    ui.text(format_args!("{cpu_shown:.0}%")).font_bold();
                },
                |ui| {
                    if filtered {
                        ui.text(tr_fmt(format_args!("{count} 个进程合计")))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(tr_fmt(format_args!("{} 个逻辑处理器", data.logical_cores)))
                            .text_sm()
                            .muted();
                    }
                },
            );
            stat_card(
                ui,
                IconName::Cpu,
                &tr("内存使用率"),
                |ui| {
                    ui.text(format_args!("{mem_pct_shown:.0}%")).font_bold();
                },
                |ui| {
                    if filtered {
                        ui.text(format_args!("{:.1} / {total_gb:.1} GB", gb(mem_shown)))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(format_args!("{used_gb:.1} / {total_gb:.1} GB"))
                            .text_sm()
                            .muted();
                    }
                },
            );
            stat_card(
                ui,
                IconName::User,
                &tr("当前用户"),
                |ui| {
                    ui.text(&data.user_name).font_bold();
                },
                |ui| {
                    ui.text(if data.elevated {
                        tr("管理员")
                    } else {
                        tr("标准用户")
                    })
                    .text_sm()
                    .muted();
                },
            );
        });

        let mode = if self.detailed {
            TableMode::ProcessesDetailed
        } else {
            TableMode::ProcessesCompact
        };
        self.process_table(ui, data, mode);
    }

    fn performance_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        ui.row().w_fill().gap(14.0).items_center().children(|ui| {
            ui.text(tr("系统摘要")).text_sm().font_bold();
            ui.text(tr_fmt(format_args!("进程 {}", data.process_count)))
                .text_sm()
                .muted();
            ui.text(tr_fmt(format_args!("线程 {}", data.thread_count)))
                .text_sm()
                .muted();
            ui.text(tr_fmt(format_args!("句柄 {}", data.handle_count)))
                .text_sm()
                .muted();
            ui.text(tr_fmt(format_args!(
                "当前用户 {}{}",
                data.user_name,
                if data.elevated { " · 管理员" } else { "" }
            )))
            .text_sm()
            .muted();
        });

        let (win_w, _) = ui.window_size();
        let sidebar_w = if self.sidebar_collapsed { 0.0 } else { 196.0 };
        let rail_w = 200.0;
        let right_w = (win_w - sidebar_w - 24.0 - rail_w - 12.0).max(0.0);
        let all_on =
            self.show_cpu && self.show_memory && self.show_disk && self.show_gpu && self.show_net;
        let all_off = !(self.show_cpu
            || self.show_memory
            || self.show_disk
            || self.show_gpu
            || self.show_net);

        ui.row().w_fill().h_fill().gap(12.0).children(|ui| {
            // 左侧资源列表：小卡片兼作选择器，点击切换该资源是否在主区域显示。
            ui.column().w(rail_w).h_fill().gap(8.0).children(|ui| {
                ui.row().w_fill().items_center().gap(4.0).children(|ui| {
                    ui.text(tr("资源")).text_sm().muted();
                    ui.spacer();
                    // 两个按钮始终可见，仅在已全部显示/全部取消时禁用，
                    // 避免点击后按钮文字突然消失。
                    if ui
                        .button(tr("全部显示"))
                        .ghost()
                        .small()
                        .disabled(all_on)
                        .clicked()
                    {
                        self.show_cpu = true;
                        self.show_memory = true;
                        self.show_disk = true;
                        self.show_gpu = true;
                        self.show_net = true;
                        save_settings(self.prefs());
                    }
                    if ui
                        .button(tr("全部取消"))
                        .ghost()
                        .small()
                        .disabled(all_off)
                        .clicked()
                    {
                        self.show_cpu = false;
                        self.show_memory = false;
                        self.show_disk = false;
                        self.show_gpu = false;
                        self.show_net = false;
                        save_settings(self.prefs());
                    }
                });
                self.perf_tile(ui, data, PerfCard::Cpu);
                self.perf_tile(ui, data, PerfCard::Memory);
                self.perf_tile(ui, data, PerfCard::Disk);
                self.perf_tile(ui, data, PerfCard::Gpu);
                self.perf_tile(ui, data, PerfCard::Net);
            });

            // 右侧：只显示在资源列表里选中的资源。
            ui.column().w_fill().h_fill().gap(12.0).children(|ui| {
                let mut cards = [PerfCard::Cpu; 5];
                let mut count = 0usize;
                if self.show_cpu {
                    cards[count] = PerfCard::Cpu;
                    count += 1;
                }
                if self.show_memory {
                    cards[count] = PerfCard::Memory;
                    count += 1;
                }
                if self.show_disk {
                    cards[count] = PerfCard::Disk;
                    count += 1;
                }
                if self.show_gpu {
                    cards[count] = PerfCard::Gpu;
                    count += 1;
                }
                if self.show_net {
                    cards[count] = PerfCard::Net;
                    count += 1;
                }
                if count == 0 {
                    // 水平、垂直都居中显示提示。
                    ui.column().w_fill().h_fill().items_center().children(|ui| {
                        ui.spacer();
                        ui.text(tr("点击左侧资源卡片，选择要显示的内容（可多选）。"))
                            .text_sm()
                            .muted();
                        ui.spacer();
                    });
                    return;
                }
                let per_row = if right_w >= 620.0 { 2 } else { 1 };
                let rows_count = count.div_ceil(per_row);
                let chart_h = if rows_count >= 2 { 84.0 } else { 180.0 };
                // Fixed card height gives the scroll area a real content height:
                // with all five sections shown the last row falls below the
                // viewport and the right pane scrolls vertically.
                let card_h = chart_h + 174.0;
                ui.scroll().w_fill().h_fill().gap(12.0).children(|ui| {
                    for chunk in cards[..count].chunks(per_row) {
                        ui.row().w_fill().gap(12.0).children(|ui| {
                            for &card in chunk {
                                self.perf_card(ui, data, card, chart_h, card_h);
                            }
                        });
                    }
                });
            });
        });
    }

    /// One resource tile in the performance rail. It shows a live value and a
    /// sparkline, and toggles whether that resource's card is shown on the right.
    fn perf_tile(&mut self, ui: &mut Ui<'_>, data: &Snapshot, card: PerfCard) {
        let selected = match card {
            PerfCard::Cpu => self.show_cpu,
            PerfCard::Memory => self.show_memory,
            PerfCard::Disk => self.show_disk,
            PerfCard::Gpu => self.show_gpu,
            PerfCard::Net => self.show_net,
        };
        let t = ui.theme();
        // Quiet selection: neutral card with a 1px accent ring. Hovering
        // strengthens the ring; pressing tints it so a click registers
        // visually even before the right-hand panels change.
        let frame = if selected { t.accent } else { t.border };
        let frame_hover = if selected {
            t.accent_hover
        } else {
            t.border_strong
        };
        let frame_active = if selected { t.accent_active } else { t.accent };
        let inner = t.surface;
        let hist: &[f32] = match card {
            PerfCard::Cpu => &self.cpu_hist,
            PerfCard::Memory => &self.mem_hist,
            PerfCard::Disk => &self.disk_hist,
            PerfCard::Gpu => &self.gpu_hist,
            PerfCard::Net => &self.net_hist,
        };
        let color = Color::hex(card.color());
        let (_, resp) = ui
            .column()
            .w_fill()
            .h(96.0)
            .p(1.0)
            .bg(frame)
            .rounded(11.0)
            .hover(move |style| style.bg(frame_hover))
            .active(move |style| style.bg(frame_active))
            .children_with_response(|ui| {
                ui.column()
                    .w_fill()
                    .h_fill()
                    .px(9.0)
                    .py(7.0)
                    .gap(3.0)
                    .bg(inner)
                    .rounded(10.0)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                            ui.icon(card.icon());
                            ui.text(tr(card.title(data))).font_bold();
                            ui.spacer();
                            match card {
                                PerfCard::Cpu => ui
                                    .text(format_args!("{:.0}%", data.cpu_percent))
                                    .font_bold(),
                                PerfCard::Memory => ui
                                    .text(format_args!("{:.0}%", mem_percent(data)))
                                    .font_bold(),
                                PerfCard::Disk => ui
                                    .text(format_args!("{:.0}%", data.disk_active_percent))
                                    .font_bold(),
                                PerfCard::Gpu => {
                                    if data.gpu_available {
                                        ui.text(format_args!("{:.0}%", data.gpu_util_percent))
                                            .font_bold()
                                    } else {
                                        ui.text("—").font_bold()
                                    }
                                }
                                PerfCard::Net => {
                                    if data.net_available {
                                        ui.text(format_args!("{:.0}%", data.net_util_percent))
                                            .font_bold()
                                    } else {
                                        ui.text("—").font_bold()
                                    }
                                }
                            };
                        });
                        tm_cpui::chart::sparkline(ui, hist, 100.0, color, 34.0);
                        match card {
                            PerfCard::Cpu => {
                                ui.text(tr_fmt(format_args!(
                                    "{} 个逻辑处理器",
                                    data.logical_cores
                                )))
                                .text_sm()
                                .muted();
                            }
                            PerfCard::Memory => {
                                ui.text(format_args!(
                                    "{:.1} / {:.1} GB",
                                    gb(data.memory_used),
                                    gb(data.memory_total)
                                ))
                                .text_sm()
                                .muted();
                            }
                            PerfCard::Disk => {
                                ui.text(tr_fmt(format_args!(
                                    "读 {:.1} · 写 {:.1} MB/s",
                                    data.disk_read_bps / 1_048_576.0,
                                    data.disk_write_bps / 1_048_576.0
                                )))
                                .text_sm()
                                .muted()
                                .truncate();
                            }
                            PerfCard::Gpu => {
                                if data.gpu_name.is_empty() {
                                    ui.text(tr("未检测到 GPU")).text_sm().muted().truncate();
                                } else {
                                    ui.text(&data.gpu_name).text_sm().muted().truncate();
                                }
                            }
                            PerfCard::Net => {
                                if data.net_name.is_empty() {
                                    ui.text(tr("未检测到网络适配器"))
                                        .text_sm()
                                        .muted()
                                        .truncate();
                                } else {
                                    ui.text(&data.net_name).text_sm().muted().truncate();
                                }
                            }
                        };
                    });
            });
        if resp.clicked() {
            match card {
                PerfCard::Cpu => self.show_cpu = !self.show_cpu,
                PerfCard::Memory => self.show_memory = !self.show_memory,
                PerfCard::Disk => self.show_disk = !self.show_disk,
                PerfCard::Gpu => self.show_gpu = !self.show_gpu,
                PerfCard::Net => self.show_net = !self.show_net,
            }
            save_settings(self.prefs());
        }
    }

    fn perf_card(
        &mut self,
        ui: &mut Ui<'_>,
        data: &Snapshot,
        card: PerfCard,
        chart_h: f32,
        card_h: f32,
    ) {
        let surface = ui.theme().surface;
        let cpu_hist = &self.cpu_hist;
        let mem_hist = &self.mem_hist;
        let disk_hist = &self.disk_hist;
        let gpu_hist = &self.gpu_hist;
        let net_hist = &self.net_hist;
        ui.column()
            .w_fill()
            .h(card_h)
            .p(14.0)
            .gap(6.0)
            .bg(surface)
            .bordered()
            .rounded(10.0)
            .children(|ui| match card {
                PerfCard::Cpu => {
                    let cpu_pct = data.cpu_percent;
                    let base_ghz = data.cpu_base_mhz as f32 / 1000.0;
                    let uptime = data.uptime_secs;
                    let (days, hours, minutes, seconds) = (
                        uptime / 86_400,
                        (uptime % 86_400) / 3_600,
                        (uptime % 3_600) / 60,
                        uptime % 60,
                    );
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text("CPU").font_bold();
                            ui.text(tr("利用率")).text_sm().muted();
                        });
                        ui.spacer();
                        ui.text(format_args!("{cpu_pct:.0}%")).font_bold();
                    });
                    tm_cpui::chart::line_chart(ui, cpu_hist, 100.0, Color::hex(CPU_CHART), chart_h);
                    ui.row().w_fill().children(|ui| {
                        ui.text(tr("60 秒前")).text_sm().muted();
                        ui.spacer();
                        ui.text(tr("现在")).text_sm().muted();
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(
                            ui,
                            &tr("逻辑处理器"),
                            format_args!("{}", data.logical_cores),
                        );
                        stat_pair(ui, &tr("基准速度"), format_args!("{base_ghz:.2} GHz"));
                        stat_pair(
                            ui,
                            &tr("正常运行时间"),
                            tr_fmt(format_args!(
                                "{days} 天 {hours:02}:{minutes:02}:{seconds:02}"
                            )),
                        );
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(ui, &tr("进程"), format_args!("{}", data.process_count));
                        stat_pair(ui, &tr("线程"), format_args!("{}", data.thread_count));
                        stat_pair(ui, &tr("句柄"), format_args!("{}", data.handle_count));
                    });
                }
                PerfCard::Memory => {
                    let mem_pct = mem_percent(data);
                    let used_gb = gb(data.memory_used);
                    let total_gb = gb(data.memory_total);
                    let avail_gb = gb(data.memory_available);
                    let commit_used_gb = gb(data.commit_used);
                    let commit_limit_gb = gb(data.commit_limit);
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("内存")).font_bold();
                            ui.text(tr_fmt(format_args!("使用中 · {used_gb:.1} GB")))
                                .text_sm()
                                .muted();
                        });
                        ui.spacer();
                        ui.text(format_args!("{mem_pct:.0}%")).font_bold();
                    });
                    tm_cpui::chart::line_chart(ui, mem_hist, 100.0, Color::hex(MEM_CHART), chart_h);
                    ui.row().w_fill().children(|ui| {
                        ui.text(tr("60 秒前")).text_sm().muted();
                        ui.spacer();
                        ui.text(tr("现在")).text_sm().muted();
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(ui, &tr("总量"), format_args!("{total_gb:.1} GB"));
                        stat_pair(ui, &tr("可用"), format_args!("{avail_gb:.1} GB"));
                        stat_pair(
                            ui,
                            &tr("已提交"),
                            format_args!("{commit_used_gb:.1} / {commit_limit_gb:.1} GB"),
                        );
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(ui, &tr("使用中"), format_args!("{used_gb:.1} GB"));
                        stat_pair(ui, &tr("使用率"), format_args!("{mem_pct:.0}%"));
                        stat_pair(
                            ui,
                            &tr("逻辑处理器"),
                            format_args!("{}", data.logical_cores),
                        );
                    });
                }
                PerfCard::Disk => {
                    let active = data.disk_active_percent;
                    let read_mb = data.disk_read_bps / 1_048_576.0;
                    let write_mb = data.disk_write_bps / 1_048_576.0;
                    let total_gb = gb(data.disk_total_bytes);
                    let free_gb = gb(data.disk_free_bytes);
                    let used_gb = gb(data.disk_total_bytes.saturating_sub(data.disk_free_bytes));
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("磁盘")).font_bold();
                            ui.text(tr("所有物理磁盘 · 活动时间")).text_sm().muted();
                        });
                        ui.spacer();
                        ui.text(format_args!("{active:.0}%")).font_bold();
                    });
                    tm_cpui::chart::line_chart(
                        ui,
                        disk_hist,
                        100.0,
                        Color::hex(DISK_CHART),
                        chart_h,
                    );
                    ui.row().w_fill().children(|ui| {
                        ui.text(tr("60 秒前")).text_sm().muted();
                        ui.spacer();
                        ui.text(tr("现在")).text_sm().muted();
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(ui, &tr("读取"), format_args!("{read_mb:.1} MB/s"));
                        stat_pair(ui, &tr("写入"), format_args!("{write_mb:.1} MB/s"));
                        stat_pair(ui, &tr("总容量"), format_args!("{total_gb:.1} GB"));
                    });
                    ui.row().w_fill().gap(12.0).children(|ui| {
                        stat_pair(ui, &tr("已用"), format_args!("{used_gb:.1} GB"));
                        stat_pair(ui, &tr("可用"), format_args!("{free_gb:.1} GB"));
                        stat_pair(ui, &tr("活动时间"), format_args!("{active:.0}%"));
                    });
                }
                PerfCard::Gpu => {
                    let util = data.gpu_util_percent;
                    let used_gb = gb(data.gpu_dedicated_used);
                    let total_gb = gb(data.gpu_dedicated_total);
                    let shared_gb = gb(data.gpu_shared_used);
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text("GPU").font_bold();
                            if data.gpu_name.is_empty() {
                                ui.text(tr("显卡")).text_sm().muted();
                            } else {
                                ui.text(&data.gpu_name).text_sm().muted().truncate();
                            }
                        });
                        ui.spacer();
                        ui.text(format_args!("{util:.0}%")).font_bold();
                    });
                    if !data.gpu_available {
                        ui.empty(tr(
                            "未检测到 GPU 性能计数器（可能没有独立显卡或运行在虚拟机中）。",
                        ));
                    } else {
                        tm_cpui::chart::line_chart(
                            ui,
                            gpu_hist,
                            100.0,
                            Color::hex(GPU_CHART),
                            chart_h,
                        );
                        ui.row().w_fill().children(|ui| {
                            ui.text(tr("60 秒前")).text_sm().muted();
                            ui.spacer();
                            ui.text(tr("现在")).text_sm().muted();
                        });
                        ui.row().w_fill().gap(12.0).children(|ui| {
                            stat_pair(
                                ui,
                                &tr("专用显存"),
                                format_args!("{used_gb:.1} / {total_gb:.1} GB"),
                            );
                            stat_pair(ui, &tr("共享内存"), format_args!("{shared_gb:.1} GB"));
                            stat_pair(ui, &tr("利用率"), format_args!("{util:.0}%"));
                        });
                        ui.row().w_fill().gap(12.0).children(|ui| {
                            stat_pair(
                                ui,
                                &tr("显卡"),
                                format_args!(
                                    "{}",
                                    if data.gpu_name.is_empty() {
                                        "GPU"
                                    } else {
                                        data.gpu_name.as_str()
                                    }
                                ),
                            );
                        });
                    }
                }
                PerfCard::Net => {
                    let util = data.net_util_percent;
                    let recv_mbps = data.net_recv_bps * 8.0 / 1_000_000.0;
                    let send_mbps = data.net_send_bps * 8.0 / 1_000_000.0;
                    let link_bps = data.net_link_bps;
                    let title = if data.net_wireless { "Wi-Fi" } else { "网络" };
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).min_w(0.0).children(|ui| {
                            ui.text(tr(title)).font_bold();
                            if data.net_name.is_empty() {
                                ui.text(tr("网络适配器")).text_sm().muted();
                            } else {
                                ui.text(&data.net_name).text_sm().muted().truncate();
                            }
                        });
                        ui.spacer();
                        if data.net_available {
                            ui.text(format_args!("{util:.0}%")).font_bold();
                        } else {
                            ui.text("—").font_bold();
                        }
                    });
                    if !data.net_available {
                        ui.empty(tr("未检测到网络适配器或网络性能计数器。"));
                    } else {
                        tm_cpui::chart::line_chart(
                            ui,
                            net_hist,
                            100.0,
                            Color::hex(NET_CHART),
                            chart_h,
                        );
                        ui.row().w_fill().children(|ui| {
                            ui.text(tr("60 秒前")).text_sm().muted();
                            ui.spacer();
                            ui.text(tr("现在")).text_sm().muted();
                        });
                        ui.row().w_fill().gap(12.0).children(|ui| {
                            stat_pair(ui, &tr("发送"), format_args!("{send_mbps:.2} Mbps"));
                            stat_pair(ui, &tr("接收"), format_args!("{recv_mbps:.2} Mbps"));
                            if link_bps >= 1_000_000_000.0 {
                                stat_pair(
                                    ui,
                                    &tr("链路速度"),
                                    format_args!("{:.1} Gbps", link_bps / 1_000_000_000.0),
                                );
                            } else {
                                stat_pair(
                                    ui,
                                    &tr("链路速度"),
                                    format_args!("{:.0} Mbps", link_bps / 1_000_000.0),
                                );
                            }
                        });
                        ui.row().w_fill().gap(12.0).children(|ui| {
                            stat_pair(
                                ui,
                                &tr("适配器"),
                                format_args!(
                                    "{}",
                                    if data.net_name.is_empty() {
                                        title
                                    } else {
                                        data.net_name.as_str()
                                    }
                                ),
                            );
                            stat_pair(ui, &tr("利用率"), format_args!("{util:.0}%"));
                        });
                    }
                }
            });
    }

    fn history_page(&mut self, ui: &mut Ui<'_>, _data: &Snapshot) {
        if self.history.is_empty() {
            ui.empty(tr("正在收集应用历史…"));
            return;
        }
        if self.history_view.is_empty() {
            ui.empty(tr("没有匹配的应用"));
            return;
        }
        let col_app = tr("应用");
        let col_cpu_time = tr("CPU 时间");
        let col_avg_mem = tr("平均内存");
        let col_peak_mem = tr("峰值内存");
        let col_procs = tr("当前进程");
        let columns = [
            TableColumn::new(&col_app).w_fill(),
            TableColumn::new(&col_cpu_time).w(120.0).align(Align::End),
            TableColumn::new(&col_avg_mem).w(110.0).align(Align::End),
            TableColumn::new(&col_peak_mem).w(110.0).align(Align::End),
            TableColumn::new(&col_procs).w(90.0).align(Align::End),
        ];
        let history = &self.history;
        let view = &self.history_view;
        let icons = &self.icons;
        ui.table(&columns, view.len())
            .h_fill()
            .row_height(30.0)
            .show(|row, i| {
                let h = &history[view[i]];
                row.cell(|ui| {
                    ui.row().gap(8.0).items_center().children(|ui| {
                        if let Some(bitmap) = icons.get(&h.icon_key).and_then(|e| e.as_ref()) {
                            ui.image(bitmap).size(16, 16);
                        } else {
                            ui.icon(proc_icon(&h.name)).size(16.0);
                        }
                        ui.text(&h.name).truncate();
                    });
                });
                let secs = h.cpu_secs;
                if secs >= 60.0 {
                    row.text(tr_fmt(format_args!(
                        "{:.0} 分 {:.0} 秒",
                        (secs / 60.0).floor(),
                        secs % 60.0
                    )))
                    .text_sm();
                } else {
                    row.text(tr_fmt(format_args!("{secs:.1} 秒"))).text_sm();
                }
                row.text(format_args!(
                    "{:.1} MB",
                    h.mem_sum / (h.samples.max(1) as f64) / 1_048_576.0
                ))
                .text_sm();
                row.text(format_args!("{:.1} MB", mb(h.peak))).text_sm();
                row.text(format_args!("{}", h.procs)).text_sm();
            });
    }

    fn startup_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        if data.startup.is_empty() {
            ui.empty(tr("没有发现启动项，或读取注册表失败。"));
            return;
        }
        if self.startup_view.is_empty() {
            ui.empty(tr("没有匹配的启动项"));
            return;
        }
        let col_name = tr("名称");
        let col_status = tr("状态");
        let col_location = tr("位置");
        let col_command = tr("命令");
        let columns = [
            TableColumn::new(&col_name).w(220.0),
            TableColumn::new(&col_status).w(88.0),
            TableColumn::new(&col_location).w(190.0),
            TableColumn::new(&col_command).w_fill(),
        ];
        let startup = &data.startup;
        let view = &self.startup_view;
        ui.table(&columns, view.len())
            .h_fill()
            .row_height(30.0)
            .show(|row, i| {
                let s = &startup[view[i]];
                row.text(&s.name).text_sm();
                row.text(if s.enabled {
                    tr("已启用")
                } else {
                    tr("已禁用")
                })
                .text_sm();
                row.text(tr_fmt(&s.location)).text_sm().muted();
                row.text(&s.command).text_sm().muted();
            });
    }

    fn users_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        ui.row().w_fill().gap(8.0).children(|ui| {
            stat_card(
                ui,
                IconName::User,
                &tr("当前用户"),
                |ui| {
                    ui.text(&data.user_name).font_bold();
                },
                |ui| {
                    ui.text(if data.elevated {
                        tr("管理员")
                    } else {
                        tr("标准用户")
                    })
                    .text_sm()
                    .muted();
                },
            );
            stat_card(
                ui,
                IconName::Users,
                &tr("用户分组"),
                |ui| {
                    ui.text(format_args!("{}", self.user_rows.len()))
                        .font_bold();
                },
                |ui| {
                    ui.text(tr("按进程所属账户汇总")).text_sm().muted();
                },
            );
            stat_card(
                ui,
                IconName::Layers,
                &tr("进程总数"),
                |ui| {
                    ui.text(format_args!("{}", data.process_count)).font_bold();
                },
                |ui| {
                    ui.text(tr("含受保护进程")).text_sm().muted();
                },
            );
        });

        if self.user_rows.is_empty() {
            ui.empty(tr("正在收集用户信息…"));
            return;
        }
        if self.users_view.is_empty() {
            ui.empty(tr("没有匹配的用户"));
            return;
        }
        let col_user = tr_user_column();
        let col_status = tr("状态");
        let col_cpu = tr("CPU");
        let col_memory = tr("内存");
        let col_procs = tr("进程");
        let columns = [
            TableColumn::new(&col_user).w_fill(),
            TableColumn::new(&col_status).w(90.0),
            TableColumn::new(&col_cpu).w(90.0).align(Align::End),
            TableColumn::new(&col_memory).w(120.0).align(Align::End),
            TableColumn::new(&col_procs).w(80.0).align(Align::End),
        ];
        let rows = &self.user_rows;
        let view = &self.users_view;
        ui.table(&columns, view.len())
            .h_fill()
            .row_height(30.0)
            .show(|row, i| {
                let u = &rows[view[i]];
                row.cell(|ui| {
                    ui.row().gap(8.0).items_center().children(|ui| {
                        ui.icon(IconName::User);
                        ui.text(&u.name).truncate();
                    });
                });
                row.text(tr("活动")).text_sm();
                row.text(format_args!("{:.1}%", u.cpu)).text_sm();
                row.text(format_args!("{:.1} MB", mb(u.memory))).text_sm();
                row.text(format_args!("{}", u.count)).text_sm();
            });
    }

    fn prefs(&self) -> Prefs {
        Prefs {
            refresh_ms: self.refresh_ms,
            appearance: self.appearance,
            language: self.language,
            icon_style: self.icon_style,
            shortcuts: self.shortcuts,
            show_cpu: self.show_cpu,
            show_memory: self.show_memory,
            show_disk: self.show_disk,
            show_gpu: self.show_gpu,
            show_net: self.show_net,
            confirm_exit: self.confirm_exit,
        }
    }

    fn settings_page(&mut self, ui: &mut Ui<'_>) {
        let surface = ui.theme().surface;
        ui.row().w_fill().h_fill().gap(12.0).children(|ui| {
            // 左侧目录
            ui.column()
                .w(176.0)
                .h_fill()
                .p(8.0)
                .gap(4.0)
                .bg(surface)
                .bordered()
                .rounded(10.0)
                .children(|ui| {
                    for tab in SettingsTab::ALL {
                        let active = self.settings_tab == tab;
                        let button = ui.button(tr(tab.label())).w_fill();
                        let button = if active { button.outline() } else { button.ghost() };
                        if button.clicked() {
                            self.settings_tab = tab;
                            ui.request_repaint();
                        }
                    }
                });
            // 右侧内容
            ui.column().w_fill().h_fill().children(|ui| match self.settings_tab {
                SettingsTab::General => self.settings_general(ui),
                SettingsTab::Appearance => self.settings_appearance(ui),
                SettingsTab::Shortcuts => self.settings_shortcuts(ui),
                SettingsTab::About => self.settings_about(ui),
            });
        });
    }

    fn settings_general(&mut self, ui: &mut Ui<'_>) {
        let surface = ui.theme().surface;
        ui.scroll().w_fill().h_fill().gap(12.0).children(|ui| {
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(14.0)
                .bg(surface)
                .bordered()
                .rounded(10.0)
                .children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("语言")).font_bold();
                            ui.text(tr("切换界面文字与内置控件语言，立即生效并跨会话保存"))
                                .text_sm()
                                .muted();
                        });
                        ui.spacer();
                        let languages = [
                            (Language::Simplified, "简体中文"),
                            (Language::Traditional, "繁體中文"),
                            (Language::English, "English"),
                        ];
                        if ui.select(&mut self.language, &languages).changed() {
                            crate::i18n::set_language(self.language);
                            ui.set_locale(self.language.locale());
                            ui.set_title("Flick");
                            save_settings(self.prefs());
                            ui.request_repaint();
                        }
                    });
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("刷新频率")).font_bold();
                            ui.text(tr("控制进程与性能数据的采样间隔，修改后立即生效"))
                                .text_sm()
                                .muted();
                        });
                        ui.spacer();
                        let options = [
                            (500u64, tr("0.5 秒")),
                            (1000, tr("1 秒")),
                            (2000, tr("2 秒")),
                            (5000, tr("5 秒")),
                            (10000, tr("10 秒")),
                        ];
                        let changed = ui.select(&mut self.refresh_ms, &options).changed();
                        if changed {
                            if let Some(tx) = &self.commands {
                                let _ = tx.send(SamplerCommand::SetInterval(self.refresh_ms));
                            }
                            save_settings(self.prefs());
                        }
                    });
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("退出前确认")).font_bold();
                            ui.text(tr(
                                "点击右上角关闭或选择“退出 Flick”时先弹出确认框；默认关闭",
                            ))
                            .text_sm()
                            .muted();
                        });
                        ui.spacer();
                        if ui.checkbox(&mut self.confirm_exit, tr("开启")).changed() {
                            save_settings(self.prefs());
                        }
                    });
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("恢复默认设置")).font_bold();
                            ui.text(tr(
                                "刷新频率、外观、图标、语言、快捷键、性能页显示内容与退出确认都恢复为初始值",
                            ))
                            .text_sm()
                            .muted();
                        });
                        ui.spacer();
                        if ui.button(tr("恢复默认")).clicked() {
                            self.refresh_ms = 1000;
                            self.appearance = Appearance::System;
                            self.language = Language::Simplified;
                            self.icon_style = IconStyle::Black;
                            self.shortcuts.reset_all();
                            self.recording_shortcut = None;
                            crate::i18n::set_language(self.language);
                            self.show_cpu = true;
                            self.show_memory = true;
                            self.show_disk = true;
                            self.show_gpu = true;
                            self.show_net = true;
                            self.confirm_exit = false;
                            if let Some(tx) = &self.commands {
                                let _ = tx.send(SamplerCommand::SetInterval(self.refresh_ms));
                            }
                            ui.set_appearance(self.appearance);
                            ui.set_locale(self.language.locale());
                            ui.set_title("Flick");
                            save_settings(self.prefs());
                            self.notice = Some(("已恢复默认设置".to_string(), true));
                            ui.request_repaint();
                        }
                    });
                });
        });
    }

    fn settings_appearance(&mut self, ui: &mut Ui<'_>) {
        let surface = ui.theme().surface;
        let icon = self.app_icon();
        ui.scroll().w_fill().h_fill().gap(12.0).children(|ui| {
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(14.0)
                .bg(surface)
                .bordered()
                .rounded(10.0)
                .children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("外观")).font_bold();
                            ui.text(tr("浅色 / 深色立即生效；跟随系统会随 Windows 主题变化"))
                                .text_sm()
                                .muted();
                        });
                        ui.spacer();
                        let looks = [
                            (Appearance::System, tr("跟随系统")),
                            (Appearance::Light, tr("浅色")),
                            (Appearance::Dark, tr("深色")),
                        ];
                        let changed = ui.select(&mut self.appearance, &looks).changed();
                        if changed {
                            ui.set_appearance(self.appearance);
                            save_settings(self.prefs());
                        }
                    });
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("应用图标")).font_bold();
                            ui.text(tr(
                                "选择标题栏、关于页与窗口图标使用的样式（窗口图标重启后生效）",
                            ))
                            .text_sm()
                            .muted();
                        });
                        ui.spacer();
                        if let Some(icon) = icon.as_ref() {
                            ui.image(icon).size(26.0, 26.0);
                        }
                        let styles = [
                            (IconStyle::Black, tr(IconStyle::Black.label())),
                            (IconStyle::White, tr(IconStyle::White.label())),
                        ];
                        if ui.select(&mut self.icon_style, &styles).changed() {
                            save_settings(self.prefs());
                            ui.request_repaint();
                        }
                    });
                });
        });
    }

    fn settings_shortcuts(&mut self, ui: &mut Ui<'_>) {
        let surface = ui.theme().surface;
        ui.scroll().w_fill().h_fill().gap(12.0).children(|ui| {
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(8.0)
                .bg(surface)
                .bordered()
                .rounded(10.0)
                .children(|ui| {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.column().gap(1.0).children(|ui| {
                            ui.text(tr("快捷键")).font_bold();
                            ui.text(tr(
                                "点击当前快捷键后直接按新组合；Esc 取消，Delete 或 Backspace 清除",
                            ))
                            .text_sm()
                            .muted();
                        });
                        ui.spacer();
                        if ui.button(tr("恢复默认快捷键")).ghost().small().clicked() {
                            self.shortcuts.reset_all();
                            self.recording_shortcut = None;
                            save_settings(self.prefs());
                            self.notice = Some(("已恢复默认快捷键".to_string(), true));
                        }
                    });
                    ui.text(tr("页面切换")).text_sm().font_bold();
                    for action in ActionId::PAGES {
                        self.shortcut_row(ui, action);
                    }
                    ui.text(tr("常用操作")).text_sm().font_bold();
                    for action in ActionId::COMMANDS {
                        self.shortcut_row(ui, action);
                    }
                });
        });
    }

    fn settings_about(&mut self, ui: &mut Ui<'_>) {
        let surface = ui.theme().surface;
        let icon = self.app_icon();
        ui.column()
            .w_fill()
            .h_fill()
            .items_center()
            .gap(14.0)
            .children(|ui| {
                ui.spacer();
                ui.column().items_center().gap(4.0).children(|ui| {
                    if let Some(icon) = icon.as_ref() {
                        ui.image(icon).size(104.0, 104.0);
                    }
                    ui.text("Flick").font_bold().text_size(28.0);
                    ui.text(tr("轻量 Windows 任务管理器")).text_sm().muted();
                    ui.text(format_args!("v{}", env!("CARGO_PKG_VERSION")))
                        .text_sm()
                        .muted();
                });
                ui.column()
                    .w(460.0)
                    .p(14.0)
                    .gap(10.0)
                    .bg(surface)
                    .bordered()
                    .rounded(10.0)
                    .children(|ui| {
                        let source = tr("开源地址");
                        self.about_link_row(ui, &source, REPO_URL, REPO_URL);
                        let license = tr("开源协议");
                        self.about_link_row(ui, &license, "Apache License 2.0", LICENSE_URL);
                        let website = tr("官网");
                        self.about_link_row(ui, &website, WEBSITE_URL, WEBSITE_URL);
                    });
                ui.text(tr("图标基于 winc App Logo 修改，遵循 Apache-2.0 许可"))
                    .text_sm()
                    .muted();
                ui.spacer();
                ui.spacer();
            });
    }

    fn about_link_row(&mut self, ui: &mut Ui<'_>, label: &str, value: &str, url: &str) {
        ui.row().w_fill().items_center().children(|ui| {
            ui.text(label).text_sm().muted();
            ui.spacer();
            if ui.button(value).ghost().small().clicked() {
                if let Err(e) = sys::ops::open_url(url) {
                    self.notice = Some((e, false));
                }
            }
        });
    }

    fn shortcut_row(&mut self, ui: &mut Ui<'_>, action: ActionId) {
        let recording = self.recording_shortcut == Some(action);
        let binding = self.shortcuts.get(action);
        ui.row().w_fill().items_center().gap(8.0).children(|ui| {
            ui.text(tr(action.label()));
            ui.spacer();
            let label = if recording {
                tr("请按快捷键…").into_owned()
            } else {
                self.shortcut_text(action)
            };
            let button = ui.button(label).small().w(150.0);
            let button = if recording {
                button.primary()
            } else {
                button.outline()
            };
            if button.clicked() {
                self.recording_shortcut = if recording { None } else { Some(action) };
                ui.request_repaint();
            }
            let is_default = binding == Some(action.default_shortcut());
            if ui
                .button(tr("默认"))
                .ghost()
                .small()
                .disabled(is_default)
                .tooltip(tr("恢复此项默认快捷键"))
                .clicked()
            {
                self.shortcuts.reset_one(action);
                self.recording_shortcut = None;
                save_settings(self.prefs());
                self.notice = Some((format!("已恢复“{}”的默认快捷键", action.label()), true));
            }
        });
    }

    fn details_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        let col_name = tr("名称");
        let col_status = tr("状态");
        let col_user = tr("用户名");
        let col_memory = tr("内存");
        let col_desc = tr("描述");
        let columns = [
            TableColumn::new(&col_name).w_fill().sortable(),
            TableColumn::new(&col_status).w(88.0).sortable(),
            TableColumn::new("PID").w(68.0).align(Align::End).sortable(),
            TableColumn::new(&col_user).w(100.0).sortable(),
            TableColumn::new("CPU").w(72.0).align(Align::End).sortable(),
            TableColumn::new(&col_memory)
                .w(100.0)
                .align(Align::End)
                .sortable(),
            TableColumn::new(&col_desc).w(220.0).sortable(),
        ];
        if self.detail_order.is_empty() {
            ui.empty(tr("没有匹配的进程"));
            return;
        }

        let mut sort = self.detail_sort;
        let mut selected_row = self.detail_selected_row;
        let mut ctx_action = 0u8;
        let response = {
            let order = &self.detail_order;
            let icons = &self.icons;
            let table = ui
                .table(&columns, order.len())
                .h_fill()
                .row_height(28.0)
                .selected(&mut selected_row)
                .sort(&mut sort);
            table.show(|row, i| {
                let p = &data.processes[order[i]];
                row.cell(|ui| {
                    ui.row().gap(6.0).items_center().w_fill().children(|ui| {
                        if let Some(bitmap) = icon_of(p, icons) {
                            ui.image(bitmap).size(16, 16);
                        } else {
                            ui.icon(proc_icon(&p.name));
                        }
                        ui.text(&p.name).truncate();
                    });
                });
                row.text(tr(p.status.label())).text_sm();
                row.text(format_args!("{}", p.pid)).text_sm().mono();
                let user = if p.user.is_empty() {
                    "—"
                } else {
                    p.user.as_str()
                };
                row.text(user).text_sm().muted();
                row.text(format_args!("{:.1}%", p.cpu_percent)).text_sm();
                row.text(format_args!("{:.1} MB", mb(p.memory))).text_sm();
                let desc = if p.path.is_empty() {
                    p.name.as_str()
                } else {
                    p.path.as_str()
                };
                row.text(desc).text_sm().muted();
            })
        };

        if selected_row != self.detail_selected_row {
            self.detail_selected_row = selected_row;
            match selected_row.and_then(|ri| self.detail_order.get(ri)) {
                Some(&pi) => {
                    let p = &data.processes[pi];
                    self.sel_identity = Some(RowIdentity::Proc {
                        pid: p.pid,
                        create_time: p.create_time,
                    });
                    self.selected_pid = Some(p.pid);
                }
                None => {
                    self.sel_identity = None;
                    self.selected_pid = None;
                }
            }
            self.proc_selected_row = None;
            self.needs_proc_order = true;
        }

        ui.context_menu(&response.response()).children(|ui| {
            let has_proc = self.selected_pid.is_some();
            let has_file_path = has_proc && self.selected_file_path(data).is_some();
            if ui
                .menu_item(tr("切换到此进程"))
                .disabled(!has_proc)
                .clicked()
            {
                ctx_action = 1;
            }
            if ui
                .menu_item(tr("打开文件位置"))
                .disabled(!has_file_path)
                .clicked()
            {
                ctx_action = 4;
            }
            ui.menu_separator();
            if ui.menu_item(tr("结束任务")).disabled(!has_proc).clicked() {
                ctx_action = 2;
            }
            if ui.menu_item(tr("结束进程树")).disabled(!has_proc).clicked() {
                ctx_action = 3;
            }
        });
        if self.detail_sort != sort {
            self.detail_sort = sort;
            self.needs_detail_order = true;
        }
        if ctx_action != 0 {
            self.handle_ctx_action(ui, data, ctx_action);
        }
    }

    fn handle_ctx_action(&mut self, ui: &mut Ui<'_>, data: &Snapshot, action: u8) {
        match action {
            1 => {
                let Some(pid) = self.selected_pid else {
                    return;
                };
                match sys::ops::switch_to(pid) {
                    Ok(()) => self.notice = Some((format!("已切换到 PID {pid}"), true)),
                    Err(e) => self.notice = Some((e, false)),
                }
            }
            2 | 3 => {
                if let Some(confirm) = self.kill_action(action == 3) {
                    self.pending_confirm = Some(confirm);
                    ui.open_dialog("confirm");
                }
            }
            4 => {
                if let Some(path) = self.selected_file_path(data) {
                    if let Err(e) = sys::ops::open_file_location(path) {
                        self.notice = Some((e, false));
                    }
                }
            }
            _ => {}
        }
    }

    fn services_page(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        if data.services.is_empty() {
            ui.empty(tr("没有读取到服务列表。"));
            return;
        }
        if self.services_view.is_empty() {
            ui.empty(tr("没有匹配的服务"));
            return;
        }
        let col_name = tr("名称");
        let col_service = tr("服务名");
        let col_status = tr("状态");
        let col_start_type = tr("启动类型");
        let columns = [
            TableColumn::new(&col_name).w_fill(),
            TableColumn::new(&col_service).w(190.0),
            TableColumn::new("PID").w(70.0).align(Align::End),
            TableColumn::new(&col_status).w(90.0),
            TableColumn::new(&col_start_type).w(86.0),
        ];
        let services = &data.services;
        let view = &self.services_view;
        ui.table(&columns, view.len())
            .h_fill()
            .row_height(30.0)
            .show(|row, i| {
                let s = &services[view[i]];
                row.text(&s.name).text_sm();
                row.text(&s.service_name).text_sm().muted();
                match s.pid {
                    Some(pid) => row.text(format_args!("{pid}")).text_sm(),
                    None => row.text("—").text_sm().muted(),
                };
                row.text(if s.running {
                    tr("正在运行")
                } else {
                    tr("已停止")
                })
                .text_sm();
                row.text(tr_fmt(&s.start_type)).text_sm().muted();
            });
    }

    // -----------------------------------------------------------------------
    // Process tables
    // -----------------------------------------------------------------------

    fn process_table(&mut self, ui: &mut Ui<'_>, data: &Snapshot, mode: TableMode) {
        if self.proc_rows.is_empty() {
            ui.empty(tr("没有匹配的进程"));
            return;
        }
        let col_name = tr("名称");
        let col_status = tr("状态");
        let col_memory = tr("内存");
        let col_threads = tr("线程");
        let col_user = tr_user_column();
        if mode == TableMode::ProcessesCompact {
            let columns = [
                TableColumn::new(&col_name).w_fill().sortable(),
                TableColumn::new("PID").w(68.0).align(Align::End).sortable(),
                TableColumn::new("CPU").w(72.0).align(Align::End).sortable(),
                TableColumn::new(&col_memory)
                    .w(100.0)
                    .align(Align::End)
                    .sortable(),
                TableColumn::new(&col_user).w(100.0).sortable(),
            ];
            self.render_process_table(ui, data, mode, &columns, 26.0);
        } else {
            let columns = [
                TableColumn::new(&col_name).w_fill().sortable(),
                TableColumn::new(&col_status).w(88.0).sortable(),
                TableColumn::new("PID").w(68.0).align(Align::End).sortable(),
                TableColumn::new("CPU").w(72.0).align(Align::End).sortable(),
                TableColumn::new(&col_memory)
                    .w(100.0)
                    .align(Align::End)
                    .sortable(),
                TableColumn::new(&col_threads)
                    .w(76.0)
                    .align(Align::End)
                    .sortable(),
                TableColumn::new(&col_user).w(100.0).sortable(),
            ];
            self.render_process_table(ui, data, mode, &columns, 30.0);
        }
    }

    fn render_process_table(
        &mut self,
        ui: &mut Ui<'_>,
        data: &Snapshot,
        mode: TableMode,
        columns: &[TableColumn<'_>],
        row_height: f32,
    ) {
        let compact = mode == TableMode::ProcessesCompact;
        let mut sort = self.proc_sort;
        let mut selected_row = self.proc_selected_row;
        let mut toggle_group: Option<usize> = None;
        let mut ctx_action = 0u8;

        let response = {
            let rows = &self.proc_rows;
            let groups = &self.proc_groups;
            let icons = &self.icons;
            let table = ui
                .table(columns, rows.len())
                .h_fill()
                .row_height(row_height)
                .selected(&mut selected_row)
                .sort(&mut sort);
            table.show(|row, i| {
                let rd = display_for_row(&rows[i], groups, data, icons);
                row.cell(|ui| {
                    let chevron_w = ui.theme().control_height_sm;
                    let icon_w = 16.0;
                    let gap = 6.0;
                    ui.row().gap(gap).items_center().w_fill().children(|ui| {
                        if let Some(count) = rd.count {
                            let chevron = if rd.expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            };
                            if ui
                                .button(tr("展开或折叠"))
                                .icon(chevron)
                                .icon_only()
                                .ghost()
                                .small()
                                .tooltip(tr("展开或折叠"))
                                .clicked()
                            {
                                toggle_group = rd.group_index;
                            }
                            if let Some(bitmap) = rd.icon_bitmap {
                                ui.image(bitmap).size(16, 16);
                            } else {
                                ui.icon(rd.icon_fallback).size(icon_w);
                            }
                            ui.text(format_args!("{} ({count})", rd.name)).truncate();
                        } else {
                            let leading_w = if rd.indent {
                                chevron_w + icon_w + gap
                            } else {
                                chevron_w
                            };
                            ui.row().w(leading_w);
                            if let Some(bitmap) = rd.icon_bitmap {
                                ui.image(bitmap).size(16, 16);
                            } else {
                                ui.icon(rd.icon_fallback).size(icon_w);
                            }
                            ui.text(rd.name).truncate();
                        }
                    });
                });
                if compact {
                    match rd.pid {
                        Some(pid) => row.text(format_args!("{pid}")).text_sm().mono(),
                        None => row.text("—").text_sm().muted(),
                    };
                    row.text(format_args!("{:.1}%", rd.cpu)).text_sm();
                    row.text(format_args!("{:.1} MB", mb(rd.mem))).text_sm();
                    let user = if rd.user.is_empty() { "—" } else { rd.user };
                    if user == "多用户" {
                        row.text(tr("多用户")).text_sm().muted();
                    } else {
                        row.text(user).text_sm().muted();
                    }
                } else {
                    row.text(tr(rd.status)).text_sm();
                    match rd.pid {
                        Some(pid) => row.text(format_args!("{pid}")).text_sm().mono(),
                        None => row.text("—").text_sm().muted(),
                    };
                    row.text(format_args!("{:.1}%", rd.cpu)).text_sm();
                    row.text(format_args!("{:.1} MB", mb(rd.mem))).text_sm();
                    row.text(format_args!("{}", rd.threads)).text_sm();
                    let user = if rd.user.is_empty() { "—" } else { rd.user };
                    if user == "多用户" {
                        row.text(tr("多用户")).text_sm().muted();
                    } else {
                        row.text(user).text_sm().muted();
                    }
                }
            })
        };

        // A click, right-click, or arrow key inside the table changes selected_row.
        // Sync before building the context menu so `.disabled(...)` reflects the
        // row that was just right-clicked on the very first frame.
        // Track the identity (PID + creation time, or group name) separately;
        // the stored row index is what keeps the viewport stable on refresh.
        if selected_row != self.proc_selected_row {
            self.proc_selected_row = selected_row;
            let (identity, pid) = match selected_row.and_then(|ri| self.proc_rows.get(ri)) {
                Some(row) => (
                    row_identity(row, &self.proc_groups, data),
                    row_pid(row, data),
                ),
                None => (None, None),
            };
            self.sel_identity = identity;
            self.selected_pid = pid;
            self.detail_selected_row = None;
            self.needs_detail_order = true;
        }

        ui.context_menu(&response.response()).children(|ui| {
            let has_proc = self.selected_pid.is_some();
            let has_file_path = self.selected_file_path(data).is_some();
            let has_kill_target = self.has_kill_target();
            if ui
                .menu_item(tr("切换到此进程"))
                .disabled(!has_proc)
                .clicked()
            {
                ctx_action = 1;
            }
            if ui
                .menu_item(tr("打开文件位置"))
                .disabled(!has_file_path)
                .clicked()
            {
                ctx_action = 4;
            }
            ui.menu_separator();
            if ui
                .menu_item(tr("结束任务"))
                .disabled(!has_kill_target)
                .clicked()
            {
                ctx_action = 2;
            }
            if ui
                .menu_item(tr("结束进程树"))
                .disabled(!has_kill_target)
                .clicked()
            {
                ctx_action = 3;
            }
        });
        if let Some(gi) = toggle_group {
            if let Some(g) = self.proc_groups.get(gi) {
                let key = g.key.clone();
                if !self.expanded_groups.remove(&key) {
                    self.expanded_groups.insert(key);
                }
                self.needs_proc_order = true;
            }
        }
        if self.proc_sort != sort {
            self.proc_sort = sort;
            self.needs_proc_order = true;
        }
        if ctx_action != 0 {
            self.handle_ctx_action(ui, data, ctx_action);
        }
    }

    // -----------------------------------------------------------------------
    // Dialogs
    // -----------------------------------------------------------------------

    fn dialogs(&mut self, ui: &mut Ui<'_>, data: &Snapshot) {
        if std::mem::take(&mut self.request_quit_confirm) {
            ui.close_dialog("new-task");
            ui.close_dialog("about");
            self.pending_confirm = Some(ConfirmAction::Quit);
            ui.open_dialog("confirm");
        }

        let mut submit = false;
        ui.dialog("new-task").title(tr("新建任务")).children(|ui| {
            ui.text(tr(
                "Windows 将根据你输入的名称，打开相应的程序、文件夹、文档或 Internet 资源。",
            ))
            .text_sm()
            .muted();
            ui.text(tr("打开："));
            ui.text_input(&mut self.task_input)
                .placeholder(tr("例如：notepad.exe 或 C:\\Windows\\System32\\cmd.exe"));
            ui.checkbox(&mut self.task_elevated, tr("以管理员权限创建此任务"));
            ui.row().w_fill().gap(8.0).children(|ui| {
                ui.spacer();
                if ui.button(tr("取消")).clicked() {
                    ui.close_dialog("new-task");
                }
                if ui
                    .button(tr("确定"))
                    .primary()
                    .disabled(self.task_input.trim().is_empty())
                    .clicked()
                {
                    submit = true;
                }
            });
        });
        if submit {
            ui.close_dialog("new-task");
            let raw = self.task_input.trim().to_string();
            match sys::ops::run_task(&raw, self.task_elevated) {
                Ok(()) => {
                    self.notice = Some((format!("已启动：{raw}"), true));
                    self.request_refresh();
                }
                Err(e) => self.notice = Some((e, false)),
            }
        }

        if let Some(ref action) = self.pending_confirm {
            let (title, desc, confirm_label): (String, String, &'static str) = match action {
                &ConfirmAction::Kill { pid, tree } => {
                    let name = data
                        .processes
                        .iter()
                        .find(|p| p.pid == pid)
                        .map(|p| p.name.as_str())
                        .unwrap_or("进程");
                    let desc = if tree {
                        format!(
                            "确定要结束 “{name}” (PID {pid}) 及其全部子进程吗？未保存的数据可能会丢失。"
                        )
                    } else {
                        format!("确定要结束 “{name}” (PID {pid}) 吗？未保存的数据可能会丢失。")
                    };
                    (
                        if tree {
                            "结束进程树"
                        } else {
                            "结束任务"
                        }
                        .to_string(),
                        desc,
                        if tree {
                            "结束进程树"
                        } else {
                            "结束进程"
                        },
                    )
                }
                ConfirmAction::KillGroup { key, tree } => {
                    let mut name = key.as_str();
                    let mut count = 0usize;
                    for p in &data.processes {
                        if same_group_key(&p.name, key) {
                            if count == 0 {
                                name = p.name.as_str();
                            }
                            count += 1;
                        }
                    }
                    let desc = if count == 0 {
                        format!("“{name}” 组当前已无运行中的进程。")
                    } else if *tree {
                        format!(
                            "确定要结束 “{name}” 组的全部 {count} 个进程及其子进程吗？未保存的数据可能会丢失。"
                        )
                    } else {
                        format!(
                            "确定要结束 “{name}” 组的全部 {count} 个进程吗？未保存的数据可能会丢失。"
                        )
                    };
                    (
                        if *tree {
                            "结束进程树"
                        } else {
                            "结束任务"
                        }
                        .to_string(),
                        desc,
                        if *tree {
                            "结束进程树"
                        } else {
                            "结束进程"
                        },
                    )
                }
                ConfirmAction::Quit => (
                    "退出 Flick".to_string(),
                    "确定要退出 Flick 吗？".to_string(),
                    "退出",
                ),
                ConfirmAction::Shutdown => (
                    "关机".to_string(),
                    "确定要关闭计算机吗？未保存的工作可能会丢失。".to_string(),
                    "关机",
                ),
                ConfirmAction::Logoff => (
                    "注销".to_string(),
                    "确定要注销当前用户吗？未保存的工作可能会丢失。".to_string(),
                    "注销",
                ),
            };

            let title = tr_fmt(title);
            let desc = tr_fmt(desc);
            let confirm_label = tr(confirm_label);
            let confirmed = ui
                .alert_dialog("confirm", title)
                .description(desc)
                .confirm(confirm_label)
                .cancel(tr("取消"))
                .danger()
                .confirmed();
            if confirmed {
                if let Some(action) = self.pending_confirm.take() {
                    self.execute_confirm(ui, action, data);
                }
            }
        }

        ui.dialog("about")
            .title(tr("关于 Flick"))
            .children(|ui| {
                ui.text("Flick").font_bold().text_size(20.0);
                ui.text(tr("轻量 Windows 任务管理器"))
                    .text_sm()
                    .muted();
                ui.text(tr("Rust + CPUI · CPU 渲染 · 无 GPU 依赖"))
                    .text_sm()
                    .muted();
                ui.text(format_args!("v{}", env!("CARGO_PKG_VERSION")))
                    .text_sm()
                    .muted();
                ui.text(tr(
                    "进程、性能、用户、详细信息、服务与应用历史来自本机实时采集；",
                ))
                .text_sm()
                .muted();
                ui.text(tr("启动应用为只读展示。应用历史只统计本次运行期间。"))
                    .text_sm()
                    .muted();
                ui.row().w_fill().children(|ui| {
                    ui.spacer();
                    if ui.button(tr("确定")).primary().clicked() {
                        ui.close_dialog("about");
                    }
                });
            });
    }

    fn execute_confirm(&mut self, ui: &mut Ui<'_>, action: ConfirmAction, data: &Snapshot) {
        match action {
            ConfirmAction::Kill { pid, tree } => {
                let result = if tree {
                    sys::ops::terminate_tree(pid).map(|_| ())
                } else {
                    sys::ops::terminate(pid)
                };
                match result {
                    Ok(()) => {
                        self.notice = Some((format!("已结束 PID {pid}"), true));
                        if self.selected_pid == Some(pid) {
                            self.selected_pid = None;
                        }
                        self.request_refresh();
                    }
                    Err(e) => self.notice = Some((e, false)),
                }
            }
            ConfirmAction::KillGroup { key, tree } => {
                let pids: Vec<u32> = data
                    .processes
                    .iter()
                    .filter(|p| same_group_key(&p.name, &key))
                    .map(|p| p.pid)
                    .collect();
                if pids.is_empty() {
                    self.notice = Some(("该进程组已退出".to_string(), true));
                    self.clear_selection();
                    self.request_refresh();
                    return;
                }
                match sys::ops::terminate_group(&pids, tree) {
                    Ok(out) if out.failed == 0 => {
                        self.notice = Some((format!("已结束 {} 个进程", out.killed), true));
                        if matches!(&self.sel_identity, Some(RowIdentity::Group(k)) if k == &key) {
                            self.clear_selection();
                        }
                        self.request_refresh();
                    }
                    Ok(out) => {
                        self.notice = Some((
                            format!("已结束 {} 个进程，{} 个失败", out.killed, out.failed),
                            false,
                        ));
                        self.request_refresh();
                    }
                    Err(e) => {
                        self.notice = Some((e, false));
                    }
                }
            }
            ConfirmAction::Quit => {
                self.quit_confirmed = true;
                ui.quit();
            }
            ConfirmAction::Shutdown => {
                if let Err(e) = sys::ops::shutdown() {
                    self.notice = Some((e, false));
                }
            }
            ConfirmAction::Logoff => {
                if let Err(e) = sys::ops::logoff() {
                    self.notice = Some((e, false));
                }
            }
        }
    }
}

impl Default for TaskManagerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for TaskManagerApp {
    fn update(&mut self, app: &mut AppControl<'_>) {
        // `run()` quits by default when the last window closes, but overriding
        // `update` replaces that default: quit explicitly once the window is
        // gone, otherwise the custom title bar's close button would leave a
        // headless process running in the background.
        if app.windows().is_empty() {
            app.quit();
            return;
        }
        self.ensure_started(app);
        let generation = self.shared.generation.load(AtomicOrdering::Acquire);
        if generation != self.last_gen {
            let first = self.last_gen == 0;
            self.last_gen = generation;
            self.on_snapshot(first);
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        if self.quit_confirmed || !self.confirm_exit {
            return true;
        }
        self.request_quit_confirm = true;
        false
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.ui_frame(ui);
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

fn refresh_text(ms: u64) -> &'static str {
    match ms {
        500 => "0.5 秒",
        1000 => "1 秒",
        2000 => "2 秒",
        5000 => "5 秒",
        10000 => "10 秒",
        _ => "1 秒",
    }
}

/// Decode one of the embedded 128×128 Flick app icons on demand.
fn icon_bitmap(style: IconStyle) -> Option<Bitmap> {
    let bytes: &[u8] = match style {
        IconStyle::Black => include_bytes!("assets/icon_black_128.png").as_slice(),
        IconStyle::White => include_bytes!("assets/icon_white_128.png").as_slice(),
    };
    Bitmap::from_png(bytes).ok()
}

/// Window/taskbar icon for the persisted icon style, applied before the app starts.
pub fn initial_window_icon() -> Option<Bitmap> {
    icon_bitmap(load_settings().icon_style)
}

// ---------------------------------------------------------------------------
// Persisted settings: refresh interval, appearance and performance sections
// Stored as a tiny key=value file under %APPDATA%\FlickTaskManager.
// ---------------------------------------------------------------------------

const REFRESH_CHOICES: [u64; 5] = [500, 1000, 2000, 5000, 10_000];

#[derive(Clone, Copy)]
struct Prefs {
    refresh_ms: u64,
    appearance: Appearance,
    language: Language,
    icon_style: IconStyle,
    shortcuts: ShortcutBindings,
    show_cpu: bool,
    show_memory: bool,
    show_disk: bool,
    show_gpu: bool,
    show_net: bool,
    confirm_exit: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            refresh_ms: 1000,
            appearance: Appearance::System,
            language: Language::Simplified,
            icon_style: IconStyle::Black,
            shortcuts: ShortcutBindings::default(),
            show_cpu: true,
            show_memory: true,
            show_disk: true,
            show_gpu: true,
            show_net: true,
            confirm_exit: false,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("LOCALAPPDATA"))?;
    Some(
        PathBuf::from(base)
            .join("FlickTaskManager")
            .join("settings.txt"),
    )
}

fn appearance_key(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
        _ => "system",
    }
}

fn load_settings() -> Prefs {
    let mut prefs = Prefs::default();
    let Some(path) = settings_path() else {
        return prefs;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return prefs;
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "refresh_ms" => {
                if let Ok(ms) = value.parse::<u64>() {
                    if REFRESH_CHOICES.contains(&ms) {
                        prefs.refresh_ms = ms;
                    }
                }
            }
            "appearance" => {
                prefs.appearance = match value {
                    "light" => Appearance::Light,
                    "dark" => Appearance::Dark,
                    _ => Appearance::System,
                };
            }
            "language" => {
                prefs.language = match value {
                    "zh_tw" => Language::Traditional,
                    "en_us" => Language::English,
                    _ => Language::Simplified,
                };
            }
            "icon" => prefs.icon_style = IconStyle::from_key(value),
            "perf_cpu" => prefs.show_cpu = value != "0",
            "perf_memory" => prefs.show_memory = value != "0",
            "perf_disk" => prefs.show_disk = value != "0",
            "perf_gpu" => prefs.show_gpu = value != "0",
            "perf_net" => prefs.show_net = value != "0",
            "confirm_exit" => prefs.confirm_exit = value != "0",
            _ => {
                if let Some(id) = key.trim().strip_prefix("shortcut.") {
                    if let Some(action) = ActionId::ALL.into_iter().find(|a| a.id() == id) {
                        prefs.shortcuts.set_serialized(action, value);
                    }
                }
            }
        }
    }
    prefs.shortcuts.normalize();
    prefs
}

fn save_settings(prefs: Prefs) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut body = format!(
        "refresh_ms={}\nappearance={}\nlanguage={}\nicon={}\nperf_cpu={}\nperf_memory={}\nperf_disk={}\nperf_gpu={}\nperf_net={}\nconfirm_exit={}\n",
        prefs.refresh_ms,
        appearance_key(prefs.appearance),
        prefs.language.key(),
        prefs.icon_style.key(),
        prefs.show_cpu as u8,
        prefs.show_memory as u8,
        prefs.show_disk as u8,
        prefs.show_gpu as u8,
        prefs.show_net as u8,
        prefs.confirm_exit as u8,
    );
    for action in ActionId::ALL {
        let value = prefs
            .shortcuts
            .get(action)
            .and_then(Shortcut::to_text)
            .unwrap_or_else(|| "none".to_string());
        body.push_str(&format!("shortcut.{}={value}\n", action.id()));
    }
    let _ = std::fs::write(path, body);
}

/// One entry of a search-filtered process summary on the 进程 page.
struct ProcSummary {
    count: usize,
    cpu: f32,
    memory: u64,
}

fn pct_of(value: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (value as f64 / total as f64 * 100.0) as f32
    }
}

fn mem_percent(data: &Snapshot) -> f32 {
    if data.memory_total == 0 {
        0.0
    } else {
        (data.memory_used as f64 / data.memory_total as f64 * 100.0) as f32
    }
}

fn same_group_key(proc_name: &str, group_key: &str) -> bool {
    if proc_name.is_ascii() && group_key.is_ascii() {
        proc_name.eq_ignore_ascii_case(group_key)
    } else {
        proc_name.to_lowercase() == group_key
    }
}

fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
    } else {
        hay.to_lowercase().contains(&needle.to_lowercase())
    }
}

fn sort_key(mode: TableMode, column: usize) -> SortKey {
    match (mode, column) {
        // 进程 · 详细列表: 名称 状态 PID CPU 内存 线程 用户
        (TableMode::ProcessesDetailed, 0) => SortKey::Name,
        (TableMode::ProcessesDetailed, 1) => SortKey::Status,
        (TableMode::ProcessesDetailed, 2) => SortKey::Pid,
        (TableMode::ProcessesDetailed, 3) => SortKey::Cpu,
        (TableMode::ProcessesDetailed, 4) => SortKey::Mem,
        (TableMode::ProcessesDetailed, 5) => SortKey::Threads,
        (TableMode::ProcessesDetailed, 6) => SortKey::User,
        // 进程 · 小图标: 名称 PID CPU 内存 用户
        (TableMode::ProcessesCompact, 0) => SortKey::Name,
        (TableMode::ProcessesCompact, 1) => SortKey::Pid,
        (TableMode::ProcessesCompact, 2) => SortKey::Cpu,
        (TableMode::ProcessesCompact, 3) => SortKey::Mem,
        (TableMode::ProcessesCompact, 4) => SortKey::User,
        // 详细信息: 名称 状态 PID 用户名 CPU 内存 描述
        (TableMode::Details, 0) => SortKey::Name,
        (TableMode::Details, 1) => SortKey::Status,
        (TableMode::Details, 2) => SortKey::Pid,
        (TableMode::Details, 3) => SortKey::User,
        (TableMode::Details, 4) => SortKey::Cpu,
        (TableMode::Details, 5) => SortKey::Mem,
        (TableMode::Details, 6) => SortKey::Description,
        _ => SortKey::Cpu,
    }
}

fn icon_key(p: &ProcessInfo) -> &str {
    if p.path.is_empty() { &p.name } else { &p.path }
}

fn icon_of<'a>(p: &ProcessInfo, icons: &'a HashMap<String, Option<Bitmap>>) -> Option<&'a Bitmap> {
    icons.get(icon_key(p)).and_then(|entry| entry.as_ref())
}

fn row_group(row: &ProcRow) -> Option<usize> {
    match row {
        ProcRow::Group { group, .. } | ProcRow::Child { group, .. } => Some(*group),
        ProcRow::Single { .. } => None,
    }
}

fn row_matches_identity(
    row: &ProcRow,
    identity: &RowIdentity,
    groups: &[GroupView],
    data: &Snapshot,
) -> bool {
    match row {
        ProcRow::Group { group, .. } => match identity {
            RowIdentity::Group(key) => key == &groups[*group].key,
            RowIdentity::Proc { .. } => false,
        },
        ProcRow::Child { proc_index, .. } | ProcRow::Single { proc_index } => {
            let p = &data.processes[*proc_index];
            matches!(
                identity,
                RowIdentity::Proc { pid, create_time }
                    if *pid == p.pid && *create_time == p.create_time
            )
        }
    }
}

fn row_identity(row: &ProcRow, groups: &[GroupView], data: &Snapshot) -> Option<RowIdentity> {
    match row {
        ProcRow::Group { group, .. } => Some(RowIdentity::Group(groups[*group].key.clone())),
        ProcRow::Child { proc_index, .. } | ProcRow::Single { proc_index } => {
            let p = &data.processes[*proc_index];
            Some(RowIdentity::Proc {
                pid: p.pid,
                create_time: p.create_time,
            })
        }
    }
}

fn row_pid(row: &ProcRow, data: &Snapshot) -> Option<u32> {
    match row {
        ProcRow::Child { proc_index, .. } | ProcRow::Single { proc_index } => {
            Some(data.processes[*proc_index].pid)
        }
        ProcRow::Group { .. } => None,
    }
}

fn cmp_group(key: SortKey, a: &GroupView, b: &GroupView) -> Ordering {
    match key {
        SortKey::Name | SortKey::Description => a.key.cmp(&b.key),
        SortKey::Status => a.status.label().cmp(b.status.label()),
        SortKey::Pid => a.first_pid.cmp(&b.first_pid),
        SortKey::Cpu => a.cpu.total_cmp(&b.cpu),
        SortKey::Mem => a.memory.cmp(&b.memory),
        SortKey::Threads => a.threads.cmp(&b.threads),
        SortKey::User => a.user.cmp(&b.user),
    }
}

fn display_for_row<'a>(
    row: &ProcRow,
    groups: &'a [GroupView],
    data: &'a Snapshot,
    icons: &'a HashMap<String, Option<Bitmap>>,
) -> RowDisplay<'a> {
    match *row {
        ProcRow::Group { group, collapsed } => {
            let g = &groups[group];
            let p = &data.processes[g.first];
            RowDisplay {
                icon_bitmap: icon_of(p, icons),
                icon_fallback: proc_icon(&g.name),
                name: &g.name,
                count: Some(g.count),
                group_index: Some(group),
                expanded: !collapsed,
                indent: false,
                status: g.status.label(),
                pid: None,
                cpu: g.cpu,
                mem: g.memory,
                threads: g.threads,
                user: &g.user,
            }
        }
        ProcRow::Child { group, proc_index } => {
            let p = &data.processes[proc_index];
            RowDisplay {
                icon_bitmap: icon_of(p, icons),
                icon_fallback: proc_icon(&p.name),
                name: &p.name,
                count: None,
                group_index: Some(group),
                expanded: true,
                indent: true,
                status: p.status.label(),
                pid: Some(p.pid),
                cpu: p.cpu_percent,
                mem: p.memory,
                threads: p.threads,
                user: &p.user,
            }
        }
        ProcRow::Single { proc_index } => {
            let p = &data.processes[proc_index];
            RowDisplay {
                icon_bitmap: icon_of(p, icons),
                icon_fallback: proc_icon(&p.name),
                name: &p.name,
                count: None,
                group_index: None,
                expanded: false,
                indent: false,
                status: p.status.label(),
                pid: Some(p.pid),
                cpu: p.cpu_percent,
                mem: p.memory,
                threads: p.threads,
                user: &p.user,
            }
        }
    }
}

fn cmp_key(key: SortKey, a: &ProcessInfo, b: &ProcessInfo) -> Ordering {
    match key {
        SortKey::Name => a.name.cmp(&b.name),
        SortKey::Status => a.status.label().cmp(b.status.label()),
        SortKey::Pid => a.pid.cmp(&b.pid),
        SortKey::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
        SortKey::Mem => a.memory.cmp(&b.memory),
        SortKey::Threads => a.threads.cmp(&b.threads),
        SortKey::User => a.user.cmp(&b.user),
        SortKey::Description => a.path.cmp(&b.path),
    }
}

fn rebuild_order(
    data: &Snapshot,
    filter: &str,
    mode: TableMode,
    sort: Option<Sort>,
    out: &mut Vec<usize>,
) {
    out.clear();
    let query = filter.trim();
    if query.is_empty() {
        out.extend(0..data.processes.len());
    } else {
        let pid_query: Option<u32> = query.parse().ok();
        for (i, p) in data.processes.iter().enumerate() {
            let name_match = contains_ci(&p.name, query);
            let user_match = !p.user.is_empty() && contains_ci(&p.user, query);
            let pid_match = pid_query == Some(p.pid);
            if name_match || user_match || pid_match {
                out.push(i);
            }
        }
    }
    if let Some(sort) = sort {
        let key = sort_key(mode, sort.column);
        out.sort_by(|&a, &b| sort.order(cmp_key(key, &data.processes[a], &data.processes[b])));
    }
}

fn proc_icon(name: &str) -> IconName {
    if name.eq_ignore_ascii_case("explorer.exe") {
        IconName::Folder
    } else if name.eq_ignore_ascii_case("msedge.exe")
        || name.eq_ignore_ascii_case("chrome.exe")
        || name.eq_ignore_ascii_case("firefox.exe")
        || name.eq_ignore_ascii_case("msedgewebview2.exe")
    {
        IconName::Globe
    } else if name.eq_ignore_ascii_case("wechat.exe") || name.eq_ignore_ascii_case("qq.exe") {
        IconName::MessageCircle
    } else if name.eq_ignore_ascii_case("code.exe")
        || name.eq_ignore_ascii_case("windowsterminal.exe")
        || name.eq_ignore_ascii_case("cmd.exe")
        || name.eq_ignore_ascii_case("powershell.exe")
        || name.eq_ignore_ascii_case("windowspowershell\\v1.0\\powershell.exe")
    {
        IconName::Terminal
    } else if name.eq_ignore_ascii_case("svchost.exe")
        || name.eq_ignore_ascii_case("services.exe")
        || name.eq_ignore_ascii_case("lsass.exe")
        || name.eq_ignore_ascii_case("taskmgr.exe")
    {
        IconName::Gear
    } else if name.eq_ignore_ascii_case("msmpeng.exe")
        || name.eq_ignore_ascii_case("securityhealthservice.exe")
    {
        IconName::Shield
    } else if name.eq_ignore_ascii_case("system")
        || name.eq_ignore_ascii_case("[system process]")
        || name.eq_ignore_ascii_case("registry")
        || name.eq_ignore_ascii_case("memory compression")
    {
        IconName::Cpu
    } else {
        IconName::FloatingWindow
    }
}
