//! Dibuja la terminal en un framebuffer de píxeles (`&mut [u32]`).
//!
//! Por ahora todo es CPU: es simple, se entiende bien y para pixel art alcanza
//! y sobra. Cuando queramos shaders o efectos pesados, este módulo es el único
//! que habría que pasar a GPU (wgpu).

mod font;
pub mod palette;

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use alacritty_terminal::Term;

use crate::terminal::{GridSize, Listener};
use font::GLYPH_SIZE;

/// Un framebuffer prestado: los píxeles más su ancho y alto.
pub struct Frame<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
}

impl Frame<'_> {
    fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        let x_end = (x + w).min(self.width);
        let y_end = (y + h).min(self.height);
        for row in y.min(y_end)..y_end {
            let start = row * self.width;
            self.pixels[start + x.min(x_end)..start + x_end].fill(color);
        }
    }
}

pub struct Renderer {
    /// Cuántos píxeles reales ocupa cada píxel de la fuente.
    scale: usize,
}

impl Renderer {
    /// Espacio vertical extra entre filas (en píxeles de fuente).
    const LINE_GAP: usize = 2;
    /// Margen alrededor de la grilla (en píxeles de fuente).
    const PADDING: usize = 4;

    pub fn new(scale: usize) -> Self {
        Self {
            scale: scale.max(1),
        }
    }

    pub fn cell_width(&self) -> usize {
        GLYPH_SIZE * self.scale
    }

    pub fn cell_height(&self) -> usize {
        (GLYPH_SIZE + Self::LINE_GAP) * self.scale
    }

    fn padding(&self) -> usize {
        Self::PADDING * self.scale
    }

    /// Cuántas columnas y filas entran en una ventana de este tamaño.
    pub fn grid_size_for(&self, width: u32, height: u32) -> GridSize {
        let usable_w = (width as usize).saturating_sub(2 * self.padding());
        let usable_h = (height as usize).saturating_sub(2 * self.padding());
        GridSize {
            columns: (usable_w / self.cell_width()).max(2),
            lines: (usable_h / self.cell_height()).max(1),
        }
    }

    pub fn draw(&self, frame: &mut Frame, term: &Term<Listener>) {
        let content = term.renderable_content();
        let colors = content.colors;

        let default_bg = palette::resolve(Color::Named(NamedColor::Background), colors);
        frame.pixels.fill(default_bg);

        let show_cursor = content.mode.contains(TermMode::SHOW_CURSOR)
            && content.cursor.shape != CursorShape::Hidden;
        let cursor_point = content.cursor.point;
        let offset = content.display_offset as i32;
        let cursor_color = colors[NamedColor::Cursor]
            .map(|c| palette::rgb(c.r, c.g, c.b))
            .unwrap_or(palette::CURSOR);

        for indexed in content.display_iter {
            let cell = indexed.cell;
            let point = indexed.point;
            let row = point.line.0 + offset;
            if row < 0 {
                continue;
            }
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }

            let mut fg_color = cell.fg;
            if cell.flags.contains(Flags::BOLD) {
                fg_color = palette::brighten_if_bold(fg_color);
            }
            let mut fg = palette::resolve(fg_color, colors);
            let mut bg = palette::resolve(cell.bg, colors);
            if cell.flags.contains(Flags::DIM) {
                fg = palette::dim(fg);
            }
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }

            let x = self.padding() + point.column.0 * self.cell_width();
            let y = self.padding() + row as usize * self.cell_height();

            let is_cursor = show_cursor && point == cursor_point;
            if is_cursor && content.cursor.shape == CursorShape::Block {
                // Cursor bloque: invertimos la celda con el color del cursor.
                bg = cursor_color;
                fg = default_bg;
            }

            if bg != default_bg {
                frame.fill_rect(x, y, self.cell_width(), self.cell_height(), bg);
            }

            if cell.c != ' ' && cell.c != '\t' && !cell.flags.contains(Flags::HIDDEN) {
                self.draw_glyph(frame, x, y + self.scale, cell.c, fg);
            }

            if cell.flags.intersects(Flags::ALL_UNDERLINES) {
                let uy = y + (GLYPH_SIZE + 1) * self.scale;
                frame.fill_rect(x, uy, self.cell_width(), self.scale, fg);
            }
            if cell.flags.contains(Flags::STRIKEOUT) {
                let sy = y + (GLYPH_SIZE / 2 + 1) * self.scale;
                frame.fill_rect(x, sy, self.cell_width(), self.scale, fg);
            }

            if is_cursor {
                self.draw_cursor_shape(frame, x, y, content.cursor.shape, cursor_color);
            }
        }
    }

    fn draw_cursor_shape(
        &self,
        frame: &mut Frame,
        x: usize,
        y: usize,
        shape: CursorShape,
        color: u32,
    ) {
        let (w, h, s) = (self.cell_width(), self.cell_height(), self.scale);
        match shape {
            CursorShape::Beam => frame.fill_rect(x, y, s, h, color),
            CursorShape::Underline => frame.fill_rect(x, y + h - s, w, s, color),
            CursorShape::HollowBlock => {
                frame.fill_rect(x, y, w, s, color);
                frame.fill_rect(x, y + h - s, w, s, color);
                frame.fill_rect(x, y, s, h, color);
                frame.fill_rect(x + w - s, y, s, h, color);
            }
            CursorShape::Block | CursorShape::Hidden => {}
        }
    }

    /// Dibuja un carácter escalando cada píxel de la fuente a un cuadrado de
    /// `scale x scale`. Esto es lo que le da el look pixelado.
    fn draw_glyph(&self, frame: &mut Frame, x: usize, y: usize, c: char, color: u32) {
        let bitmap = font::glyph(c);
        for (gy, bits) in bitmap.iter().enumerate() {
            for gx in 0..GLYPH_SIZE {
                if bits & (1 << gx) != 0 {
                    frame.fill_rect(
                        x + gx * self.scale,
                        y + gy * self.scale,
                        self.scale,
                        self.scale,
                        color,
                    );
                }
            }
        }
    }
}
