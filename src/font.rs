//! Shrift: yuklash, katak o'lchami va belgilarni rasmga aylantirish.

use crossfont::{
    BitmapBuffer, FontDesc, FontKey, GlyphKey, Metrics, Rasterize, RasterizedGlyph, Rasterizer,
    Size, Slant, Style, Weight,
};

use unicode_width::UnicodeWidthChar;

use crate::platform;

pub struct FontConfig {
    pub family: String,
    /// Nuqtalarda (pt), scale factor'siz.
    pub size: f32,
    /// Qator balandligiga ko'paytma (Ghostty'dagi `adjust-cell-height = 12%` → 1.12).
    pub line_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellMetrics {
    pub width: u32,
    pub height: u32,
    /// Katak tepasidan baseline'gacha.
    pub baseline: i32,
    /// Katak tepasidan chiziqlargacha va ularning qalinligi.
    pub underline: i32,
    pub strikeout: i32,
    pub stroke: u32,
}

/// Bitta kanalli maska yoki tayyor rangli rasm (emoji).
pub enum Pixels {
    Mask(Vec<u8>),
    Color(Vec<u8>),
}

pub struct Glyph {
    pub left: i32,
    /// Baseline'dan yuqoriga.
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
}

pub struct Font {
    raster: Rasterizer,
    /// Indeks: bold | italic << 1.
    keys: [FontKey; 4],
    emoji: Option<FontKey>,
    size: Size,
    pub cell: CellMetrics,
}

impl Font {
    pub fn load(cfg: &FontConfig, scale: f32) -> Result<Font, crossfont::Error> {
        let mut raster = Rasterizer::new()?;
        let size = Size::new(cfg.size * scale);
        let regular = load(&mut raster, &cfg.family, false, false, size)?;
        let mut keys = [regular; 4];
        for (i, key) in keys.iter_mut().enumerate().skip(1) {
            // Qalin yoki qiya varianti yo'q bo'lsa, oddiysi ishlatiladi.
            if let Ok(k) = load(&mut raster, &cfg.family, i & 1 != 0, i & 2 != 0, size) {
                *key = k;
            }
        }
        let emoji = raster.load_font(&desc(platform::EMOJI_FONT, false, false), size).ok();
        // FreeType o'lchamni birinchi belgi yuklangandan keyin to'g'ri beradi.
        raster.get_glyph(GlyphKey { character: 'm', font_key: regular, size })?;
        let cell = cell_metrics(&raster.metrics(regular, size)?, cfg.line_height);
        Ok(Font { raster, keys, emoji, size, cell })
    }

    pub fn glyph(&mut self, ch: char, bold: bool, italic: bool) -> Option<Glyph> {
        // Fallback birinchi mos shriftni oladi, u ko'pincha rangsiz belgi beradi.
        if let Some(font_key) = self.emoji.filter(|_| is_emoji(ch)) {
            let key = GlyphKey { character: ch, font_key, size: self.size };
            if let Ok(glyph) = self.raster.get_glyph(key) {
                return convert(glyph);
            }
        }
        let font_key = self.keys[bold as usize | (italic as usize) << 1];
        let key = GlyphKey { character: ch, font_key, size: self.size };
        match self.raster.get_glyph(key) {
            Ok(g) | Err(crossfont::Error::MissingGlyph(g)) => convert(g),
            Err(_) => None,
        }
    }
}

/// Standart holatda rangli chiziladigan (ikki katakli) emoji.
fn is_emoji(ch: char) -> bool {
    matches!(ch, '\u{231A}'..='\u{2B55}' | '\u{1F000}'..='\u{1FAFF}') && ch.width() == Some(2)
}

/// Avval uslub nomi bilan (tez), topilmasa belgilari bo'yicha.
fn load(
    raster: &mut Rasterizer,
    family: &str,
    bold: bool,
    italic: bool,
    size: Size,
) -> Result<FontKey, crossfont::Error> {
    if let Some(style) = platform::font_style(bold, italic) {
        let named = FontDesc::new(family, Style::Specific(style.into()));
        if let Ok(key) = raster.load_font(&named, size) {
            return Ok(key);
        }
    }
    raster.load_font(&desc(family, bold, italic), size)
}

fn desc(family: &str, bold: bool, italic: bool) -> FontDesc {
    let slant = if italic { Slant::Italic } else { Slant::Normal };
    let weight = if bold { Weight::Bold } else { Weight::Normal };
    FontDesc::new(family, Style::Description { slant, weight })
}

fn cell_metrics(m: &Metrics, line_height: f32) -> CellMetrics {
    let natural = m.line_height as f32;
    let height = (natural * line_height).round().max(1.0);
    // Qo'shilgan joy tepa va pastga teng bo'linadi.
    let baseline = (height - (height - natural) / 2.0 + m.descent).round();
    let stroke = m.underline_thickness.round().max(1.0);
    CellMetrics {
        width: m.average_advance.floor().max(1.0) as u32,
        height: height as u32,
        baseline: baseline as i32,
        underline: ((baseline - m.underline_position).round() as i32)
            .min(height as i32 - stroke as i32),
        strikeout: (baseline - m.strikeout_position).round() as i32,
        stroke: stroke as u32,
    }
}

fn convert(g: RasterizedGlyph) -> Option<Glyph> {
    if g.width <= 0 || g.height <= 0 {
        return None;
    }
    let pixels = match g.buffer {
        // Shaffof fonda subpixel ranglar noto'g'ri chiqadi, shuning uchun o'rtachasi olinadi.
        BitmapBuffer::Rgb(b) => Pixels::Mask(
            b.chunks_exact(3)
                .map(|p| ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8)
                .collect(),
        ),
        BitmapBuffer::Rgba(b) => Pixels::Color(b),
    };
    Some(Glyph { left: g.left, top: g.top, width: g.width as u32, height: g.height as u32, pixels })
}

#[cfg(test)]
mod tests {
    use super::is_emoji;

    #[test]
    fn only_emoji_presentation_uses_color_font() {
        assert!("🦀🚀✅⭐".chars().all(is_emoji));
        assert!("a漢✔⚠\u{f013}─ʻ".chars().all(|c| !is_emoji(c)));
    }
}
