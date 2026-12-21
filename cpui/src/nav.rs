//! Navigation model + sidebar, mirroring the Win11-style task manager layout.

use std::borrow::Cow;

use cpui::{IconName, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Processes,
    Performance,
    History,
    Startup,
    Users,
    Details,
    Services,
    Settings,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::Processes,
        Page::Performance,
        Page::History,
        Page::Startup,
        Page::Users,
        Page::Details,
        Page::Services,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Processes => "进程",
            Page::Performance => "性能",
            Page::History => "应用历史记录",
            Page::Startup => "启动应用",
            Page::Users => "用户",
            Page::Details => "详细信息",
            Page::Services => "服务",
            Page::Settings => "设置",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Processes => IconName::Layers,
            Page::Performance => IconName::Heart,
            Page::History => IconName::History,
            Page::Startup => IconName::Rocket,
            Page::Users => IconName::Users,
            Page::Details => IconName::List,
            Page::Services => IconName::Gear,
            Page::Settings => IconName::Settings,
        }
    }
}

/// The left navigation rail. `page` is updated in place when the user clicks.
/// `text` lets the host application localize the built-in labels at runtime.
pub fn sidebar(ui: &mut Ui<'_>, page: &mut Page, text: impl Fn(&'static str) -> Cow<'static, str>) {
    let t = ui.theme();
    let bg = t.background.mix(t.foreground, 0.03);
    ui.column()
        .w(196.0)
        .h_fill()
        .p(8.0)
        .gap(2.0)
        .bg(bg)
        .bordered()
        .children(|ui| {
            for p in Page::ALL {
                ui.sidebar_item(page, p, text(p.title())).icon(p.icon());
            }
            ui.spacer();
            // Icon-only gear at the bottom start, like the Windows 11 task manager.
            let active = *page == Page::Settings;
            let mut gear = ui
                .button(text("设置"))
                .icon(IconName::Settings)
                .icon_only()
                .tooltip(text("设置"));
            // Keep the gear quiet: outline when active, ghost otherwise (no blue fill).
            gear = if active { gear.outline() } else { gear.ghost() };
            if gear.clicked() {
                *page = Page::Settings;
            }
        });
}
