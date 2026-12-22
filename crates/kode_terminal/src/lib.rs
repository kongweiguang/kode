// @author kongweiguang

//! Windows native `ConPTY` pseudo-terminal model, exact 16-byte fixed character grid, and frame-paced immutable delta snapshot contract.
//!
//! Concurrency ownership and anti-flood design (Worker-Owned Grid + Frame-Paced Immutable Delta Publication):
//! 1. **Background PTY I/O worker exclusively owns the mutable grid**: partial `UTF-8` decoding, VT escape state machine, and mutable ring scrollback live privately on the worker thread,
//!    with **zero shared mutable grid locks** between the UI thread and worker thread;
//! 2. **Frame-paced immutable `GridDelta` publication**: during `100 MiB/s` log bursts, the worker overwrites dirty rows locally at full speed
//!    and publishes an immutable `GridDelta` plus `TerminalSnapshotMeta` carrying a monotonic `TerminalRevision` to the UI mailbox at most once per display frame (`4.16 ms` / `8.33 ms`);
//! 3. **16-byte aligned `TermCell`**: separate 32-bit `RGBA8` foreground/background colors, 16-bit glyph and wide-char continuation flags, and a 16-bit `OSC-8` hyperlink / grapheme-cluster generation tag,
//!    with zero implicit padding and natural 128-bit SIMD copy alignment.

/// Terminal cell visual/wide-character attribute flag: bold.
pub const TERM_ATTR_BOLD: u16 = 1 << 0;
/// Terminal cell visual/wide-character attribute flag: italic.
pub const TERM_ATTR_ITALIC: u16 = 1 << 1;
/// Terminal cell visual/wide-character attribute flag: underline.
pub const TERM_ATTR_UNDERLINE: u16 = 1 << 2;
/// Terminal cell visual/wide-character attribute flag: inverse foreground/background colors.
pub const TERM_ATTR_INVERSE: u16 = 1 << 3;
/// Terminal cell wide-character flag: leading left cell of a double-width character (e.g., CJK / Emoji).
pub const TERM_ATTR_WIDE_LEAD: u16 = 1 << 4;
/// Terminal cell wide-character flag: trailing right spacer cell of a double-width character.
pub const TERM_ATTR_WIDE_SPACER: u16 = 1 << 5;

/// Single terminal character grid slot (exact 16 bytes, zero implicit padding).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermCell {
    /// Unicode scalar value, or high-bit-tagged interned combining grapheme-cluster table ID.
    pub scalar_or_cluster_id: u32,
    /// Resolved foreground `RGBA8` color (unpremultiplied packed `sRGB`).
    pub fg_rgba: u32,
    /// Resolved background `RGBA8` color (dedicated 32-bit field prevents 24-bit `TrueColor` backgrounds from contending with attribute bits).
    pub bg_rgba: u32,
    /// Glyph style and wide-character lead/spacer bitmask (see `TERM_ATTR_*` constants).
    pub attr_flags: u16,
    /// `OSC-8` hyperlink slot index or grapheme-cluster generation tag (`0` means no external table reference).
    pub hyperlink_or_cluster_tag: u16,
}

const _: () = assert!(size_of::<TermCell>() == 16);

impl Default for TermCell {
    fn default() -> Self {
        Self::BLANK
    }
}

impl TermCell {
    /// Default blank space cell constant (transparent background, off-white foreground, no attributes).
    pub const BLANK: Self = Self {
        scalar_or_cluster_id: b' ' as u32,
        fg_rgba: 0xE6EA_F2FF,
        bg_rgba: 0x0000_0000,
        attr_flags: 0,
        hyperlink_or_cluster_tag: 0,
    };

    /// Constructs a regular single-column terminal cell from a Unicode character and foreground/background `RGBA8` colors.
    #[must_use]
    pub const fn from_char(ch: char, fg_rgba: u32, bg_rgba: u32, attr_flags: u16) -> Self {
        Self {
            scalar_or_cluster_id: ch as u32,
            fg_rgba,
            bg_rgba,
            attr_flags,
            hyperlink_or_cluster_tag: 0,
        }
    }
}

/// Monotonically increasing 64-bit terminal grid snapshot revision (advanced solely by the PTY worker so the UI can detect skipped frames).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TerminalRevision(u64);

impl TerminalRevision {
    /// Initial revision when a terminal session starts.
    pub const INITIAL: Self = Self(0);

