//! English translations for the application-owned interface text.
//!
//! `exact` maps static Simplified Chinese source strings. `convert` also
//! recognizes formatted messages: templates use `{}` where the rendered
//! Chinese string carries an argument, and the English side may refer to
//! arguments by index (`{0}`, `{1}`, ...) or sequentially (`{}`).

/// Static strings and rendered messages without arguments.
pub(crate) fn exact(input: &str) -> Option<&'static str> {
    Some(match input {
        // --- pages, labels, headings -------------------------------------
        "任务管理器" => "Task Manager",
        "任务管理器 · 原型实现" => "Task Manager · prototype",
        "进程" => "Processes",
        "性能" => "Performance",
        "应用历史记录" => "App history",
        "启动应用" => "Startup apps",
        "用户" => "Users",
        "详细信息" => "Details",
        "服务" => "Services",
        "设置" => "Settings",
        "内存" => "Memory",
        "磁盘" => "Disk",
        "网络" => "Network",
        "显卡" => "Graphics card",
        "网络适配器" => "Network adapter",
        "所有进程" => "All processes",
        "当前用户" => "Current user",
        "CPU 使用率" => "CPU usage",
        "内存使用率" => "Memory usage",
        "进程总数" => "Total processes",
        "逻辑处理器" => "Logical processors",
        "基准速度" => "Base speed",
        "正常运行时间" => "Uptime",
        "系统摘要" => "System summary",
        "线程" => "Threads",
        "句柄" => "Handles",
        "打开：" => "Open:",
        "资源" => "Resources",
        "名称" => "Name",
        "状态" => "Status",
        "用户名" => "User name",
        "描述" => "Description",
        "位置" => "Location",
        "命令" => "Command",
        "启动类型" => "Startup type",
        "服务名" => "Service name",
        "应用" => "App",
        "CPU 时间" => "CPU time",
        "平均内存" => "Average memory",
        "峰值内存" => "Peak memory",
        "当前进程" => "Current processes",
        "用户分组" => "User groups",
        "含受保护进程" => "Includes protected processes",
        "按进程所属账户汇总" => "Aggregated by process account",
        "当前登录用户与进程分组" => "Signed-in users and process groups",
        "管理员" => "Administrator",
        "标准用户" => "Standard user",
        "多用户" => "Multiple users",
        "进程、性能、用户、详细信息、服务与应用历史来自本机实时采集；" => {
            "Processes, performance, users, details, services and app history are sampled live from this PC;"
        }
        "启动应用为只读展示。应用历史只统计本次运行期间。" => {
            "Startup apps are read-only. App history only covers this run."
        }
        "Rust + CPUI · CPU 渲染 · 无 GPU 依赖" => "Rust + CPUI · CPU rendered · no GPU required",
        "Windows 将根据你输入的名称，打开相应的程序、文件夹、文档或 Internet 资源。" => {
            "Windows will open the program, folder, document or Internet resource you enter."
        }
        "以管理员权限创建此任务" => "Create this task with administrator privileges",
        "未检测到 GPU 性能计数器（可能没有独立显卡或运行在虚拟机中）。" => {
            "No GPU performance counters detected (no dedicated GPU or running in a VM)."
        }
        "未检测到网络适配器或网络性能计数器。" => {
            "No network adapter or network performance counters detected."
        }
        "未检测到 GPU" => "GPU not detected",
        "未检测到网络适配器" => "No network adapter detected",
        "所有物理磁盘 · 活动时间" => "All physical disks · active time",
        "未设置" => "Not set",
        "请按快捷键…" => "Press a shortcut…",

        // --- time / units ------------------------------------------------
        "0.5 秒" => "0.5 s",
        "1 秒" => "1 s",
        "2 秒" => "2 s",
        "5 秒" => "5 s",
        "10 秒" => "10 s",
        "60 秒前" => "60 s ago",
        "现在" => "Now",

        // --- title bar, menus, window ------------------------------------
        "侧栏" => "Sidebar",
        "展开侧栏" => "Expand sidebar",
        "收起侧栏" => "Collapse sidebar",
        "运行新任务" => "Run new task",
        "刷新" => "Refresh",
        "暂停" => "Pause",
        "继续" => "Resume",
        "最小化" => "Minimize",
        "最大化" => "Maximize",
        "还原" => "Restore",
        "关闭" => "Close",
        "经典菜单" => "Classic menu",
        "文件" => "File",
        "文件 / 选项 / 查看 / 关机 / 帮助 / 进程" => {
            "File / Options / View / Shut down / Help / Processes"
        }
        "选项" => "Options",
        "查看" => "View",
        "关机" => "Shut down",
        "关机…" => "Shut down…",
        "注销" => "Sign out",
        "注销…" => "Sign out…",
        "帮助" => "Help",
        "退出" => "Exit",
        "退出管理器" => "Exit Task Manager",
        "总在最前" => "Always on top",
        "小图标" => "Small icons",
        "详细列表" => "Detailed list",
        "新建任务" => "New task",
        "新建任务…" => "New task…",
        "切换到此进程" => "Switch to process",
        "打开文件位置" => "Open file location",
        "结束任务" => "End task",
        "结束进程树" => "End process tree",
        "结束进程" => "End process",
        "关于任务管理器" => "About Task Manager",

        // --- search / filters --------------------------------------------
        "搜索名称、PID 或用户" => "Search name, PID or user",
        "搜索应用名称" => "Search app name",
        "搜索启动项、位置或命令" => "Search startup item, location or command",
        "搜索用户" => "Search user",
        "搜索服务名称、服务名或状态" => "Search service name, service ID or status",
        "没有匹配的进程" => "No matching processes",
        "没有匹配的应用" => "No matching apps",
        "没有匹配的启动项" => "No matching startup items",
        "没有匹配的用户" => "No matching users",
        "没有匹配的服务" => "No matching services",
        "没有发现启动项，或读取注册表失败。" => {
            "No startup items found, or reading the registry failed."
        }
        "没有读取到服务列表。" => "Could not read the service list.",
        "正在收集应用历史…" => "Collecting app history…",
        "正在收集用户信息…" => "Collecting user information…",
        "本次运行期间的应用占用" => "App usage during this run",

        // --- status / service values -------------------------------------
        "运行中" => "Running",
        "已挂起" => "Suspended",
        "受保护" => "Protected",
        "正在运行" => "Running",
        "已停止" => "Stopped",
        "活动" => "Active",
        "自动" => "Automatic",
        "手动" => "Manual",
        "引导" => "Boot",
        "系统" => "System",
        "已启用" => "Enabled",
        "已禁用" => "Disabled",
        "注册表 · 当前用户" => "Registry · Current user",
        "注册表 · 所有用户" => "Registry · All users",
        "注册表 · 所有用户 (32 位)" => "Registry · All users (32-bit)",
        "启动文件夹 · 当前用户" => "Startup folder · Current user",
        "启动文件夹 · 所有用户" => "Startup folder · All users",

        // --- performance cards -------------------------------------------
        "利用率" => "Utilization",
        "读取" => "Read",
        "写入" => "Written",
        "发送" => "Sent",
        "接收" => "Received",
        "总容量" => "Capacity",
        "总量" => "Total",
        "可用" => "Available",
        "已用" => "Used",
        "使用中" => "In use",
        "使用率" => "Usage",
        "活动时间" => "Active time",
        "已提交" => "Committed",
        "链路速度" => "Link speed",
        "适配器" => "Adapter",
        "共享内存" => "Shared memory",
        "专用显存" => "Dedicated GPU memory",
        "全部显示" => "Show all",
        "全部取消" => "Hide all",
        "点击左侧资源卡片，选择要显示的内容（可多选）。" => {
            "Click a resource tile on the left to choose what to display (multiple allowed)."
        }
        "展开或折叠" => "Expand or collapse",

        // --- settings -----------------------------------------------------
        "语言" => "Language",
        "切换界面文字与内置控件语言，立即生效并跨会话保存" => {
            "Changes the interface and built-in control language, applied immediately and saved"
        }
        "外观" => "Appearance",
        "浅色 / 深色立即生效；跟随系统会随 Windows 主题变化" => {
            "Light / Dark apply immediately; Follow system follows the Windows theme"
        }
        "外观、语言与快捷键" => "Appearance, language and shortcuts",
        "跟随系统" => "Follow system",
        "浅色" => "Light",
        "深色" => "Dark",
        "刷新频率" => "Refresh rate",
        "控制进程与性能数据的采样间隔，修改后立即生效" => {
            "Sampling interval for process and performance data; applied immediately"
        }
        "退出前确认" => "Confirm before exit",
        "点击右上角关闭或选择“退出管理器”时先弹出确认框；默认关闭" => {
            "Ask for confirmation when closing the window or choosing Exit Task Manager; off by default"
        }
        "开启" => "On",
        "恢复默认设置" => "Restore default settings",
        "刷新频率、外观、语言、快捷键、性能页显示内容与退出确认都恢复为初始值" => {
            "Reset refresh rate, appearance, language, shortcuts, performance sections and exit confirmation to their defaults"
        }
        "恢复默认" => "Reset",
        "快捷键" => "Shortcuts",
        "点击当前快捷键后直接按新组合；Esc 取消，Delete 或 Backspace 清除" => {
            "Click a shortcut and press the new combination; Esc cancels, Delete or Backspace clears"
        }
        "恢复默认快捷键" => "Restore default shortcuts",
        "页面切换" => "Page navigation",
        "常用操作" => "Common actions",
        "默认" => "Default",
        "恢复此项默认快捷键" => "Restore the default shortcut for this action",

        // --- shortcut action labels / validation --------------------------
        "聚焦搜索框" => "Focus search",
        "立即刷新" => "Refresh now",
        "暂停 / 继续采样" => "Pause / resume sampling",
        "窗口总在最前" => "Always on top",
        "切换列表密度" => "Toggle list density",
        "显示 / 隐藏侧栏" => "Show / hide sidebar",
        "Windows 不支持 Cmd 修饰键" => "Cmd is not supported on Windows",
        "字符键仅支持英文字母、数字和半角符号" => {
            "Character keys must be ASCII letters, digits or symbols"
        }
        "字母、数字或符号键必须搭配 Ctrl 或 Alt" => {
            "Letter, digit or symbol keys need Ctrl or Alt"
        }
        "该组合键保留给文本框的复制、粘贴或撤销" => {
            "This shortcut is reserved for text editing (copy, paste, undo)"
        }
        "Esc、Enter、Tab 和空格保留给对话框与输入控件" => {
            "Esc, Enter, Tab and Space are reserved for dialogs and inputs"
        }
        "功能键以外的命名键必须搭配 Ctrl 或 Alt" => {
            "Non-function named keys need Ctrl or Alt"
        }
        "Alt+F4 保留给系统关闭窗口" => "Alt+F4 is reserved for closing windows",
        "Ctrl+Shift+Esc 保留给系统任务管理器" => {
            "Ctrl+Shift+Esc is reserved for Task Manager"
        }
        "Ctrl+Alt+Delete 保留给 Windows 系统" => {
            "Ctrl+Alt+Delete is reserved for Windows"
        }

        // --- notices / toasts / dialogs -----------------------------------
        "已暂停自动采样" => "Automatic sampling paused",
        "已继续自动采样" => "Automatic sampling resumed",
        "正在刷新…" => "Refreshing…",
        "窗口已置顶" => "Window pinned on top",
        "已取消窗口置顶" => "Window no longer on top",
        "已切换到详细列表" => "Switched to detailed list",
        "已切换到小图标视图" => "Switched to small icons",
        "已取消快捷键录制" => "Shortcut recording cancelled",
        "已恢复默认快捷键" => "Default shortcuts restored",
        "已恢复默认设置" => "Default settings restored",
        "实时系统性能 · 已暂停" => "Real-time performance · paused",
        "该进程组已退出" => "The process group has already exited",
        "确定要退出任务管理器吗？" => "Exit Task Manager?",
        "确定要关闭计算机吗？未保存的工作可能会丢失。" => {
            "Shut down the computer? Unsaved work may be lost."
        }
        "确定要注销当前用户吗？未保存的工作可能会丢失。" => {
            "Sign out of the current user? Unsaved work may be lost."
        }
        "取消" => "Cancel",
        "确定" => "OK",
        "没有可结束的进程" => "No processes to end",
        "该进程没有可见的顶层窗口" => "This process has no visible top-level window",
        "请输入要运行的程序" => "Enter a program to run",
        "当前权限不足，无法调整关机特权" => {
            "Insufficient privileges to enable the shutdown privilege"
        }
        "例如：notepad.exe 或 C:\\Windows\\System32\\cmd.exe" => {
            "For example: notepad.exe or C:\\Windows\\System32\\cmd.exe"
        }

        // --- Flick branding, split settings and about ---------------------
        "常规" => "General",
        "关于" => "About",
        "关于 Flick" => "About Flick",
        "退出 Flick" => "Exit Flick",
        "确定要退出 Flick 吗？" => "Exit Flick?",
        "点击右上角关闭或选择“退出 Flick”时先弹出确认框；默认关闭" => {
            "Ask for confirmation when closing the window or choosing Exit Flick; off by default"
        }
        "刷新频率、外观、图标、语言、快捷键、性能页显示内容与退出确认都恢复为初始值" => {
            "Reset refresh rate, appearance, icon, language, shortcuts, performance sections and exit confirmation to their defaults"
        }
        "常规、外观、快捷键与关于" => "General, appearance, shortcuts and about",
        "轻量 Windows 任务管理器" => "Lightweight Windows Task Manager",
        "应用图标" => "Application icon",
        "选择标题栏、关于页与窗口图标使用的样式（窗口图标重启后生效）" => {
            "Icon style for the title bar, About page and window icon (window icon applies after restart)"
        }
        "黑色" => "Black",
        "白色" => "White",
        "开源地址" => "Source code",
        "开源协议" => "License",
        "官网" => "Website",
        "图标基于 winc App Logo 修改，遵循 Apache-2.0 许可" => {
            "Icon adapted from the winc App Logo under the Apache License 2.0"
        }
        "无法打开链接：地址为空" => "Could not open link: the address is empty",
        _ => return None,
    })
}

