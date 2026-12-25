//! Ramka va blok belgilari. Shriftdagi variantlari qator oralig'i kattalashganda
//! uzilib qoladi, shuning uchun katakni aniq to'ldiradigan qilib o'zimiz chizamiz.

use crate::font::CellMetrics;

const NONE: u8 = 0;
const LIGHT: u8 = 1;
const HEAVY: u8 = 2;
const DOUBLE: u8 = 3;

/// Katak o'lchamidagi maska yoki `None` — bu belgini shrift chizadi.
pub fn draw(ch: char, cell: &CellMetrics) -> Option<Vec<u8>> {
    let mut c = Canvas::new(cell);
    let code = ch as u32;
    match code {
        0x2504..=0x250B => {
            let i = code - 0x2504;
            c.dashes(3 + i / 4, i % 4 >= 2, i % 2 == 1);
        }
        0x254C..=0x254F => {
            let i = code - 0x254C;
            c.dashes(2, i >= 2, i % 2 == 1);
        }
        0x256D => c.arc(true, true),
        0x256E => c.arc(false, true),
        0x256F => c.arc(false, false),
        0x2570 => c.arc(true, false),
        0x2571..=0x2573 => return None,
        0x2500..=0x257F => c.lines(arms(code)),
        0x2580..=0x259F => c.block(code),
        0xE0B0 => c.triangle(false),
        0xE0B2 => c.triangle(true),
        _ => return None,
    }
    Some(c.px)
}

/// Chap, o'ng, yuqori, past tomonga ketadigan chiziqlar qalinligi.
fn arms(code: u32) -> [u8; 4] {
    const L: u8 = LIGHT;
    const H: u8 = HEAVY;
    const D: u8 = DOUBLE;
    // Uchlik va to'rtlik guruhlarda qalinliklar tartibi bir xil takrorlanadi.
    let pair = |i: u32| [(L, L), (H, L), (L, H), (H, H)][i as usize];
    let tee = |i: u32| {
        // (yon, yuqori, past)
        [(L, L, L), (H, L, L), (L, H, L), (L, L, H), (L, H, H), (H, H, L), (H, L, H), (H, H, H)]
            [i as usize]
    };
    let flat_tee = |i: u32| {
        // (chap, o'ng, tik)
        [(L, L, L), (H, L, L), (L, H, L), (H, H, L), (L, L, H), (H, L, H), (L, H, H), (H, H, H)]
            [i as usize]
    };
    // (yotiq, tik)
    let double = |i: u32| [(D, L), (L, D), (D, D)][i as usize];
    match code {
        0x2500 => [L, L, 0, 0],
        0x2501 => [H, H, 0, 0],
        0x2502 => [0, 0, L, L],
        0x2503 => [0, 0, H, H],
        0x250C..=0x251B => {
            let (h, v) = pair((code - 0x250C) % 4);
            match (code - 0x250C) / 4 {
                0 => [0, h, 0, v],
                1 => [h, 0, 0, v],
                2 => [0, h, v, 0],
                _ => [h, 0, v, 0],
            }
        }
        0x251C..=0x2523 => {
            let (s, u, d) = tee(code - 0x251C);
            [0, s, u, d]
        }
        0x2524..=0x252B => {
            let (s, u, d) = tee(code - 0x2524);
            [s, 0, u, d]
        }
        0x252C..=0x2533 => {
            let (l, r, v) = flat_tee(code - 0x252C);
            [l, r, 0, v]
        }
        0x2534..=0x253B => {
            let (l, r, v) = flat_tee(code - 0x2534);
            [l, r, v, 0]
        }
        0x253C..=0x254B => [
            [L, L, L, L],
            [H, L, L, L],
            [L, H, L, L],
            [H, H, L, L],
            [L, L, H, L],
            [L, L, L, H],
            [L, L, H, H],
            [H, L, H, L],
            [L, H, H, L],
            [H, L, L, H],
            [L, H, L, H],
            [H, H, H, L],
            [H, H, L, H],
            [H, L, H, H],
            [L, H, H, H],
            [H, H, H, H],
        ][(code - 0x253C) as usize],
        0x2550 => [D, D, 0, 0],
        0x2551 => [0, 0, D, D],
        0x2552..=0x256C => {
            let (h, v) = double((code - 0x2552) % 3);
            match (code - 0x2552) / 3 {
                0 => [0, h, 0, v],
                1 => [h, 0, 0, v],
                2 => [0, h, v, 0],
                3 => [h, 0, v, 0],
                4 => [0, h, v, v],
                5 => [h, 0, v, v],
                6 => [h, h, 0, v],
                7 => [h, h, v, 0],
                _ => [h, h, v, v],
            }
        }
        0x2574 => [L, 0, 0, 0],
        0x2575 => [0, 0, L, 0],
        0x2576 => [0, L, 0, 0],
        0x2577 => [0, 0, 0, L],
        0x2578 => [H, 0, 0, 0],
        0x2579 => [0, 0, H, 0],
        0x257A => [0, H, 0, 0],
        0x257B => [0, 0, 0, H],
        0x257C => [L, H, 0, 0],
        0x257D => [0, 0, L, H],
        0x257E => [H, L, 0, 0],
        0x257F => [0, 0, H, L],
        _ => [0; 4],
    }
}

