// @author kongweiguang

//! 零 WebView 原生即时预览（流式分块 Markdown、复用 `kpui_data` 的百万行 CSV 网格、无级缩放图像/SVG）。

#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Markdown,
    DelimitedTable,
    RasterOrVectorImage,
}