/// Formatted messages: the Chinese side uses `{}` where the rendered text
/// carried a format argument; the English side uses `{0}`, `{1}`, ... (or
/// sequential `{}`) to place the translated arguments.
const TEMPLATES: &[(&str, &str)] = &[
    (
        "确定要结束 “{}” 组的全部 {} 个进程及其子进程吗？未保存的数据可能会丢失。",
        "End all {1} processes in the “{0}” group and their child processes? Unsaved data may be lost.",
    ),
    (
        "确定要结束 “{}” 组的全部 {} 个进程吗？未保存的数据可能会丢失。",
        "End all {1} processes in the “{0}” group? Unsaved data may be lost.",
    ),
    (
        "确定要结束 “{}” (PID {}) 及其全部子进程吗？未保存的数据可能会丢失。",
        "End “{0}” (PID {1}) and all of its child processes? Unsaved data may be lost.",
    ),
    (
        "确定要结束 “{}” (PID {}) 吗？未保存的数据可能会丢失。",
        "End “{0}” (PID {1})? Unsaved data may be lost.",
    ),
    (
        "“{}” 组当前已无运行中的进程。",
        "The “{0}” group has no running processes.",
    ),
    ("筛选出 {} 项 · 只读展示", "{0} matching items · read-only"),
    ("筛选出 {} 项", "{0} matching items"),
    ("已启用 {} 项，共 {} 项 · 只读展示", "{0} of {1} items enabled · read-only"),
    ("{} 个进程 · 详细信息", "{0} processes · Details"),
    ("{} 个进程 · 每 {}刷新", "{0} processes · every {1}"),
    ("{} 个进程 · 已暂停", "{0} processes · paused"),
    ("实时系统性能 · 每 {}刷新", "Real-time performance · every {0}"),
    ("{} 个服务正在运行，共 {} 个", "{0} services running, {1} total"),
    (
        "进程 {}/{} · CPU {}% · 内存 {}%",
        "Processes {0}/{1} · CPU {2}% · Memory {3}%",
    ),
    (
        "进程 {} · CPU {}% · 内存 {}%",
        "Processes {0} · CPU {1}% · Memory {2}%",
    ),
    ("进程 {}", "Processes {0}"),
    ("线程 {}", "Threads {0}"),
    ("句柄 {}", "Handles {0}"),
    ("{} 个逻辑处理器", "{0} logical processors"),
    ("筛选自 {} 个进程", "Filtered from {0} processes"),
    ("{} 个进程合计", "{0} processes total"),
    ("当前用户 {}", "Current user {0}"),
    ("用户 {} · 已暂停", "User {0} · paused"),
    ("用户 {} · 每 {}刷新", "User {0} · every {1}"),
    ("使用中 · {} GB", "In use · {0} GB"),
    ("读 {} · 写 {} MB/s", "Read {0} · Write {1} MB/s"),
    ("{} 天 {}:{}:{}", "{0} d {1}:{2}:{3}"),
    ("{} 分 {} 秒", "{0} min {1} s"),
    ("{} 秒", "{0} s"),
    ("已结束 PID {}", "Ended PID {0}"),
    ("已启动：{}", "Started: {0}"),
    ("已切换到 PID {}", "Switched to PID {0}"),
    ("已结束 {} 个进程，{} 个失败", "Ended {0} processes, {1} failed"),
    ("已结束 {} 个进程", "Ended {0} processes"),
    ("已清除“{}”的快捷键", "Cleared the shortcut for “{0}”"),
    (
        "快捷键 {} 已被“{}”占用",
        "Shortcut {0} is already used by “{1}”",
    ),
    ("已将“{}”设置为 {}", "Set “{0}” to {1}"),
    ("已恢复“{}”的默认快捷键", "Restored the default shortcut for “{0}”"),
    ("打开进程失败：{}", "Failed to open process: {0}"),
    ("结束进程失败：{}", "Failed to end process: {0}"),
    ("无法打开文件位置：{}", "Could not open file location: {0}"),
    ("无法启动任务：{}", "Could not start task: {0}"),
    ("打开令牌失败：{}", "Failed to open token: {0}"),
    ("查询特权失败：{}", "Failed to query privileges: {0}"),
    ("调整特权失败：{}", "Failed to adjust privileges: {0}"),
    ("关机失败：{}", "Shut down failed: {0}"),
    ("注销失败：{}", "Sign out failed: {0}"),
    ("无法打开链接：{}", "Could not open link: {0}"),
];

