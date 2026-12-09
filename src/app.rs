//! La aplicación: une la ventana, la PTY, la terminal y el renderer.
//!
//! winit 0.30 funciona con el trait `ApplicationHandler`: el sistema nos llama
//! cuando pasa algo (se creó la ventana, apretaste una tecla, hay que
//! redibujar...) y nosotros reaccionamos.

use std::num::NonZeroU32;
use std::rc::Rc;

use alacritty_terminal::event::{Event as TermEvent, WindowSize};
use alacritty_terminal::grid::Scroll;
use portable_pty::PtySize;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Window, WindowId};

use crate::event::UserEvent;
use crate::input;
use crate::pty::Pty;
use crate::render::{Frame, Renderer};
use crate::terminal::{GridSize, Terminal};

const TITLE: &str = "Mossterm";
const INITIAL_COLUMNS: usize = 90;
const INITIAL_LINES: usize = 28;
/// Escala de la fuente 8x8 (2 = cada píxel de la fuente ocupa 2x2 píxeles).
const BASE_SCALE: f64 = 2.0;

pub struct App {
    proxy: EventLoopProxy<UserEvent>,
    /// La ventana recién existe después de `resumed`, por eso es un Option.
    state: Option<State>,
}

/// Todo lo que vive mientras la ventana está abierta.
struct State {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    renderer: Renderer,
    terminal: Terminal,
    pty: Pty,
    grid: GridSize,
    modifiers: ModifiersState,
}

impl App {
    pub fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        Self { proxy, state: None }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        match State::new(event_loop, self.proxy.clone()) {
            Ok(state) => self.state = Some(state),
            Err(err) => {
                log::error!("no se pudo iniciar Mossterm: {err:#}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size),
            WindowEvent::RedrawRequested => state.redraw(),
            WindowEvent::ModifiersChanged(mods) => state.modifiers = mods.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let app_cursor = state.terminal.app_cursor();
                if let Some(bytes) = input::key_to_bytes(&event, state.modifiers, app_cursor) {
                    // Al escribir, volvemos al final del historial.
                    state.terminal.scroll(Scroll::Bottom);
                    state.pty.write(&bytes);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 3.0) as i32,
                    MouseScrollDelta::PixelDelta(p) => {
                        (p.y / state.renderer.cell_height() as f64) as i32
                    }
                };
                if lines != 0 {
                    state.terminal.scroll(Scroll::Delta(lines));
                    state.window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            UserEvent::PtyOutput(bytes) => {
                state.terminal.feed(&bytes);
                state.handle_terminal_events();
                state.window.request_redraw();
            }
            UserEvent::PtyExited => {
                log::info!("la shell terminó, cerrando");
                event_loop.exit();
            }
        }
    }
}

impl State {
    fn new(event_loop: &ActiveEventLoop, proxy: EventLoopProxy<UserEvent>) -> anyhow::Result<Self> {
        // Creamos la ventana primero para conocer el factor de escala del monitor.
        let window =
            Rc::new(event_loop.create_window(Window::default_attributes().with_title(TITLE))?);
        let scale = (BASE_SCALE * window.scale_factor()).round() as usize;
        let renderer = Renderer::new(scale);

        // Ajustamos la ventana a un tamaño cómodo en celdas.
        let pad = 2 * 4 * scale;
        let initial = PhysicalSize::new(
            (INITIAL_COLUMNS * renderer.cell_width() + pad) as u32,
            (INITIAL_LINES * renderer.cell_height() + pad) as u32,
        );
        let size = window
            .request_inner_size(initial)
            .unwrap_or_else(|| window.inner_size());

        let context =
            softbuffer::Context::new(window.clone()).map_err(|e| anyhow::anyhow!("{e}"))?;
        let surface = softbuffer::Surface::new(&context, window.clone())
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        let grid = renderer.grid_size_for(size.width, size.height);
        let terminal = Terminal::new(grid);
        let pty = Pty::spawn(pty_size(grid, &renderer), proxy)?;

        let mut state = Self {
            window,
            surface,
            renderer,
            terminal,
            pty,
            grid,
            modifiers: ModifiersState::empty(),
        };
        state.resize(size);
        Ok(state)
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return; // ventana minimizada
        };
        if let Err(err) = self.surface.resize(w, h) {
            log::warn!("no se pudo redimensionar la superficie: {err}");
        }

        let grid = self.renderer.grid_size_for(size.width, size.height);
        if grid != self.grid {
            self.grid = grid;
            self.terminal.resize(grid);
            self.pty.resize(pty_size(grid, &self.renderer));
        }
        self.window.request_redraw();
    }

    fn redraw(&mut self) {
        let size = self.window.inner_size();
        let mut buffer = match self.surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(err) => {
                log::warn!("no se pudo obtener el buffer: {err}");
                return;
            }
        };

        let mut frame = Frame {
            pixels: &mut buffer,
            width: size.width as usize,
            height: size.height as usize,
        };
        self.renderer.draw(&mut frame, self.terminal.term());

        if let Err(err) = buffer.present() {
            log::warn!("no se pudo presentar el frame: {err}");
        }
    }

    /// Atiende lo que la terminal nos pidió mientras procesaba el output.
    fn handle_terminal_events(&mut self) {
        let events: Vec<TermEvent> = self.terminal.drain_events().collect();
        for event in events {
            match event {
                // Respuestas automáticas (posición del cursor, atributos, etc.).
                TermEvent::PtyWrite(text) => self.pty.write(text.as_bytes()),
                TermEvent::Title(title) => self.window.set_title(&format!("{title} — {TITLE}")),
                TermEvent::ResetTitle => self.window.set_title(TITLE),
                TermEvent::TextAreaSizeRequest(format) => {
                    let reply = format(window_size(self.grid, &self.renderer));
                    self.pty.write(reply.as_bytes());
                }
                TermEvent::ColorRequest(index, format) => {
                    let color = self.terminal.term().colors()[index].unwrap_or_default();
                    self.pty.write(format(color).as_bytes());
                }
                // Etapa 5: acá van a reaccionar los bichitos (Bell, comandos que fallan...).
                _ => {}
            }
        }
    }
}

fn window_size(grid: GridSize, renderer: &Renderer) -> WindowSize {
    WindowSize {
        num_lines: grid.lines as u16,
        num_cols: grid.columns as u16,
        cell_width: renderer.cell_width() as u16,
        cell_height: renderer.cell_height() as u16,
    }
}

fn pty_size(grid: GridSize, renderer: &Renderer) -> PtySize {
    PtySize {
        rows: grid.lines as u16,
        cols: grid.columns as u16,
        pixel_width: (grid.columns * renderer.cell_width()) as u16,
        pixel_height: (grid.lines * renderer.cell_height()) as u16,
    }
}
