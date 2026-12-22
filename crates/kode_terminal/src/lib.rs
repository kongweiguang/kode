// @author kongweiguang

//! Windows 原生 ConPTY 伪终端与 12 字节定长紧凑字符网格（支持高吞吐刷屏按帧节流脏行渲染）。

/// 终端单个字符网格槽位（严格 12 Bytes：10,000 行 × 120 列历史滚屏仅占 ~13.7 MiB）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermCell {
    pub scalar_or_cluster_id: u32,
    pub fg_rgba: u32,
    pub bg_and_attr_flags: u32,
}

const _: () = assert!(size_of::<TermCell>() == 12);