/// Translates a rendered message: exact match first, then templates.
pub(crate) fn convert(input: &str) -> Option<String> {
    if let Some(translated) = exact(input) {
        return Some(translated.to_string());
    }
    for &(chinese, english) in TEMPLATES {
        if let Some(args) = fill(input, chinese) {
            return Some(substitute(english, &args));
        }
    }
    None
}

/// Matches `input` against a template containing `{}` placeholders and returns
/// the argument slices in order.
fn fill<'a>(input: &'a str, template: &str) -> Option<Vec<&'a str>> {
    let parts: Vec<&str> = template.split("{}").collect();
    if parts.len() == 1 {
        return (input == template).then(Vec::new);
    }
    let mut rest = input.strip_prefix(parts[0])?;
    let placeholders = parts.len() - 1;
    let mut args = Vec::with_capacity(placeholders);
    for (i, literal) in parts.iter().enumerate().skip(1) {
        if i == placeholders {
            let arg = rest.strip_suffix(literal)?;
            args.push(arg);
            rest = "";
        } else if literal.is_empty() {
            // Adjacent placeholders: take the empty argument before the next
            // literal boundary (used only by the patterns below if any).
            args.push("");
        } else {
            let pos = rest.find(literal)?;
            args.push(&rest[..pos]);
            rest = &rest[pos + literal.len()..];
        }
    }
    let _ = rest;
    Some(args)
}

