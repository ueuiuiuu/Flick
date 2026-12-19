mod app;

use cpui::Options;

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("任务管理器")
        .size(1120, 720)
        .min_size(880, 560);
    cpui::run(options, app::TaskManagerApp::new())
}