struct Canvas {
    w: i32,
    h: i32,
    stroke: i32,
    px: Vec<u8>,
}

impl Canvas {
    fn new(cell: &CellMetrics) -> Canvas {
        Canvas {
            w: cell.width as i32,
            h: cell.height as i32,
            stroke: cell.stroke as i32,
            px: vec![0; (cell.width * cell.height) as usize],
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: u8) {
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                self.px[(y * self.w + x) as usize] = value;
            }
        }
    }

    fn width_of(&self, weight: u8) -> i32 {
        if weight == HEAVY { self.stroke * 2 + 1 } else { self.stroke }
    }

    /// `vertical` bo'lsa o'qlar almashadi: `a` — chiziq bo'ylab, `b` — ko'ndalang.
    fn segment(&mut self, vertical: bool, a0: i32, a1: i32, b: i32, width: i32) {
        if vertical {
            self.rect(b, a0, b + width, a1, 255);
        } else {
            self.rect(a0, b, a1, b + width, 255);
        }
    }

    fn lines(&mut self, [left, right, up, down]: [u8; 4]) {
        self.axis(false, left, right, up, down);
        self.axis(true, up, down, left, right);
    }

    /// Bitta o'qdagi ikki chiziq: `near` boshdan markazgacha, `far` markazdan oxirigacha.
    /// `before`/`after` — ko'ndalang o'qdagi chiziqlar.
    fn axis(&mut self, vertical: bool, near: u8, far: u8, before: u8, after: u8) {
        let (len, across) = if vertical { (self.h, self.w) } else { (self.w, self.h) };
        let gap = self.stroke * 2;
        let light = |total: i32| (total - self.stroke) / 2;
        let (mid, cross) = (light(len), light(across));

        for (weight, is_near, opposite) in [(near, true, far), (far, false, near)] {
            if weight == NONE {
                continue;
            }
            // Chiziq markazdan qancha narida (musbat) yoki beri (manfiy) boshlanadi.
            let span = |start: i32, width: i32| {
                if is_near { (0, mid + width - start) } else { (mid + start, len) }
            };
            if weight == DOUBLE {
                for (side, same, other) in [(-gap / 2, before, after), (gap / 2, after, before)] {
                    let start = match (same, other) {
                        (DOUBLE, _) => gap / 2,
                        (_, DOUBLE) => -gap / 2,
                        _ => 0,
                    };
                    let (a0, a1) = span(start, self.stroke);
                    self.segment(vertical, a0, a1, cross + side, self.stroke);
                }
            } else {
                let start = match (before, after) {
                    (DOUBLE, DOUBLE) if opposite == NONE => gap / 2,
                    (DOUBLE, _) | (_, DOUBLE) if opposite == NONE => -gap / 2,
                    (HEAVY, _) | (_, HEAVY) => (self.stroke - self.width_of(HEAVY)) / 2,
                    _ => 0,
                };
                let width = self.width_of(weight);
                let (a0, a1) = span(start, self.stroke);
                let b = (across - width) / 2;
                self.segment(vertical, a0, a1, b, width);
            }
        }
    }

    fn dashes(&mut self, count: u32, vertical: bool, heavy: bool) {
        let (len, across) = if vertical { (self.h, self.w) } else { (self.w, self.h) };
        let width = self.width_of(if heavy { HEAVY } else { LIGHT });
        let count = count as i32;
        let gap = (len / (count * 4)).max(1);
        for i in 0..count {
            let (a0, a1) = (i * len / count, (i + 1) * len / count - gap);
            self.segment(vertical, a0, a1, (across - width) / 2, width);
        }
    }

    /// Yumaloq burchak: o'ng yoki chap qirradan past yoki yuqori qirraga.
    fn arc(&mut self, to_right: bool, to_bottom: bool) {
        let half = self.stroke as f32 / 2.0;
        let cx = ((self.w - self.stroke) / 2) as f32 + half;
        let cy = ((self.h - self.stroke) / 2) as f32 + half;
        let radius = if to_right { self.w as f32 - cx } else { cx };
        for y in 0..self.h {
            for x in 0..self.w {
                // Markazdan burchak ochilgan tomonga qarab o'lchanadi.
                let dx = (x as f32 + 0.5 - cx) * if to_right { 1.0 } else { -1.0 };
                let dy = (y as f32 + 0.5 - cy) * if to_bottom { 1.0 } else { -1.0 };
                let distance = if dy > radius {
                    dx.abs()
                } else {
                    ((dx - radius).hypot(dy - radius) - radius).abs()
                };
                let coverage = (half + 0.5 - distance).clamp(0.0, 1.0);
                self.px[(y * self.w + x) as usize] = (coverage * 255.0) as u8;
            }
        }
    }

    fn block(&mut self, code: u32) {
        let (w, h) = (self.w, self.h);
        let part = |total: i32, n: i32| (total * n + 4) / 8;
        match code {
            0x2580 => self.rect(0, 0, w, part(h, 4), 255),
            0x2581..=0x2588 => {
                self.rect(0, part(h, 0x2588 - code as i32).min(h - 1), w, h, 255);
            }
            0x2589..=0x258F => self.rect(0, 0, part(w, 0x2590 - code as i32).max(1), h, 255),
            0x2590 => self.rect(part(w, 4), 0, w, h, 255),
            0x2591..=0x2593 => self.rect(0, 0, w, h, (64 * (code - 0x2590)) as u8),
            0x2594 => self.rect(0, 0, w, part(h, 1).max(1), 255),
            0x2595 => self.rect(w - part(w, 1).max(1), 0, w, h, 255),
            _ => {
                // Bitlar: yuqori chap, yuqori o'ng, past chap, past o'ng.
                let quads = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(code - 0x2596) as usize];
                let (mx, my) = (part(w, 4), part(h, 4));
                for (bit, (x0, y0, x1, y1)) in
                    [(0, 0, mx, my), (mx, 0, w, my), (0, my, mx, h), (mx, my, w, h)]
                        .into_iter()
                        .enumerate()
                {
                    if quads & (1 << bit) != 0 {
                        self.rect(x0, y0, x1, y1, 255);
                    }
                }
            }
        }
    }

    fn triangle(&mut self, point_left: bool) {
        for y in 0..self.h {
            let t = (y as f32 + 0.5) / self.h as f32;
            let reach = self.w as f32 * (1.0 - (2.0 * t - 1.0).abs());
            for x in 0..self.w {
                let from_base = if point_left { self.w - 1 - x } else { x } as f32;
                let coverage = (reach - from_base).clamp(0.0, 1.0);
                self.px[(y * self.w + x) as usize] = (coverage * 255.0) as u8;
            }
        }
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

    /// Qirralarning qaysi nuqtasi bo'yalgan: chap, o'ng ustun va yuqori, past qator.
    fn edges(ch: char) -> [Vec<usize>; 4] {
        let px = draw(ch, &CELL).unwrap();
        let on = |x: usize, y: usize| px[y * 10 + x] > 100;
        [
            (0..25).filter(|&y| on(0, y)).collect(),
            (0..25).filter(|&y| on(9, y)).collect(),
            (0..10).filter(|&x| on(x, 0)).collect(),
            (0..10).filter(|&x| on(x, 24)).collect(),
        ]
    }

    #[test]
    fn neighbours_join_at_cell_edges() {
        let [left, right, ..] = edges('─');
        let [.., top, bottom] = edges('│');
        assert_eq!((left.clone(), top.clone()), (right.clone(), bottom.clone()));
        assert_eq!(edges('┼'), [left.clone(), right.clone(), top.clone(), bottom.clone()]);
        for (corner, side, end) in [('╭', 1, 3), ('╮', 0, 3), ('╯', 0, 2), ('╰', 1, 2)] {
            let e = edges(corner);
            assert_eq!(e[side], left, "{corner}");
            assert_eq!(e[end], top, "{corner}");
            assert!(e[1 - side].is_empty() && e[5 - end].is_empty(), "{corner}");
        }
        assert_eq!(edges('╔')[1], edges('═')[0]);
        assert_eq!(edges('╔')[3], edges('║')[2]);
        assert_eq!(edges('═')[0].len(), 2);
    }

    #[test]
    fn halves_tile_the_cell() {
        for (a, b) in [('▀', '▄'), ('▌', '▐'), ('▛', '▗'), ('▚', '▞'), ('▙', '▝'), ('▟', '▘')]
        {
            let (a, b) = (draw(a, &CELL).unwrap(), draw(b, &CELL).unwrap());
            assert!(a.iter().zip(&b).all(|(x, y)| x ^ y == 255));
        }
        assert!(draw('█', &CELL).unwrap().iter().all(|&p| p == 255));
        assert!(draw('a', &CELL).is_none());
    }
}