/// Replaces `{}` (next argument) and `{n}` (indexed argument) in `template`.
fn substitute(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    let mut next = 0usize;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(rel_end) = rest[start + 1..].find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let end = start + 1 + rel_end;
        let token = &rest[start + 1..end];
        let index = if token.is_empty() {
            let i = next;
            next += 1;
            Some(i)
        } else {
            token.parse::<usize>().ok()
        };
        match index.and_then(|i| args.get(i)) {
            Some(arg) => out.push_str(&translate_arg(arg)),
            None => out.push_str(&rest[start..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Translates an argument when it is itself a known interface string (for
/// example an action label inside a shortcut notice, or "· Administrator").
fn translate_arg(arg: &str) -> String {
    if let Some(translated) = exact(arg) {
        return translated.to_string();
    }
    if let Some(prefix) = arg.strip_suffix(" · 管理员") {
        return format!("{prefix} · Administrator");
    }
    arg.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_strings_translate() {
        assert_eq!(exact("任务管理器"), Some("Task Manager"));
        assert_eq!(exact("设置"), Some("Settings"));
        assert_eq!(exact("不存在的文本"), None);
    }

    #[test]
    fn formatted_messages_translate_with_argument_order() {
        assert_eq!(
            convert("已结束 3 个进程").as_deref(),
            Some("Ended 3 processes")
        );
        assert_eq!(
            convert("已结束 3 个进程，1 个失败").as_deref(),
            Some("Ended 3 processes, 1 failed")
        );
        assert_eq!(
            convert("筛选出 12 项 · 只读展示").as_deref(),
            Some("12 matching items · read-only")
        );
        assert_eq!(
            convert("用户 34062 · 管理员 · 每 5 秒刷新").as_deref(),
            Some("User 34062 · Administrator · every 5 s")
        );
        assert_eq!(
            convert("进程 123/269 · CPU 18% · 内存 41%").as_deref(),
            Some("Processes 123/269 · CPU 18% · Memory 41%")
        );
        assert_eq!(
            convert("确定要结束 “demo.exe” 组的全部 3 个进程吗？未保存的数据可能会丢失。")
                .as_deref(),
            Some("End all 3 processes in the “demo.exe” group? Unsaved data may be lost.")
        );
    }

    #[test]
    fn shortcut_notices_translate_embedded_labels() {
        assert_eq!(
            convert("快捷键 Ctrl+K 已被“立即刷新”占用").as_deref(),
            Some("Shortcut Ctrl+K is already used by “Refresh now”")
        );
        assert_eq!(
            convert("已将“立即刷新”设置为 Ctrl+K").as_deref(),
            Some("Set “Refresh now” to Ctrl+K")
        );
    }
}
