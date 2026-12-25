//! Oynani qismlarga bo'lish. Hammasi piksel, panellar ichi — katak.

use crate::font::CellMetrics;

/// Matn to'ri: ekrandagi joyi (piksel) va o'lchami (katak).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub cols: usize,
    pub rows: usize,
}

/// Oddiy to'rtburchak, piksel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Area {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let inside =
            |v: f64, from: i32, size: u32| v >= from as f64 && v < from as f64 + size as f64;
        inside(x, self.x, self.w) && inside(y, self.y, self.h)
    }

    pub fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }
}

const TREE_COLS: u32 = 32;
/// Terminal ochiq bo'lganda editor joyining shuncha foizini oladi.
const TERMINAL_PERCENT: u32 = 35;
/// Claude paneli o'ng tomonda: qolgan enning shuncha foizi, lekin kamida shuncha ustun.
const CLAUDE_PERCENT: u32 = 42;
const CLAUDE_COLS: u32 = 46;
/// Editorga shuncha ustun qolmasa Claude paneli ochilmaydi.
const EDITOR_COLS: u32 = 30;
const GAP: u32 = 10;

/// Qaysi panellar ochiq.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Open {
    pub tree: bool,
    pub terminal: bool,
    pub claude: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Tizim sarlavhasi ostidagi joy (macOS); boshqa qismlar undan pastda.
    pub titlebar: Area,
    pub tree: Option<Area>,
    pub tabs: Area,
    pub editor: Rect,
    /// Terminalning butun joyi (ajratgichdan pastga) va to'ri.
    pub terminal: Option<(Area, Rect)>,
    /// Terminal tablari: terminal joyining tepasi.
    pub shells: Area,
    pub claude: Option<(Area, Rect)>,
    pub status: Area,
}

impl Layout {
    /// `titlebar` — tepadan band joy, piksel.
    pub fn new(width: u32, height: u32, titlebar: u32, cell: CellMetrics, open: Open) -> Layout {
        let Open { tree, terminal, claude } = open;
        let status_h = (cell.height + 6).min(height);
        let body = height - status_h;
        let titlebar = titlebar.min(body);
        let (y0, main_h) = (titlebar as i32, body - titlebar);
        let tree_w = (TREE_COLS * cell.width + GAP * 2).min(width * 2 / 5);
        let left = if tree { tree_w } else { 0 };
        let wanted =
            ((width - left) * CLAUDE_PERCENT / 100).max(CLAUDE_COLS * cell.width + GAP * 2);
        let fits = wanted + EDITOR_COLS * cell.width + GAP * 2 <= width - left;
        let claude_w = if claude && fits { wanted } else { 0 };
        let right_w = width - left - claude_w;
        let tabs_h = (cell.height + 12).min(main_h);

        let x = (left + GAP) as i32;
        let cols = (right_w.saturating_sub(GAP * 2) / cell.width).max(1) as usize;
        let top = titlebar + tabs_h + 4;
        let rows = |h: u32| (h / cell.height).max(1) as usize;
        let space = body.saturating_sub(top);

        let mut layout = Layout {
            titlebar: Area { x: 0, y: 0, w: width, h: titlebar },
            tree: tree.then_some(Area { x: 0, y: y0, w: tree_w, h: main_h }),
            tabs: Area { x: left as i32, y: y0, w: right_w, h: tabs_h },
            editor: Rect { x, y: top as i32, cols, rows: rows(space) },
            terminal: None,
            shells: Area::default(),
            claude: None,
            status: Area { x: 0, y: body as i32, w: width, h: status_h },
        };
        if claude_w > 0 {
            let area = Area { x: (width - claude_w) as i32, y: y0, w: claude_w, h: main_h };
            let cols = ((claude_w - GAP * 2) / cell.width) as usize;
            let rows = rows(main_h.saturating_sub(10));
            let grid = Rect { x: area.x + GAP as i32, y: y0 + 6, cols, rows };
            layout.claude = Some((area, grid));
        }
        let below = space * TERMINAL_PERCENT / 100;
        // Ikkala panelga ham joy bo'lmasa terminal ko'rsatilmaydi.
        let bar = cell.height + 8;
        if terminal && below >= bar + cell.height * 2 + GAP {
            layout.editor.rows = rows(space - below);
            let y = (body - below) as i32;
            let area = Area { x: left as i32, y, w: right_w, h: below };
            // Bir piksel — ajratgich chiziq.
            layout.shells = Area { y: y + 1, h: bar, ..area };
            let top = layout.shells.bottom() + GAP as i32 / 2;
            layout.terminal = Some((area, Rect { x, y: top, cols, rows: rows(below - bar - GAP) }));
        }
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: CellMetrics = CellMetrics {
        width: 10,
        height: 25,
        baseline: 19,
        underline: 22,
        strikeout: 14,
        stroke: 1,
    };

    fn end(r: Rect) -> i32 {
        r.y + r.rows as i32 * CELL.height as i32
    }

    #[test]
    fn parts_do_not_overlap() {
        for bits in 0..16 {
            let titlebar = if bits & 8 > 0 { 64 } else { 0 };
            let open = Open { tree: bits & 1 > 0, terminal: bits & 2 > 0, claude: bits & 4 > 0 };
            let l = Layout::new(1920, 1200, titlebar, CELL, open);
            let left = l.tree.map_or(0, |t| t.right());
            let right = l.claude.map_or(1920, |(area, grid)| {
                assert!(grid.x + grid.cols as i32 * 10 <= 1920 && end(grid) <= l.status.y);
                area.x
            });
            assert_eq!(l.claude.is_some(), open.claude);
            let top = l.titlebar.bottom();
            assert_eq!((top, l.tabs.y), (titlebar as i32, top));
            assert!(l.tree.is_none_or(|t| t.y == top && t.bottom() == l.status.y));
            assert!(l.claude.is_none_or(|(a, g)| a.y == top && g.y >= top));
            assert_eq!((l.tabs.x, l.tabs.right()), (left, right));
            assert!(l.editor.x > left && l.editor.y >= l.tabs.bottom());
            assert!(l.editor.x + l.editor.cols as i32 * 10 <= right);
            let bottom = l.terminal.map_or(l.status.y, |(area, grid)| {
                assert!(end(grid) <= l.status.y && area.right() == right);
                assert!(l.shells.y > area.y && l.shells.bottom() <= grid.y);
                assert_eq!((l.shells.x, l.shells.right()), (left, right));
                area.y
            });
            assert!(end(l.editor) <= bottom);
            assert_eq!(l.status.bottom(), 1200);
        }
    }

    #[test]
    fn survives_tiny_window() {
        for size in [0, 1, 30, 60, 100, 200] {
            let open = Open { tree: true, terminal: true, claude: true };
            let l = Layout::new(size, size, 64, CELL, open);
            assert!(l.editor.cols > 0 && l.editor.rows > 0);
            assert_eq!(l.claude, None);
        }
    }
}
