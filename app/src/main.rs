// GUI 子系统：双击 exe 或从资源管理器启动时，不再额外弹出一个控制台窗口。
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod i18n;
mod i18n_data;
mod i18n_en;
mod shortcuts;

use cpui::Options;

fn main() -> Result<(), cpui::Error> {
    let mut options = Options::new("Flick")
        .size(1120, 720)
        .min_size(880, 560)
        .decorations(false);
    if let Some(icon) = app::initial_window_icon() {
        options = options.icon(icon);
    }
    cpui::run(options, app::TaskManagerApp::new())
}
