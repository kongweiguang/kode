// @author kongweiguang

//! 虚拟化高刷代码编辑器视图与开放语法高亮策略接口（`SyntaxBackend`）。

/// 语法着色跨度记录（编辑帧先按字节偏移乐观平移，后台新版本到达后异步替换刷 `Dirty::PAINT`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: u32,
    pub end_byte: u32,
    pub token_slot: u16,
    pub style_flags: u16,
}

/// 开放语法分析策略契约（支持内置零依赖高速词法器，亦可在外部挂接 `TreeSitter` 增量后端）。
pub trait SyntaxBackend: core::fmt::Debug + Send + Sync {
    fn language_id(&self) -> &'static str;
    fn tokenize_line(&self, line_text: &str, out: &mut Vec<HighlightSpan>);
}
