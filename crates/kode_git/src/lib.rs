// @author kongweiguang

//! 双栏同步虚拟滚动 Git Diff（行级 + 词级差异着色）与提交拓扑图。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffDisplayMode {
    SideBySide,
    Inline,
}
