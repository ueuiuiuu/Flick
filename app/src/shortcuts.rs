//! Configurable keyboard shortcuts.
//!
//! Bindings are stored as CPUI `Shortcut` values and serialized to the same
//! `ctrl-alt-shift-key` notation that `Shortcut::parse` reads back.

use cpui::{Key, KeyCode, Shortcut};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionId {
    PageProcesses,
    PagePerformance,
    PageHistory,
    PageStartup,
    PageUsers,
    PageDetails,
    PageServices,
    PageSettings,
    FocusSearch,
    Refresh,
    NewTask,
    TogglePause,
    ToggleAlwaysOnTop,
    ToggleDense,
    ToggleSidebar,
    About,
    Quit,
}

impl ActionId {
    pub const COUNT: usize = 17;

    pub const PAGES: [ActionId; 8] = [
        ActionId::PageProcesses,
        ActionId::PagePerformance,
        ActionId::PageHistory,
        ActionId::PageStartup,
        ActionId::PageUsers,
        ActionId::PageDetails,
        ActionId::PageServices,
        ActionId::PageSettings,
    ];

    pub const COMMANDS: [ActionId; 9] = [
        ActionId::FocusSearch,
        ActionId::Refresh,
        ActionId::NewTask,
        ActionId::TogglePause,
        ActionId::ToggleAlwaysOnTop,
        ActionId::ToggleDense,
        ActionId::ToggleSidebar,
        ActionId::About,
        ActionId::Quit,
    ];

    pub const ALL: [ActionId; Self::COUNT] = [
        ActionId::PageProcesses,
        ActionId::PagePerformance,
        ActionId::PageHistory,
        ActionId::PageStartup,
        ActionId::PageUsers,
        ActionId::PageDetails,
        ActionId::PageServices,
        ActionId::PageSettings,
        ActionId::FocusSearch,
        ActionId::Refresh,
        ActionId::NewTask,
        ActionId::TogglePause,
        ActionId::ToggleAlwaysOnTop,
        ActionId::ToggleDense,
        ActionId::ToggleSidebar,
        ActionId::About,
        ActionId::Quit,
    ];

    pub const fn index(self) -> usize {
        match self {
            ActionId::PageProcesses => 0,
            ActionId::PagePerformance => 1,
            ActionId::PageHistory => 2,
            ActionId::PageStartup => 3,
            ActionId::PageUsers => 4,
            ActionId::PageDetails => 5,
            ActionId::PageServices => 6,
            ActionId::PageSettings => 7,
            ActionId::FocusSearch => 8,
            ActionId::Refresh => 9,
            ActionId::NewTask => 10,
            ActionId::TogglePause => 11,
            ActionId::ToggleAlwaysOnTop => 12,
            ActionId::ToggleDense => 13,
            ActionId::ToggleSidebar => 14,
            ActionId::About => 15,
            ActionId::Quit => 16,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            ActionId::PageProcesses => "page.processes",
            ActionId::PagePerformance => "page.performance",
            ActionId::PageHistory => "page.history",
            ActionId::PageStartup => "page.startup",
            ActionId::PageUsers => "page.users",
            ActionId::PageDetails => "page.details",
            ActionId::PageServices => "page.services",
            ActionId::PageSettings => "page.settings",
            ActionId::FocusSearch => "command.search",
            ActionId::Refresh => "command.refresh",
            ActionId::NewTask => "command.new-task",
            ActionId::TogglePause => "command.pause",
            ActionId::ToggleAlwaysOnTop => "command.always-on-top",
            ActionId::ToggleDense => "command.dense",
            ActionId::ToggleSidebar => "command.sidebar",
            ActionId::About => "command.about",
            ActionId::Quit => "command.quit",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ActionId::PageProcesses => "进程",
            ActionId::PagePerformance => "性能",
            ActionId::PageHistory => "应用历史记录",
            ActionId::PageStartup => "启动应用",
            ActionId::PageUsers => "用户",
            ActionId::PageDetails => "详细信息",
            ActionId::PageServices => "服务",
            ActionId::PageSettings => "设置",
            ActionId::FocusSearch => "聚焦搜索框",
            ActionId::Refresh => "立即刷新",
            ActionId::NewTask => "运行新任务",
            ActionId::TogglePause => "暂停 / 继续采样",
            ActionId::ToggleAlwaysOnTop => "窗口总在最前",
            ActionId::ToggleDense => "切换列表密度",
            ActionId::ToggleSidebar => "显示 / 隐藏侧栏",
            ActionId::About => "关于 Flick",
            ActionId::Quit => "退出 Flick",
        }
    }

