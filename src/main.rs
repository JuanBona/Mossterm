//! Mossterm — una terminal acogedora donde viven bichitos pixel art.
//!
//! Etapa 1: ventana + shell en una PTY + texto dibujado con fuente bitmap.
//!
//! Flujo general:
//!
//! ```text
//!  teclado ──► App ──► Pty (writer) ──► shell
//!                                         │
//!  pantalla ◄── Renderer ◄── Terminal ◄── hilo lector ◄─┘
//!                              (alacritty_terminal)   (UserEvent::PtyOutput)
//! ```

mod app;
mod event;
mod input;
mod pty;
mod render;
mod terminal;

use winit::event_loop::EventLoop;

use crate::app::App;
use crate::event::UserEvent;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // El event loop acepta eventos propios (UserEvent) además de los del sistema.
    // Así el hilo que lee la PTY puede "despertar" a la ventana cuando llega output.
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();

    let mut app = App::new(proxy);
    event_loop.run_app(&mut app)?;

    Ok(())
}
