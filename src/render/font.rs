//! Fuente bitmap de 8x8 píxeles.
//!
//! Cada glifo es un `[u8; 8]`: una fila por byte, y el bit 0 de cada byte es
//! el píxel de más a la izquierda. Más adelante podemos cambiarla por una
//! fuente pixel art propia (por ejemplo cargada desde un PNG).

use font8x8::{UnicodeFonts, BASIC_FONTS, BLOCK_FONTS, BOX_FONTS, GREEK_FONTS, LATIN_FONTS};

pub const GLYPH_SIZE: usize = 8;

/// Glifo que se muestra cuando no tenemos el carácter.
const MISSING: [u8; 8] = [0x7e, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7e, 0x00];

pub fn glyph(c: char) -> [u8; 8] {
    BASIC_FONTS
        .get(c)
        .or_else(|| LATIN_FONTS.get(c))
        .or_else(|| BOX_FONTS.get(c))
        .or_else(|| BLOCK_FONTS.get(c))
        .or_else(|| GREEK_FONTS.get(c))
        .unwrap_or(MISSING)
}