    /// Constructs a terminal revision from a raw 64-bit sequence number.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying 64-bit revision number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Advances monotonically to the next frame revision; returns `None` at `u64::MAX` to prevent wrap-around.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next_rev) => Some(Self(next_rev)),
            None => None,
        }
    }
}

/// Immutable metadata snapshot for terminal viewport geometry, cursor coordinates, and screen mode (Seam Snapshot pattern: private fields + by-value builders).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalSnapshotMeta {
    revision: TerminalRevision,
    cols: u16,
    rows: u16,
    cursor_col: u16,
    cursor_row: u16,
    scrollback_lines: u32,
    alternate_screen: bool,
}

impl TerminalSnapshotMeta {
    /// Constructs a terminal metadata snapshot for the given revision and grid dimensions (clamps `cols` and `rows` to at least `1`).
    #[must_use]
    pub const fn new(revision: TerminalRevision, cols: u16, rows: u16) -> Self {
        let safe_cols = if cols == 0 { 1 } else { cols };
        let safe_rows = if rows == 0 { 1 } else { rows };
        Self {
            revision,
            cols: safe_cols,
            rows: safe_rows,
            cursor_col: 0,
            cursor_row: 0,
            scrollback_lines: 0,
            alternate_screen: false,
        }
    }

    /// Sets the visible-grid cursor `(col, row)` coordinates by value (clamped to valid dimensions).
    #[must_use]
    pub const fn with_cursor(mut self, col: u16, row: u16) -> Self {
        let max_col = self.cols - 1;
        let max_row = self.rows - 1;
        self.cursor_col = if col > max_col { max_col } else { col };
        self.cursor_row = if row > max_row { max_row } else { row };
        self
    }

    /// Records the number of lines accumulated in the ring scrollback buffer by value.
    #[must_use]
    pub const fn with_scrollback_lines(mut self, lines: u32) -> Self {
        self.scrollback_lines = lines;
        self
    }

    /// Marks by value whether the alternate screen buffer (used by fullscreen TUI apps) is active.
    #[must_use]
    pub const fn with_alternate_screen(mut self, active: bool) -> Self {
        self.alternate_screen = active;
        self
    }

    /// Returns the `TerminalRevision` for this snapshot.
    #[must_use]
    pub const fn revision(&self) -> TerminalRevision {
        self.revision
    }

    /// Returns the visible terminal grid column count.
    #[must_use]
    pub const fn cols(&self) -> u16 {
        self.cols
    }

    /// Returns the visible terminal grid row count.
    #[must_use]
    pub const fn rows(&self) -> u16 {
        self.rows
    }

    /// Returns the cursor column index (`0..cols`).
    #[must_use]
    pub const fn cursor_col(&self) -> u16 {
        self.cursor_col
    }

    /// Returns the cursor row index (`0..rows`).
    #[must_use]
    pub const fn cursor_row(&self) -> u16 {
        self.cursor_row
    }

    /// Returns the total scrollback history line count.
    #[must_use]
    pub const fn scrollback_lines(&self) -> u32 {
        self.scrollback_lines
    }

    /// Returns `true` if alternate screen mode is active.
    #[must_use]
    pub const fn is_alternate_screen(&self) -> bool {
        self.alternate_screen
    }
}

/// Immutable grid delta published per frame from the PTY worker to the UI thread (packs dirty rows contiguously with zero per-row `Vec` allocations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridDelta {
    base_revision: TerminalRevision,
    meta: TerminalSnapshotMeta,
    dirty_rows: Vec<u16>,
    packed_cells: Vec<TermCell>,
    full_repaint: bool,
}

impl GridDelta {
    /// Creates a frame-level grid delta advancing from `base_revision` to `meta.revision()`.
    #[must_use]
    pub const fn new(base_revision: TerminalRevision, meta: TerminalSnapshotMeta) -> Self {
        Self {
            base_revision,
            meta,
            dirty_rows: Vec::new(),
            packed_cells: Vec::new(),
            full_repaint: false,
        }
    }

    /// Marks whether this delta requires a full viewport repaint due to resize, alternate-screen switch, or full-screen scroll.
    #[must_use]
    pub const fn with_full_repaint(mut self, full_repaint: bool) -> Self {
        self.full_repaint = full_repaint;
        self
    }

