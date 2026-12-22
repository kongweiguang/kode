// @author kongweiguang

//! 双模文档存储内核：常规源码走 `PieceTable` B-Tree，32 MiB 以上超大文件自动走只读分页 `mmap` + 稀疏换行索引。

/// 自动由内存 `PieceTable` 切换至分页内存映射（`mmap`）策略的文件字节阈值（32 MiB）。
pub const MMAP_STRATEGY_THRESHOLD_BYTES: u64 = 32 * 1024 * 1024;

/// 文档底层存储策略枚举（Strategy Pattern）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageStrategy {
    InMemoryPieceTable,
    PagedReadOnlyMmap,
}

impl StorageStrategy {
    #[must_use]
    pub const fn select_for_file_size(file_bytes: u64) -> Self {
        if file_bytes >= MMAP_STRATEGY_THRESHOLD_BYTES {
            Self::PagedReadOnlyMmap
        } else {
            Self::InMemoryPieceTable
        }
    }
}

/// 单个光标或选区（UTF-8 字节偏移，`anchor == head` 时为折叠单光标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorSelection {
    pub anchor: usize,
    pub head: usize,
}

impl CursorSelection {
    #[must_use]
    pub const fn caret(offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    #[must_use]
    pub const fn min_byte(self) -> usize {
        if self.anchor < self.head {
            self.anchor
        } else {
            self.head
        }
    }

    #[must_use]
    pub const fn max_byte(self) -> usize {
        if self.anchor > self.head {
            self.anchor
        } else {
            self.head
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_strategy_switches_to_mmap_at_32_mib() {
        assert_eq!(
            StorageStrategy::select_for_file_size(1024),
            StorageStrategy::InMemoryPieceTable
        );
        assert_eq!(
            StorageStrategy::select_for_file_size(1024 * 1024 * 1024),
            StorageStrategy::PagedReadOnlyMmap
        );
    }
}
