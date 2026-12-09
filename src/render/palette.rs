//! Paleta "musgo": verdes de bosque, tierra y piedra.
//!
//! Los colores se guardan como `u32` en formato 0x00RRGGBB, que es lo que
//! espera softbuffer.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

pub const BACKGROUND: u32 = 0x1b2219;
pub const FOREGROUND: u32 = 0xd8e2c8;
pub const CURSOR: u32 = 0x9ccc65;

/// Los 16 colores ANSI clásicos (8 normales + 8 brillantes).
const ANSI: [u32; 16] = [
    0x2a3326, // negro (corteza)
    0xd0715e, // rojo (hongo)
    0x8fbf5a, // verde (musgo)
    0xd9b85c, // amarillo (luciérnaga)
    0x6b9ac4, // azul (arroyo)
    0xb48ead, // magenta (flor silvestre)
    0x6fb3a6, // cyan (liquen)
    0xc9d1bd, // blanco (niebla)
    0x4a5744, // negro brillante
    0xe8907c, 0xb0dc78, 0xf0d27a, 0x8db8e0, 0xcfa8c8, 0x8fd3c4, 0xf0f5e8,
];

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

fn from_rgb(c: Rgb) -> u32 {
    rgb(c.r, c.g, c.b)
}

/// Oscurece un color (para el atributo DIM).
pub fn dim(color: u32) -> u32 {
    let r = ((color >> 16) & 0xff) * 2 / 3;
    let g = ((color >> 8) & 0xff) * 2 / 3;
    let b = (color & 0xff) * 2 / 3;
    (r << 16) | (g << 8) | b
}

/// Color de la tabla xterm de 256 colores.
fn indexed(i: u8) -> u32 {
    match i {
        0..=15 => ANSI[i as usize],
        // Cubo de 6x6x6
        16..=231 => {
            const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
            let i = i - 16;
            rgb(
                LEVELS[(i / 36) as usize],
                LEVELS[(i / 6 % 6) as usize],
                LEVELS[(i % 6) as usize],
            )
        }
        // Escala de grises
        232..=255 => {
            let v = 8 + (i - 232) * 10;
            rgb(v, v, v)
        }
    }
}

/// Convierte un color de la terminal en un píxel concreto.
///
/// `overrides` son los colores que la propia shell pudo haber cambiado con
/// secuencias OSC; si existen, tienen prioridad sobre nuestra paleta.
pub fn resolve(color: Color, overrides: &Colors) -> u32 {
    match color {
        Color::Spec(rgb) => from_rgb(rgb),
        Color::Indexed(i) => overrides[i as usize]
            .map(from_rgb)
            .unwrap_or_else(|| indexed(i)),
        Color::Named(named) => {
            if let Some(c) = overrides[named] {
                return from_rgb(c);
            }
            named_default(named)
        }
    }
}

fn named_default(named: NamedColor) -> u32 {
    use NamedColor::*;
    match named {
        Foreground | BrightForeground => FOREGROUND,
        Background => BACKGROUND,
        Cursor => CURSOR,
        DimForeground => dim(FOREGROUND),
        DimBlack => dim(ANSI[0]),
        DimRed => dim(ANSI[1]),
        DimGreen => dim(ANSI[2]),
        DimYellow => dim(ANSI[3]),
        DimBlue => dim(ANSI[4]),
        DimMagenta => dim(ANSI[5]),
        DimCyan => dim(ANSI[6]),
        DimWhite => dim(ANSI[7]),
        // Del 0 al 15 el valor del enum coincide con el índice ANSI.
        other => ANSI[(other as usize).min(15)],
    }
}

/// Si el texto está en negrita y usa uno de los 8 colores normales,
/// la tradición es mostrarlo con su versión brillante.
pub fn brighten_if_bold(color: Color) -> Color {
    match color {
        Color::Named(n) if (n as usize) < 8 => Color::Indexed(n as u8 + 8),
        Color::Indexed(i) if i < 8 => Color::Indexed(i + 8),
        Color::Named(NamedColor::Foreground) => Color::Named(NamedColor::BrightForeground),
        other => other,
    }
}
