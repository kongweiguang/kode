// @author kongweiguang

//! Desktop composition root for the Kode editor workbench (mounts the full multi-panel workspace after `kpui` core M0–M3 and M5 acceptance complete).

use std::process::ExitCode;

use kode_core::{SettingsError, WorkbenchSettings};
use kpui::prelude::{Px, Size, WindowConfig};

/// Validates global workbench settings and constructs the main window launch descriptor, ensuring invalid font sizes or zero tab widths are intercepted structurally before host creation.
fn build_startup_window_config(
    settings: &WorkbenchSettings,
) -> Result<WindowConfig, SettingsError> {
    settings.validate()?;
    Ok(WindowConfig::new(
        "Kode Workbench",
        Size::new(Px(1440.0), Px(900.0)),
    ))
}

#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "application CLI bootstrap output"
)]
fn main() -> ExitCode {
    let settings = WorkbenchSettings::new()
        .with_font_size_px(14.0)
        .with_tab_spaces(4);

    match build_startup_window_config(&settings) {
        Ok(win) => {
            println!(
                "Kode v{} ready on KPUI (window='{}', font={}px, tab_spaces={})",
                env!("CARGO_PKG_VERSION"),
                win.title(),
                settings.font_size_px(),
                settings.tab_spaces()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Kode startup configuration rejected: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_window_config_validates_settings_without_panicking() {
        let valid = WorkbenchSettings::default();
        let win = build_startup_window_config(&valid).unwrap();
        assert_eq!(win.title(), "Kode Workbench");

        let invalid = WorkbenchSettings::new().with_tab_spaces(0);
        assert_eq!(
            build_startup_window_config(&invalid),
            Err(SettingsError::ZeroTabSpaces)
        );
    }
}
