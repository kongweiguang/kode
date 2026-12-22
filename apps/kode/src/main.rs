// @author kongweiguang

//! Kode 编辑器工作台桌面入口（待 `kpui` 核心基座 M0–M3 完成后接入完整多面板工作区）。

use kode_core::WorkbenchSettings;
use kpui::prelude::*;

fn main() {
    let settings = WorkbenchSettings::new()
        .with_font_size_px(14.0)
        .with_tab_spaces(4);
    let win = WindowConfig::new("Kode Workbench", Size::new(Px(1440.0), Px(900.0)));
    println!(
        "Kode v{} ready on KPUI (window='{}', font={}px)",
        env!("CARGO_PKG_VERSION"),
        win.title(),
        settings.font_size_px()
    );
}