    pub fn default_shortcut(self) -> Shortcut {
        match self {
            ActionId::PageProcesses => Shortcut::new('1').alt(),
            ActionId::PagePerformance => Shortcut::new('2').alt(),
            ActionId::PageHistory => Shortcut::new('3').alt(),
            ActionId::PageStartup => Shortcut::new('4').alt(),
            ActionId::PageUsers => Shortcut::new('5').alt(),
            ActionId::PageDetails => Shortcut::new('6').alt(),
            ActionId::PageServices => Shortcut::new('7').alt(),
            ActionId::PageSettings => Shortcut::new('8').alt(),
            ActionId::FocusSearch => Shortcut::new('f').ctrl(),
            ActionId::Refresh => Shortcut::new(Key::F5),
            ActionId::NewTask => Shortcut::new('n').ctrl(),
            ActionId::TogglePause => Shortcut::new('p').ctrl(),
            ActionId::ToggleAlwaysOnTop => Shortcut::new('t').ctrl(),
            ActionId::ToggleDense => Shortcut::new('d').ctrl(),
            ActionId::ToggleSidebar => Shortcut::new('b').ctrl(),
            ActionId::About => Shortcut::new(Key::F1),
            ActionId::Quit => Shortcut::new('q').ctrl(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct ShortcutBindings {
    bindings: [Option<Shortcut>; ActionId::COUNT],
}

impl Default for ShortcutBindings {
    fn default() -> Self {
        let mut bindings = [None; ActionId::COUNT];
        for action in ActionId::ALL {
            bindings[action.index()] = Some(action.default_shortcut());
        }
        ShortcutBindings { bindings }
    }
}

impl ShortcutBindings {
    pub fn get(&self, action: ActionId) -> Option<Shortcut> {
        self.bindings[action.index()]
    }

    pub fn set(&mut self, action: ActionId, shortcut: Option<Shortcut>) {
        self.bindings[action.index()] = shortcut;
    }

    pub fn reset_one(&mut self, action: ActionId) {
        self.set(action, Some(action.default_shortcut()));
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    pub fn conflict(&self, action: ActionId, shortcut: Shortcut) -> Option<ActionId> {
        ActionId::ALL
            .into_iter()
            .find(|candidate| *candidate != action && self.get(*candidate) == Some(shortcut))
    }

    pub fn set_serialized(&mut self, action: ActionId, value: &str) {
        let value = value.trim();
        if value == "none" || value.is_empty() {
            self.set(action, None);
        } else if let Some(shortcut) = Shortcut::parse(value) {
            self.set(action, Some(shortcut));
        }
    }

    /// Drops invalid or duplicate bindings from a manually edited settings file.
    pub fn normalize(&mut self) {
        let mut kept: [Option<Shortcut>; ActionId::COUNT] = [None; ActionId::COUNT];
        for action in ActionId::ALL {
            let Some(shortcut) = self.get(action) else {
                continue;
            };
            if shortcut_allowed(shortcut).is_err() || kept.contains(&Some(shortcut)) {
                self.set(action, None);
            } else {
                kept[action.index()] = Some(shortcut);
            }
        }
    }
}

pub fn shortcut_allowed(shortcut: Shortcut) -> Result<(), &'static str> {
    if shortcut.mods.cmd {
        return Err("Windows 不支持 Cmd 修饰键");
    }
    let command = shortcut.mods.ctrl || shortcut.mods.alt;
    match shortcut.key {
        KeyCode::Char(c) => {
            if !c.is_ascii_graphic() {
                return Err("字符键仅支持英文字母、数字和半角符号");
            }
            if !command {
                return Err("字母、数字或符号键必须搭配 Ctrl 或 Alt");
            }
            if shortcut.mods.ctrl
                && !shortcut.mods.alt
                && matches!(c.to_ascii_lowercase(), 'a' | 'c' | 'v' | 'x' | 'z' | 'y')
            {
                return Err("该组合键保留给文本框的复制、粘贴或撤销");
            }
        }
        KeyCode::Named(key) => {
            let function_key = matches!(
                key,
                Key::F1
                    | Key::F2
                    | Key::F3
                    | Key::F4
                    | Key::F5
                    | Key::F6
                    | Key::F7
                    | Key::F8
                    | Key::F9
                    | Key::F10
                    | Key::F11
                    | Key::F12
            );
            if matches!(key, Key::Escape | Key::Enter | Key::Tab | Key::Space) {
                return Err("Esc、Enter、Tab 和空格保留给对话框与输入控件");
            }
            if !function_key && !command {
                return Err("功能键以外的命名键必须搭配 Ctrl 或 Alt");
            }
            if key == Key::F4 && shortcut.mods.alt {
                return Err("Alt+F4 保留给系统关闭窗口");
            }
            if key == Key::Escape && shortcut.mods.ctrl && shortcut.mods.shift {
                return Err("Ctrl+Shift+Esc 保留给系统任务管理器");
            }
            if key == Key::Delete && shortcut.mods.ctrl && shortcut.mods.alt {
                return Err("Ctrl+Alt+Delete 保留给 Windows 系统");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_unique() {
        let bindings = ShortcutBindings::default();
        let mut seen = Vec::new();
        for action in ActionId::ALL {
            let shortcut = bindings.get(action).unwrap();
            assert_eq!(shortcut_allowed(shortcut), Ok(()), "{:?}", action);
            assert!(!seen.contains(&shortcut), "duplicate shortcut: {shortcut}");
            seen.push(shortcut);
        }
    }

    #[test]
    fn bindings_round_trip_through_settings_text() {
        let mut bindings = ShortcutBindings::default();
        let custom = Shortcut::new('k').ctrl().shift();
        bindings.set(ActionId::Refresh, Some(custom));
        assert_eq!(custom.to_text().as_deref(), Some("mod-shift-k"));
        bindings.set_serialized(ActionId::Refresh, "ctrl-shift-k");
        assert_eq!(bindings.get(ActionId::Refresh), Some(custom));
        bindings.set_serialized(ActionId::Refresh, "none");
        assert_eq!(bindings.get(ActionId::Refresh), None);
    }

    #[test]
    fn unsafe_text_edit_shortcuts_are_rejected() {
        assert!(shortcut_allowed(Shortcut::new('a').ctrl()).is_err());
        assert!(shortcut_allowed(Shortcut::new('k')).is_err());
        assert!(shortcut_allowed(Shortcut::new('k').ctrl()).is_ok());
        assert!(shortcut_allowed(Shortcut::new(Key::F5)).is_ok());
    }

    #[test]
    fn duplicate_binding_is_detected() {
        let bindings = ShortcutBindings::default();
        assert_eq!(
            bindings.conflict(ActionId::Refresh, Shortcut::new('1').alt()),
            Some(ActionId::PageProcesses)
        );
    }

    #[test]
    fn normalize_drops_invalid_and_duplicate_values() {
        let mut bindings = ShortcutBindings::default();
        bindings.set(ActionId::Refresh, Some(Shortcut::new('1').alt()));
        bindings.set(ActionId::About, Some(Shortcut::new('a').ctrl()));
        bindings.normalize();
        assert_eq!(
            bindings.get(ActionId::PageProcesses),
            Some(ActionId::PageProcesses.default_shortcut())
        );
        assert_eq!(bindings.get(ActionId::Refresh), None);
        assert_eq!(bindings.get(ActionId::About), None);
    }
}