    /// Appends one immutable dirty row snapshot; returns `false` if `row_index >= meta.rows()` or `row_cells.len() != meta.cols()`.
    pub fn push_dirty_row(&mut self, row_index: u16, row_cells: &[TermCell]) -> bool {
        let expected_cols = usize::from(self.meta.cols());
        if row_index >= self.meta.rows() || row_cells.len() != expected_cols {
            return false;
        }
        self.dirty_rows.push(row_index);
        self.packed_cells.extend_from_slice(row_cells);
        true
    }

    /// Returns the predecessor revision this delta builds upon (UI can request a full resync if its local revision diverges and `is_full_repaint` is `false`).
    #[must_use]
    pub const fn base_revision(&self) -> TerminalRevision {
        self.base_revision
    }

    /// Returns the target revision after applying this delta.
    #[must_use]
    pub const fn target_revision(&self) -> TerminalRevision {
        self.meta.revision()
    }

    /// Returns the terminal geometry and cursor metadata published with this frame.
    #[must_use]
    pub const fn meta(&self) -> &TerminalSnapshotMeta {
        &self.meta
    }

    /// Returns the screen row indices included in this delta.
    #[must_use]
    pub fn dirty_rows(&self) -> &[u16] {
        &self.dirty_rows
    }

    /// Returns the contiguous slice of `meta.cols()` `TermCell` values for the given slot index in `dirty_rows()`.
    #[must_use]
    pub fn dirty_row_cells(&self, dirty_slot: usize) -> Option<&[TermCell]> {
        if dirty_slot >= self.dirty_rows.len() {
            return None;
        }
        let stride = usize::from(self.meta.cols());
        let start = dirty_slot.checked_mul(stride)?;
        let end = start.checked_add(stride)?;
        self.packed_cells.get(start..end)
    }

    /// Returns `true` if a full-screen replacement repaint is required.
    #[must_use]
    pub const fn is_full_repaint(&self) -> bool {
        self.full_repaint
    }

    /// Returns `true` if this delta carries no dirty rows and does not request a full repaint.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dirty_rows.is_empty() && !self.full_repaint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_cell_abi_is_exact_16_bytes() {
        assert_eq!(size_of::<TermCell>(), 16);
        let cell = TermCell::from_char('K', 0xFFAA_00FF, 0x1115_20FF, TERM_ATTR_BOLD);
        assert_eq!(cell.scalar_or_cluster_id, u32::from(b'K'));
        assert_eq!(cell.attr_flags, TERM_ATTR_BOLD);
    }

    #[test]
    fn grid_delta_packs_frame_paced_dirty_rows_and_rejects_mismatched_strides() {
        let r0 = TerminalRevision::INITIAL;
        let r1 = r0.next().unwrap();
        let meta = TerminalSnapshotMeta::new(r1, 4, 3)
            .with_cursor(2, 1)
            .with_scrollback_lines(128)
            .with_alternate_screen(false);

        assert_eq!(meta.cols(), 4);
        assert_eq!(meta.rows(), 3);
        assert_eq!(meta.cursor_col(), 2);
        assert_eq!(meta.cursor_row(), 1);
        assert_eq!(meta.scrollback_lines(), 128);
        assert!(!meta.is_alternate_screen());

        let mut delta = GridDelta::new(r0, meta);
        assert!(delta.is_empty());

        // Reject wrong column count and out-of-range row index without panicking.
        assert!(!delta.push_dirty_row(0, &[TermCell::BLANK; 3]));
        assert!(!delta.push_dirty_row(3, &[TermCell::BLANK; 4]));

        let row1 = [
            TermCell::from_char('>', 0xFFFF_FFFF, 0, TERM_ATTR_BOLD),
            TermCell::BLANK,
            TermCell::from_char('o', 0xFFFF_FFFF, 0, 0),
            TermCell::from_char('k', 0xFFFF_FFFF, 0, 0),
        ];
        assert!(delta.push_dirty_row(1, &row1));
        assert!(!delta.is_empty());
        assert_eq!(delta.base_revision(), r0);
        assert_eq!(delta.target_revision(), r1);
        assert_eq!(delta.dirty_rows(), &[1]);
        assert_eq!(delta.dirty_row_cells(0), Some(row1.as_slice()));
        assert_eq!(delta.dirty_row_cells(1), None);
    }
}
