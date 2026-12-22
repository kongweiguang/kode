// @author kongweiguang

//! Kode 工作台领域模型、命令路由与 VS Code 主题转换防腐层（Anti-Corruption Layer）。

use kpui::kit::ThemeTokens;

/// 工作台全局配置快照（Seam Builder 模式）。
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchSettings {
    font_size_px: f32,
    tab_spaces: u8,
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkbenchSettings {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            font_size_px: 14.0,
            tab_spaces: 4,
        }
    }

    #[must_use]
    pub const fn with_font_size_px(mut self, size: f32) -> Self {
        self.font_size_px = size;
        self
    }

    #[must_use]
    pub const fn with_tab_spaces(mut self, spaces: u8) -> Self {
        self.tab_spaces = spaces;
        self
    }

    #[must_use]
    pub const fn font_size_px(&self) -> f32 {
        self.font_size_px
    }

    #[must_use]
    pub const fn tab_spaces(&self) -> u8 {
        self.tab_spaces
    }

    /// 返回默认暗色工作台主题令牌。
    #[must_use]
    pub const fn default_theme() -> ThemeTokens {
        ThemeTokens::dark()
    }
}
